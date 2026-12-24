---
id: parse-code
title: The parser in code
summary: parse_port and PortAst.
---

Bytes in, tree out. Invalid UTF-8 becomes a diagnostic (`SCOP-P100`), not an error:

```{anchor} crates/scopic-myst/src/parser.rs#parse_port
:caption: Entry point of the MyST parser
```

```{anchor} crates/scopic-myst/src/ast.rs#PortAst
:caption: The result: frontmatter, blocks with spans, diagnostics, and a hash of the source
```
