---
id: anchors
title: "Anchor: find the code a Port points at"
summary: Tree-sitter extractors resolve each {anchor} to a symbol and hash its body.
---

An `{anchor}` names code by **symbol**, not by line number:

```text
crates/scopic-myst/src/parser.rs#parse_port
```

`scopic-symbols` parses the file with Tree-sitter (Rust, C, C++, Python,
TypeScript, JavaScript, Fortran), finds the symbol and records its lines and a
**body hash**. The hash ignores comments and formatting, so reformatting a function
does not count as a change.

When the symbol cannot be found, ScOpic searches the repository for the same body
elsewhere: a renamed or moved function is reported as **Moved**, with a suggested
fix (`scopic check --fix-moved`).

Languages plug in through one trait, `Extractor`, in `scopic-plugin-api`.

```{portal} anchors-code
:summary: The extractor seam and the Tree-sitter implementation
```

**Next:** the hash is compared with the reviewed one: {port}`drift <drift>`.
