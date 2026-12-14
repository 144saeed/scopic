---
id: symbols
title: Tree-sitter Symbol Extractor
summary: Extracts semantic AST spans and computes comment-insensitive hashes.
---

This stage resolves `#symbol` anchors against live Rust and Python source files.

```{anchor} crates/scopic-symbols/src/ts_extractor.rs#extract_symbol
:caption: Tree-sitter symbol extraction and hashing
```

---
**Previous Step in Workflow (Adjacent Stage):**

```{portal} parser
:title: ← Prev: MyST & Directive Parser
Jump back laterally to the Markdown parsing stage.
```
