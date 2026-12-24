---
id: compile-code
title: The compiler in code
summary: compile, CompileInputs and CompileOutput.
---

Everything the compiler may read comes in through `CompileInputs`. The file
systems are traits, so tests compile maps held in memory:

```{anchor} crates/scopic-engine/src/lib.rs#CompileInputs
:caption: Config, map files, source, extractors and renderers, mode, lock, cache
```

```{anchor} crates/scopic-engine/src/lib.rs#CompileOutput
:caption: The manifest, one shard per Port, assets, diagnostics, and what each anchor resolves to now
:collapse: signature
```

In debug builds every output is checked against the IR invariants before it leaves:

```{anchor} crates/scopic-engine/src/lib.rs#compile
:caption: The entry point
```
