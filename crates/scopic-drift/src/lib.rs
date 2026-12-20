//! Drift core (§3.5, §7.4, §7.5): the `scop.lock` model, its deterministic writer,
//! the region normaliser and the baseline comparison. Pure: no file I/O (the CLI
//! writes the lock atomically).

mod compare;
mod lock;
mod region;

pub use compare::{Baseline, compare_with_baseline};
pub use lock::{
    AnchorKind, LOCK_FILE, LOCK_VERSION, LockAnchor, LockError, LockFile, LockScaffold,
    NORMALIZER_VERSION,
};
pub use region::{find_region, region_hash};
