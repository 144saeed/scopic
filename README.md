# ScOpic

**Zoom into how your code is understood.**

ScOpic (`scopic`) is a file-based, language-agnostic codebase and research knowledge explorer that links mathematical theory (MyST/LaTeX), narrative, interactive results, and live-sliced source code in a navigable semantic zoom hierarchy.

## Documentation

- [Product Blueprint (v1.0 — Locked)](docs/PRODUCT_BLUEPRINT.md)
- [Core Architecture & Engineering Specification (v1.0 — Locked)](docs/CORE_ARCHITECTURE.md)

## Install

Pick one channel. Each installs the same single `scopic` executable (no runtime
dependencies; Linux builds are static and run on any distribution).

| Channel | Install | Update |
| --- | --- | --- |
| Linux, macOS (script) | `curl -fsSL https://github.com/144saeed/scopic/releases/latest/download/install.sh \| sh` | run the same command again |
| Windows (PowerShell) | `irm https://github.com/144saeed/scopic/releases/latest/download/install.ps1 \| iex` | run the same command again |
| Python | `pipx install scopic` (or `uv tool install scopic`) | `pipx upgrade scopic` (or `uv tool upgrade scopic`) |
| Node.js | `npm install -g scopic` | `npm update -g scopic` |
| Try without installing | `npx scopic --help` or `uvx scopic --help` | `npx scopic@latest …` |
| Rust | `cargo install scopic-cli --locked` | `cargo install scopic-cli --locked` again |

- The scripts install to `~/.local/bin` (Windows: `%LOCALAPPDATA%\scopic\bin`) and
  verify the download against the release's `SHA256SUMS`. Set `SCOPIC_VERSION=0.1.0` for
  a specific version or `SCOPIC_INSTALL_DIR` for another directory.
- Archives for every platform, with checksums and build provenance, are on the
  [Releases](https://github.com/144saeed/scopic/releases) page.
- `cargo install` needs a C compiler (the tree-sitter grammars are C). The crate is
  `scopic-cli` because `scopic` on crates.io is an unrelated tool that also installs a
  `scopic` binary.
- Check what you have with `scopic version`.

Then, in a repository:

```sh
scopic init     # write .scopic/ with a starting map of your code
scopic serve    # preview with live reload
scopic build    # write the static site to .scopic/dist/
```

## Status

> ⚠️ **Pre-release.** ScOpic is under active development towards v0.1; formats and
> commands may still change. Until the first release the packages on crates.io
> (`scopic-cli`), PyPI and npm (`scopic`) are name placeholders (`0.0.0`) and the
> install commands above do not work yet.

Milestones M0–M10 of the [architecture plan](docs/CORE_ARCHITECTURE.md) are done; the
first release (v0.1.0) is next. See [CHANGELOG.md](CHANGELOG.md).

## License

Dual-licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option.
