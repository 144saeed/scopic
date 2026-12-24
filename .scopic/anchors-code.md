---
id: anchors-code
title: Extractors in code
summary: The Extractor trait and TreeSitterExtractor.
---

Every language implements one trait. `extract` returns all symbols of a file, each
with its lines and normalised body hash:

```{anchor} crates/scopic-plugin-api/src/extractor.rs#Extractor
:caption: The extractor seam (one per language or format)
:collapse: signature
```

The built-in implementation is driven by a per-language configuration: a
Tree-sitter grammar and the queries that say what counts as a symbol.

```{anchor} crates/scopic-symbols/src/ts_extractor.rs#TreeSitterExtractor
:caption: Tree-sitter symbol extraction and hashing
```
