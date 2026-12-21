//! File watcher (§10.2): map dir and target root, 75 ms debounce, noise filtered,
//! falling back to polling when the OS watch limit is reached.

use crate::live::Live;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use notify_debouncer_full::notify::{
    self, EventKindMask, PollWatcher, RecommendedWatcher, RecursiveMode, Watcher,
};
use notify_debouncer_full::{
    Config, DebounceEventResult, Debouncer, FileIdCache, NoCache, RecommendedCache,
    new_debouncer_opt,
};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Quiet period before a burst of events triggers one compile.
pub const DEBOUNCE: Duration = Duration::from_millis(75);
/// Poll interval of the fallback watcher.
const POLL_INTERVAL: Duration = Duration::from_secs(1);
/// Directories whose changes never affect the map.
const NOISE_DIRS: [&str; 5] = [".git", ".cache", "dist", "node_modules", "target"];

/// What to watch.
#[derive(Clone, Debug)]
pub struct WatchRoots {
    /// The map directory (`.scopic/`): every change counts.
    pub map_dir: PathBuf,
    /// The target repository root: `.gitignore`d paths are dropped.
    pub target_root: PathBuf,
}

/// Keeps the watcher alive; dropping it stops watching.
pub enum WatchGuard {
    Native(Debouncer<RecommendedWatcher, RecommendedCache>),
    Polling(Debouncer<PollWatcher, NoCache>),
}

/// Which paths trigger a recompile.
struct Filter {
    roots: WatchRoots,
    gitignore: Gitignore,
}

impl Filter {
    fn new(roots: WatchRoots) -> Self {
        let mut b = GitignoreBuilder::new(&roots.target_root);
        let _ = b.add(roots.target_root.join(".gitignore"));
        let gitignore = b.build().unwrap_or_else(|_| Gitignore::empty());
        Self { roots, gitignore }
    }

    fn relevant(&self, path: &Path) -> bool {
        // Directory events (e.g. Windows reports the parent of a written file) carry
        // no content change; the files inside report their own events.
        if path.is_dir() {
            return false;
        }
        if let Ok(rel) = path.strip_prefix(&self.roots.map_dir) {
            return !rel.as_os_str().is_empty() && !has_noise(rel);
        }
        let Ok(rel) = path.strip_prefix(&self.roots.target_root) else {
            return false;
        };
        // A bare root event (directory metadata) carries no file change.
        !rel.as_os_str().is_empty()
            && !has_noise(rel)
            && !self
                .gitignore
                .matched_path_or_any_parents(rel, path.is_dir())
                .is_ignore()
    }
}

/// Resolve `.` and `..` lexically. Not `canonicalize`: that adds `\\?\` on Windows
/// and resolves symlinks, which event paths do not.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push(c);
                }
            }
            other => out.push(other),
        }
    }
    out
}

/// The server's own `scop.lock` write (it recompiles by itself): no feedback loop.
fn own_lock_write(path: &Path, live: &Live) -> bool {
    path.file_name().is_some_and(|n| n == "scop.lock")
        && std::fs::read(path).is_ok_and(|bytes| live.is_self_write(&bytes))
}

/// Noise directories, and hidden files such as the `.tmpXXXX` file of an atomic
/// `scop.lock` write.
fn has_noise(rel: &Path) -> bool {
    let hidden_file = rel
        .file_name()
        .is_some_and(|n| n.to_string_lossy().starts_with('.') && n != ".gitignore");
    hidden_file
        || rel.components().any(|c| {
            let name = c.as_os_str().to_string_lossy();
            NOISE_DIRS.contains(&name.as_ref())
        })
}

