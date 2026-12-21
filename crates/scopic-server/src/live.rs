//! Snapshot, scheduler and update broadcast (§10.1, §10.6, §10.7).
//!
//! One compile runs at a time on `spawn_blocking`; change notifications that arrive
//! meanwhile are coalesced into a single follow-up compile (latest wins). Each
//! successful compile swaps the immutable [`Snapshot`] and broadcasts the Ports whose
//! `shard_hash` changed; failures and panics keep the last good snapshot and broadcast
//! `Fatal`.

use scopic_engine::CompileOutput;
use scopic_ir::{DiagnosticIR, PortId, SeverityIR, SpanOriginIR};
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::panic::AssertUnwindSafe;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use tokio::sync::{broadcast, mpsc};

/// What the server needs from its host (the CLI): compiling, writing `scop.lock`
/// and opening an editor. All methods run on blocking threads.
pub trait DevHost: Send + Sync + 'static {
    /// A fresh compile; `Err` is a fatal configuration error (`SCOP-C…`).
    ///
    /// # Errors
    /// A message for the `Fatal` banner.
    fn compile(&self) -> Result<CompileOutput, String>;

    /// Write lock entries from `observed` for `keys` (auto-baseline and "Mark
    /// reviewed", §7.7). Returns the new lock text if the file changed.
    ///
    /// # Errors
    /// A message for the client.
    fn write_lock(
        &self,
        keys: &[String],
        observed: &CompileOutput,
    ) -> Result<Option<String>, String>;

    /// Open `file:line` in the configured editor (§10.8).
    ///
    /// # Errors
    /// A message for the client.
    fn open_in_editor(&self, origin: SpanOriginIR, file: &str, line: u32) -> Result<(), String>;
}

/// `Compiling` is sent only when a compile takes longer than this.
pub const COMPILING_HINT_AFTER: Duration = Duration::from_millis(150);

/// Unbaselined anchors are written after this quiet period (§7.7).
pub const AUTO_BASELINE_QUIET: Duration = Duration::from_secs(1);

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
    pub host: Arc<dyn DevHost>,
    trigger: mpsc::UnboundedSender<()>,
    /// Hash of the last `scop.lock` text this server wrote (watcher ignores it).
    self_write: Mutex<Option<u64>>,
    /// Bumped by every successful compile; an auto-baseline waits for quiet.
    generation: AtomicU64,
    /// The last event sent was `Fatal` (its banner must be cleared by an update).
    fatal_shown: AtomicBool,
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

    /// Write lock entries on a blocking thread, remember the write (so the watcher
    /// ignores it) and recompile so drift states refresh.
    ///
    /// # Errors
    /// The host's message.
    pub async fn write_lock(self: &Arc<Self>, keys: Vec<String>) -> Result<bool, String> {
        let live = Arc::clone(self);
        let snapshot = self.snapshot();
        let written =
            tokio::task::spawn_blocking(move || live.host.write_lock(&keys, &snapshot.output))
                .await
                .map_err(|e| e.to_string())??;
        let changed = written.is_some();
        if let Some(text) = written {
            if let Ok(mut slot) = self.self_write.lock() {
                *slot = Some(text_hash(text.as_bytes()));
            }
            self.request_compile();
        }
        Ok(changed)
    }

    /// Whether `bytes` is the lock text this server wrote last.
    #[must_use]
    pub fn is_self_write(&self, bytes: &[u8]) -> bool {
        self.self_write
            .lock()
            .is_ok_and(|slot| *slot == Some(text_hash(bytes)))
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
pub fn start(initial: CompileOutput, host: Arc<dyn DevHost>, session: String) -> Arc<Live> {
    let (events, _) = broadcast::channel(64);
    let (trigger, rx) = mpsc::unbounded_channel();
    let live = Arc::new(Live {
        snapshot: RwLock::new(Arc::new(Snapshot {
            rev: 0,
            output: initial,
        })),
        events,
        session,
        host,
        trigger,
        self_write: Mutex::new(None),
        generation: AtomicU64::new(0),
        fatal_shown: AtomicBool::new(false),
    });
    tokio::spawn(scheduler(Arc::clone(&live), rx));
    schedule_auto_baseline(&live);
    live
}

fn text_hash(bytes: &[u8]) -> u64 {
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

/// After [`AUTO_BASELINE_QUIET`] without a newer compile, write baselines for the
/// current snapshot's unbaselined anchors (`serve` only, §7.7).
fn schedule_auto_baseline(live: &Arc<Live>) {
    let generation = live.generation.load(Ordering::SeqCst);
    let live = Arc::clone(live);
    tokio::spawn(async move {
        tokio::time::sleep(AUTO_BASELINE_QUIET).await;
        if live.generation.load(Ordering::SeqCst) != generation {
            return; // a newer compile will schedule its own
        }
        let keys = live.snapshot().output.unbaselined.clone();
        if keys.is_empty() {
            return;
        }
        match live.write_lock(keys).await {
            Ok(true) => println!("scop.lock: new anchors baselined"),
            Ok(false) => {}
            Err(e) => eprintln!("scopic: auto-baseline failed: {e}"),
        }
    });
}

async fn scheduler(live: Arc<Live>, mut rx: mpsc::UnboundedReceiver<()>) {
    let mut rev = live.snapshot().rev;
    while rx.recv().await.is_some() {
        // Latest wins: everything queued so far is covered by this compile.
        while rx.try_recv().is_ok() {}
        rev += 1;
        let host = Arc::clone(&live.host);
        let mut job = tokio::task::spawn_blocking(move || {
            std::panic::catch_unwind(AssertUnwindSafe(|| host.compile()))
        });
        // The spinner hint only for compiles a reader could notice.
        let mut hinted = false;
        let result = tokio::select! {
            r = &mut job => r,
            () = tokio::time::sleep(COMPILING_HINT_AFTER) => {
                let _ = live.events.send(Event::Compiling { rev });
                hinted = true;
                job.await
            }
        };
        match result {
            Ok(Ok(Ok(output))) => publish(&live, rev, output, hinted),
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

fn publish(live: &Arc<Live>, rev: u64, mut output: CompileOutput, hinted: bool) {
    output.manifest.dev_rev = Some(rev);
    let previous = live.snapshot();
    let (changed, removed) = diff(&previous.output, &output);
    // A change that does not affect the map (a log file, an unrelated file, a save
    // without edits) is not broadcast: nothing on screen would change. After a
    // `Fatal` (banner) or a `Compiling` hint (spinner) an update is always sent, so
    // the shell can clear them.
    let unchanged = changed.is_empty()
        && removed.is_empty()
        && previous.output.manifest.content_hash == output.manifest.content_hash;
    let after_fatal = live.fatal_shown.swap(false, Ordering::SeqCst);
    let snapshot = Arc::new(Snapshot { rev, output });
    live.swap(Arc::clone(&snapshot));
    if !unchanged || after_fatal || hinted {
        let _ = live.events.send(Event::Updated {
            snapshot,
            changed,
            removed,
        });
    }
    live.generation.fetch_add(1, Ordering::SeqCst);
    schedule_auto_baseline(live);
}

fn fatal(live: &Live, rev: u64, code: &str, message: String) {
    eprintln!("scopic: {code}: {message} (keeping the last good map)");
    live.fatal_shown.store(true, Ordering::SeqCst);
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
