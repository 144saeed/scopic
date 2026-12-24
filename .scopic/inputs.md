---
id: inputs
title: "Inputs: a map beside the code"
summary: A .scopic/ folder of Markdown Ports, a scop.toml, and the repository itself.
---

A map is a folder, usually `.scopic/` at the root of a repository:

| File | What it holds |
| --- | --- |
| `scop.toml` | Map title, root Port, where the target code is, build options |
| `*.md` | One **Port** per file: a page of the map, in MyST Markdown |
| `scop.lock` | The code each anchor showed when it was last reviewed (see {port}`Drift <drift>`) |

ScOpic only **reads** the repository. Two seams keep it that way: `MapFileSystem`
for the map folder and `SourceProvider` for the target code. Tests swap both for
in-memory files.

```{anchor} crates/scopic-config/src/toml_cfg.rs#MapConfig
:caption: `scop.toml`, parsed. Unknown keys are kept and reported, not dropped
:collapse: signature
```

```{anchor} crates/scopic-source/src/lib.rs#SourceProvider
:caption: Read-only access to the target repository
```

**Next:** each Port file is {port}`parsed <parse>`.
