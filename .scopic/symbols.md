---
id: symbols
title: Tree-sitter Symbol Extractor
summary: Extracts semantic AST spans and computes comment-insensitive hashes.
---

This stage resolves `#symbol` anchors against live Rust and Python source files.

```{anchor} crates/scopic-symbols/src/ts_extractor.rs#TreeSitterExtractor
:caption: Tree-sitter symbol extraction and hashing
```

**Previous stage:** anchors are written in Ports parsed by the {port}`MyST & Directive Parser <parser>`.
