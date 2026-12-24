---
id: drift-code
title: Drift in code
summary: LockAnchor and compare_with_baseline.
---

One lock entry per anchor, keyed `<port>/<anchor-name>`:

```{anchor} crates/scopic-drift/src/lock.rs#LockAnchor
:caption: What `scop.lock` remembers about one anchor
:collapse: signature
```

The comparison itself is small. Line shifts are invisible by design: only the hash
of the body counts.

```{anchor} crates/scopic-drift/src/compare.rs#compare_with_baseline
:caption: Fresh, Changed, or not reviewed yet
```
