---
id: output-code
title: Output in code
summary: emit_bundle and the dev server router.
---

The bundle emitter writes the manifest, the shards, content-addressed assets and
the compiled shell, and returns a size report:

```{anchor} crates/scopic-bundle/src/lib.rs#emit_bundle
:caption: Write a bundle (folder or single file)
```

The dev server serves the shell and the current snapshot, and checks `Host` and
`Origin` on every request so other web pages cannot read your map:

```{anchor} crates/scopic-server/src/lib.rs#router
:caption: Routes of `scopic serve`
:collapse: signature
```
