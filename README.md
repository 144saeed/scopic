# ScOpic

**Zoom into how your code is understood.**

ScOpic (`scopic`) turns a repository into a zoomable map of explanations: Markdown
"Ports" that nest like the system they describe, quote live code, carry equations,
plots and diagrams, and are checked against the code whenever it changes. The map is
plain files in your repository; the result is a static site or one HTML file that
opens anywhere, offline.

**[Live demo](https://144saeed.github.io/scopic/)**: a map of ScOpic's own code, from
Markdown and source to the page you read it on, checked against the code in CI. A
second example, [the heat equation](https://144saeed.github.io/scopic/heat/), goes
from the PDE down to the loop that computes it.

- **Semantic zoom.** Cards zoom *into* parts; zooming out always returns to the one
  parent. Related Ports are reached by a sideways *teleport*, so inside and related
  never look the same.
- **The map cannot silently lie.** Anchors bind explanations to symbols in Rust, C,
  C++, Python, TypeScript/JavaScript and Fortran. `scopic check` reports code that
  moved, changed or disappeared since you last reviewed it, locally and in CI.
- **Theory next to code.** MyST Markdown with KaTeX math, numbered equations linked
  both ways to the code that implements them, Mermaid diagrams whose boxes zoom,
  Plotly and Vega-Lite plots, sandboxed HTML demos.
- **Local and portable.** One binary, no account, no server, no network, no telemetry.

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
| From source (Rust) | `cargo install --git https://github.com/144saeed/scopic --locked scopic-cli` | the same command with `--force` |

- The scripts install to `~/.local/bin` (Windows: `%LOCALAPPDATA%\scopic\bin`) and
  verify the download against the release's `SHA256SUMS`. Set `SCOPIC_VERSION=0.1.0` for
  a specific version or `SCOPIC_INSTALL_DIR` for another directory.
- Archives for every platform, with checksums and build provenance, are on the
  [Releases](https://github.com/144saeed/scopic/releases) page.
- Building from source needs a C compiler (the tree-sitter grammars are C).
- Check what you have with `scopic version`.

## Quick start

```sh
cd my-project
scopic init      # write .scopic/: a root Port from README.md, one Port per module
scopic serve     # live preview at http://127.0.0.1:4747
scopic check     # what changed in the code since the map was last reviewed?
scopic build --single-file   # one HTML file in .scopic/dist/ to share
```

Then make the scaffold yours: the [User Guide](docs/USER_GUIDE.md) covers writing
Ports, anchors, drift review, diagrams and plots, building, and every command.

## Documentation

- [User Guide](docs/USER_GUIDE.md): everything ScOpic 0.1 does.
- Map sources: [ScOpic's own map](.scopic/) and the
  [heat-equation showcase](examples/showcase/), both in the live demo.
- [CHANGELOG](CHANGELOG.md).
- Design documents: the [product blueprint](docs/PRODUCT_BLUEPRINT.md) (what ScOpic
  is for and where it is going) and the [architecture specification](docs/CORE_ARCHITECTURE.md).
  They describe planned features too; the User Guide says what is available now.

## Status

> ⚠️ **Pre-release.** ScOpic is under active development towards v0.1; formats and
> commands may still change. Until the first release the PyPI and npm packages
> (`scopic`) are name placeholders (`0.0.0`) and the install commands above do not
> work yet.

## Contributing and security

Issues and pull requests are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md). Report
vulnerabilities privately as described in [SECURITY.md](SECURITY.md).

## License

Dual-licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT License ([LICENSE-MIT](LICENSE-MIT))

at your option. Unless you state otherwise, any contribution you submit for inclusion
in ScOpic is dual-licensed as above, without additional terms.
