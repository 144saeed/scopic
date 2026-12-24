---
id: parse
title: "Parse: MyST into a syntax tree"
summary: scopic-myst turns each Port file into a PortAst with exact source spans.
---

`scopic-myst` reads a subset of MyST Markdown: YAML frontmatter, paragraphs, lists,
tables, math, footnotes, and **directives** such as `{portal}`, `{anchor}`,
`{diagram}` and `{plot}`.

The parser never fails on a bad file. It returns a `PortAst` with every block it
could read and a diagnostic for every problem, each with a line and column, so
`scopic check` and the dev server can point at the exact place.

```{portal} parse-code
:summary: The entry point and the tree it returns
```

**Next:** `{anchor}` directives are {port}`resolved against the code <anchors>`.
