---
id: parser
title: MyST & Directive Parser
summary: Parses YAML frontmatter, headings, and ScOpic directives with exact line spans.
---

This stage converts raw `.md` bytes into structured `PortAst` nodes.

```{anchor} crates/scopic-myst/src/parser.rs#parse_port
:caption: Entry point of the MyST parser
```

---
**Next Step in Workflow (Adjacent Stage):**

```{portal} symbols
:label: → Next: Tree-sitter Symbol Extractor
Jump laterally to the symbol extraction stage without returning to the parent.
```
