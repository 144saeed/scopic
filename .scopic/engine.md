---
id: engine
title: Compilation Engine
summary: Pure compilation pipeline turning `.scopic/` ports and source symbols into `MapIR` and `PortIR`.
---

The engine orchestrates parsing and symbol extraction in sequence before emitting validated IR.

```{portal} parser
:label: Step A: MyST & Directive Parser
How Markdown files and directives are parsed into PortAst.
```

```{portal} symbols
:label: Step B: Tree-sitter Symbol Extractor
How live Rust and Python AST definitions are extracted and hashed.
```
