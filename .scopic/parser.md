---
id: parser
title: MyST & Directive Parser
summary: Parses YAML frontmatter, headings, and ScOpic directives with exact line spans.
---

This stage converts raw `.md` bytes into structured `PortAst` nodes.

```{anchor} crates/scopic-myst/src/parser.rs#parse_port
:caption: Entry point of the MyST parser
```

**Next stage:** the symbols that anchors point at are resolved by the {port}`Tree-sitter Symbol Extractor <symbols>`.
