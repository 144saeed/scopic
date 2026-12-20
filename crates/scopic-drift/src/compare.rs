//! Baseline comparison after a successful resolution (§7.4 "Comparison after S1").

use crate::lock::{AnchorKind, LockAnchor};

/// Outcome of comparing the current resolution with `scop.lock`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Baseline {
    /// No entry → Fresh + `SCOP-A504`.
    Unbaselined,
    /// The entry records another target or anchor kind (the `{anchor}` argument was
    /// edited) → treated as unbaselined; `--baseline` replaces it.
    Retargeted,
    /// Same normalised hash (line shifts are invisible by design).
    Fresh,
    /// Different hash, kind or normaliser → Changed (`SCOP-A502`).
    Changed,
}

/// Compare `current` (what the anchor resolves to now) with its lock entry.
/// Symbol anchors compare `body_hash`; region and file anchors `region_hash`.
#[must_use]
pub fn compare_with_baseline(current: &LockAnchor, baseline: Option<&LockAnchor>) -> Baseline {
    let Some(base) = baseline else {
        return Baseline::Unbaselined;
    };
    if base.kind != current.kind || base.target != current.target {
        return Baseline::Retargeted;
    }
    if base.normalizer != current.normalizer {
        return Baseline::Changed;
    }
    let same = match current.kind {
        AnchorKind::Symbol => base.body_hash.is_some() && base.body_hash == current.body_hash,
        AnchorKind::Region | AnchorKind::File => {
            base.region_hash.is_some() && base.region_hash == current.region_hash
        }
    };
    if same {
        Baseline::Fresh
    } else {
        Baseline::Changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(
        kind: AnchorKind,
        body: Option<&str>,
        region: Option<&str>,
        lines: [u32; 2],
    ) -> LockAnchor {
        LockAnchor {
            key: "p/a".to_owned(),
            target: "src/a.py#f".to_owned(),
            kind,
            lang: None,
            file: "src/a.py".to_owned(),
            path: None,
            body_hash: body.map(str::to_owned),
            normalizer: 1,
            lines,
            region_hash: region.map(str::to_owned),
            acked_rev: None,
        }
    }

    #[test]
    fn symbol_and_region_comparison() {
        let now = rec(AnchorKind::Symbol, Some("h1"), None, [10, 20]);
        assert_eq!(compare_with_baseline(&now, None), Baseline::Unbaselined);
        let shifted = rec(AnchorKind::Symbol, Some("h1"), None, [1, 11]);
        assert_eq!(compare_with_baseline(&now, Some(&shifted)), Baseline::Fresh);
        let edited = rec(AnchorKind::Symbol, Some("h2"), None, [10, 20]);
        assert_eq!(
            compare_with_baseline(&now, Some(&edited)),
            Baseline::Changed
        );
        let other_kind = rec(AnchorKind::Region, None, Some("h1"), [10, 20]);
        assert_eq!(
            compare_with_baseline(&now, Some(&other_kind)),
            Baseline::Retargeted
        );
        let mut other_target = shifted.clone();
        other_target.target = "src/b.py#f".to_owned();
        assert_eq!(
            compare_with_baseline(&now, Some(&other_target)),
            Baseline::Retargeted
        );
        let mut old_norm = shifted.clone();
        old_norm.normalizer = 0;
        assert_eq!(
            compare_with_baseline(&now, Some(&old_norm)),
            Baseline::Changed
        );

        let region = rec(AnchorKind::Region, None, Some("r1"), [3, 4]);
        assert_eq!(
            compare_with_baseline(&region, Some(&region)),
            Baseline::Fresh
        );
        let changed = rec(AnchorKind::Region, None, Some("r2"), [3, 4]);
        assert_eq!(
            compare_with_baseline(&region, Some(&changed)),
            Baseline::Changed
        );
    }
}
