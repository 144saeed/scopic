//! Snapshot, scheduler and update broadcast (§10.1, §10.6, §10.7).
//!
//! One compile runs at a time on `spawn_blocking`; change notifications that arrive
//! meanwhile are coalesced into a single follow-up compile (latest wins). Each
//! successful compile swaps the immutable [`Snapshot`] and broadcasts the Ports whose
//! `shard_hash` changed; failures and panics keep the last good snapshot and broadcast
//! `Fatal`.

use scopic_engine::CompileOutput;
use scopic_ir::{DiagnosticIR, PortId, SeverityIR};
use std::collections::BTreeMap;
use std::panic::AssertUnwindSafe;
use std::sync::{Arc, RwLock};
use tokio::sync::{broadcast, mpsc};

/// Produces a fresh compile; `Err` is a fatal configuration error (`SCOP-C…`).
pub type CompileFn = Arc<dyn Fn() -> Result<CompileOutput, String> + Send + Sync>;

/// An immutable compile result, swapped atomically.
pub struct Snapshot {
    pub rev: u64,
    pub output: CompileOutput,
}

/// What the scheduler tells connected clients.
#[derive(Clone)]
pub enum Event {
    Compiling {
        rev: u64,
    },
    Updated {
        snapshot: Arc<Snapshot>,
        changed: Vec<PortId>,
        removed: Vec<PortId>,
    },
    Fatal {
        rev: u64,
        diagnostic: Box<DiagnosticIR>,
    },
}

/// Shared server state.
pub struct Live {
    snapshot: RwLock<Arc<Snapshot>>,
    pub events: broadcast::Sender<Event>,
    /// Random per server run; required on the `WebSocket` URL.
    pub session: String,
    trigger: mpsc::UnboundedSender<()>,
}

impl Live {
    /// The current snapshot (readers never block the compiler for long).
    #[must_use]
    pub fn snapshot(&self) -> Arc<Snapshot> {
        match self.snapshot.read() {
            Ok(guard) => Arc::clone(&guard),
            Err(poisoned) => Arc::clone(&poisoned.into_inner()),
        }
    }

    /// Request a recompile (coalesced with any pending request).
    pub fn request_compile(&self) {
        let _ = self.trigger.send(());
    }

    fn swap(&self, next: Arc<Snapshot>) {
        match self.snapshot.write() {
            Ok(mut guard) => *guard = next,
            Err(poisoned) => *poisoned.into_inner() = next,
        }
    }
}

/// Create the shared state around an initial compile and start the scheduler on the
/// current Tokio runtime.
pub fn start(initial: CompileOutput, compile: CompileFn, session: String) -> Arc<Live> {
    let (events, _) = broadcast::channel(64);
    let (trigger, rx) = mpsc::unbounded_channel();
    let live = Arc::new(Live {
        snapshot: RwLock::new(Arc::new(Snapshot {
            rev: 0,
            output: initial,
        })),
        events,
        session,
        trigger,
    });
    tokio::spawn(scheduler(Arc::clone(&live), compile, rx));
    live
}

async fn scheduler(live: Arc<Live>, compile: CompileFn, mut rx: mpsc::UnboundedReceiver<()>) {
    let mut rev = live.snapshot().rev;
    while rx.recv().await.is_some() {
        // Latest wins: everything queued so far is covered by this compile.
        while rx.try_recv().is_ok() {}
        rev += 1;
        let _ = live.events.send(Event::Compiling { rev });
        let job = Arc::clone(&compile);
        let result = tokio::task::spawn_blocking(move || {
            std::panic::catch_unwind(AssertUnwindSafe(|| job()))
        })
        .await;
        match result {
            Ok(Ok(Ok(output))) => publish(&live, rev, output),
            Ok(Ok(Err(message))) => fatal(&live, rev, "SCOP-C001", message),
            Ok(Err(panic)) => {
                let what = if let Some(s) = panic.downcast_ref::<String>() {
                    s.as_str()
                } else if let Some(s) = panic.downcast_ref::<&str>() {
                    s
                } else {
                    "unknown panic"
                };
                eprintln!("scopic: compile panicked: {what}");
                fatal(
                    &live,
                    rev,
                    "SCOP-X900",
                    format!("internal error while compiling: {what}"),
                );
            }
            Err(join) => fatal(
                &live,
                rev,
                "SCOP-X900",
                format!("compile task failed: {join}"),
            ),
        }
    }
}

fn publish(live: &Live, rev: u64, mut output: CompileOutput) {
    output.manifest.dev_rev = Some(rev);
    let previous = live.snapshot();
    let (changed, removed) = diff(&previous.output, &output);
    let snapshot = Arc::new(Snapshot { rev, output });
    live.swap(Arc::clone(&snapshot));
    let _ = live.events.send(Event::Updated {
        snapshot,
        changed,
        removed,
    });
}

fn fatal(live: &Live, rev: u64, code: &str, message: String) {
    eprintln!("scopic: {code}: {message} (keeping the last good map)");
    let _ = live.events.send(Event::Fatal {
        rev,
        diagnostic: Box::new(DiagnosticIR {
            code: code.to_owned(),
            severity: SeverityIR::Error,
            message,
            port: None,
            block: None,
            span: None,
            help: Some("fix the problem and save; the server keeps watching".to_owned()),
            related: Vec::new(),
        }),
    });
}

/// Ports whose `shard_hash` changed (or are new), and Ports that disappeared (§10.7).
#[must_use]
pub fn diff(old: &CompileOutput, new: &CompileOutput) -> (Vec<PortId>, Vec<PortId>) {
    let before: BTreeMap<&str, &str> = old
        .manifest
        .ports
        .iter()
        .map(|p| (p.id.as_str(), p.shard_hash.as_str()))
        .collect();
    let mut changed = Vec::new();
    for p in &new.manifest.ports {
        if before.get(p.id.as_str()) != Some(&p.shard_hash.as_str()) {
            changed.push(p.id.clone());
        }
    }
    let after: std::collections::BTreeSet<&str> =
        new.manifest.ports.iter().map(|p| p.id.as_str()).collect();
    let removed = before
        .keys()
        .filter(|id| !after.contains(*id))
        .map(|id| (*id).to_owned())
        .collect();
    (changed, removed)
}