/// Start watching; relevant changes call [`Live::request_compile`].
///
/// # Errors
/// If neither the native nor the polling watcher can watch the roots.
pub fn start(roots: &WatchRoots, live: &Arc<Live>) -> notify::Result<WatchGuard> {
    // Events carry absolute, normalised paths: a relative root (`.scopic`) or one
    // with `..` (`[target] path = ".."` → `/repo/.scopic/..`) would match nothing.
    let roots = &WatchRoots {
        map_dir: normalize(&std::path::absolute(&roots.map_dir)?),
        target_root: normalize(&std::path::absolute(&roots.target_root)?),
    };
    let filter = Arc::new(Filter::new(roots.clone()));
    let handler = {
        let filter = Arc::clone(&filter);
        let live = Arc::clone(live);
        move |result: DebounceEventResult| {
            if let Ok(events) = result
                && events
                    .iter()
                    .flat_map(|e| e.paths.iter())
                    .any(|p| filter.relevant(p) && !own_lock_write(p, &live))
            {
                live.request_compile();
            }
        }
    };
    let config = Config::default().with_timeout(DEBOUNCE);
    let native = new_debouncer_opt::<_, RecommendedWatcher, _>(
        config,
        handler.clone(),
        RecommendedCache::new(),
    )
    .and_then(|d| watch_all(d, roots));
    match native {
        Ok(d) => Ok(WatchGuard::Native(d)),
        Err(e) if matches!(e.kind, notify::ErrorKind::MaxFilesWatch) || is_enospc(&e) => {
            eprintln!(
                "warning[SCOP-S701]: the OS file-watch limit is reached; polling every {}s instead.\n  \
                 help: on Linux raise it, e.g. `sudo sysctl fs.inotify.max_user_watches=524288`",
                POLL_INTERVAL.as_secs()
            );
            let config = Config::default().with_timeout(DEBOUNCE).with_notify_config(
                notify::Config::default()
                    .with_event_kinds(EventKindMask::CORE)
                    .with_poll_interval(POLL_INTERVAL),
            );
            let polling = new_debouncer_opt::<_, PollWatcher, _>(config, handler, NoCache)?;
            Ok(WatchGuard::Polling(watch_all(polling, roots)?))
        }
        Err(e) => Err(e),
    }
}

fn watch_all<T: Watcher, C: FileIdCache>(
    mut d: Debouncer<T, C>,
    roots: &WatchRoots,
) -> notify::Result<Debouncer<T, C>> {
    d.watch(&roots.map_dir, RecursiveMode::Recursive)?;
    if !roots.target_root.starts_with(&roots.map_dir) {
        d.watch(&roots.target_root, RecursiveMode::Recursive)?;
    }
    Ok(d)
}

fn is_enospc(e: &notify::Error) -> bool {
    matches!(&e.kind, notify::ErrorKind::Io(io) if io.raw_os_error() == Some(28))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_drops_noise_and_gitignored_target_paths() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().to_path_buf();
        std::fs::write(root.join(".gitignore"), "build/\n*.log\n").expect("gitignore");
        let f = Filter::new(WatchRoots {
            map_dir: root.join(".scopic"),
            target_root: root.clone(),
        });
        assert!(f.relevant(&root.join(".scopic/index.md")));
        assert!(f.relevant(&root.join(".scopic/scop.lock")));
        assert!(!f.relevant(&root.join(".scopic/dist/index.html")));
        assert!(f.relevant(&root.join("src/lib.rs")));
        assert!(!f.relevant(&root.join("build/out.rs")));
        assert!(!f.relevant(&root.join("run.log")));
        assert!(!f.relevant(&root.join(".git/index")));
        assert!(!f.relevant(&root.join("target/debug/x")));
        assert!(!f.relevant(Path::new("/elsewhere/file.rs")));
        assert!(!f.relevant(&root));
        assert!(
            !f.relevant(&root.join(".scopic/.tmpA1b2C3")),
            "atomic-write temp file"
        );
        assert!(f.relevant(&root.join(".gitignore")));
        std::fs::create_dir_all(root.join("src")).expect("src dir");
        assert!(!f.relevant(&root.join("src")), "directory events");
        std::fs::create_dir_all(root.join(".scopic")).expect("map dir");
        assert!(!f.relevant(&root.join(".scopic")));
        assert_eq!(
            normalize(Path::new("/r/.scopic/../src/./a.rs")),
            PathBuf::from("/r/src/a.rs")
        );
    }
}
