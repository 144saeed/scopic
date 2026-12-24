# scopic-cli

The `scopic` command line tool: **zoom into how your code is understood.**

ScOpic is a file-based, language-agnostic codebase and research knowledge explorer
that links mathematical theory (MyST/LaTeX), narrative, interactive results and
live-sliced source code in a navigable semantic zoom hierarchy.

```sh
cargo install --git https://github.com/144saeed/scopic --locked scopic-cli
```

This installs a `scopic` binary (ScOpic is not published on crates.io yet). Building needs a C compiler (the tree-sitter
grammars are C); Node.js is not needed. Prebuilt binaries, installers and the PyPI
and npm packages are listed in the
[repository README](https://github.com/144saeed/scopic#install).

The crate is named `scopic-cli` because `scopic` on crates.io is an unrelated tool,
which also installs a `scopic` binary.

Dual-licensed under MIT or Apache-2.0, at your option.
