# Changelog

All notable changes to ScOpic are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow
[Semantic Versioning](https://semver.org/) (before 1.0, a minor version may change
formats and commands). How 0.1.0 came to be, milestone by milestone, is in
[docs/DEVELOPMENT_LOG.md](docs/DEVELOPMENT_LOG.md).

## [Unreleased]

## [0.1.2] - 2026-12-25

### Fixed

- `scopic init` no longer writes anchors that `scopic check` rejects: a name that a
  nested symbol shares (`escape` and `tests.escape`) or that two files of one module
  define is no longer anchored. Before, a fresh map of some repositories failed with
  `SCOP-A505` or kept reporting `SCOP-A504`.
- `scopic init` reduces every relative link of the README to its text, also when the
  link text wraps onto the next line and for reference links (`[text][label]`), so the
  seeded root Port has no `SCOP-P107` warnings.
- Two anchors with the same name in one Port are now an error (`SCOP-A511`, add
  `:name:`), as documented; before, they shared one `scop.lock` entry.

### Added

- The PyPI and npm pages link to the live demo (and, on PyPI, the User Guide).

## [0.1.1] - 2026-12-25

The first release on npm. ScOpic itself is unchanged from 0.1.0.

### Fixed

- The npm packages (`scopic` and `@scopic-cli/<platform>`) are published. 0.1.0
  reached PyPI only: its npm step failed, so it has no npm packages, installers or
  GitHub Release. Use 0.1.1.

### Added

- Docs: update and uninstall commands for every install method, a ready GitHub
  Actions workflow (check on pull requests, publish the map on Pages), and a
  troubleshooting table in the User Guide.

## [0.1.0] - 2026-12-24

The first release.

### Added

- **Maps of understanding.** A map is a folder of MyST Markdown Ports in `.scopic/`
  next to the code, nested as a tree: cards zoom into child Ports, zooming out returns
  to the one parent, and cross-links (`{port}` roles, frontmatter `links:`) teleport
  sideways.
- **`scopic init`** scaffolds a map from the repository: a root Port seeded from
  `README.md`, one Port per module (Cargo, npm, Python and CMake projects, or top-level
  directories) with anchors to its public symbols, and suggested plots from
  `results/**/*.json`. It never overwrites a file; `init --update` adds new modules only.
- **Live code anchors** to symbols, qualified symbols, line regions or whole files in
  Rust, C, C++, Python, TypeScript, TSX, JavaScript and Fortran, with syntax
  highlighting, emphasised lines, folding and `:implements:` links to equations.
- **Drift detection.** `scop.lock` records reviewed code; `scopic check` reports
  anchors as fresh, moved (found again by body hash), changed or broken, ignores
  reformatting and comments, and exits non-zero for CI (`--format github` for pull
  request annotations). `--baseline`, `--ack`, `--ack-all` and `--fix-moved` record
  reviews; lock merge conflicts are resolved from current sources.
- **Content:** KaTeX math with numbered, cross-referenced equations; figures; code
  blocks; admonitions; tables; footnotes; sanitised raw HTML; Mermaid, SVG, Graphviz and
  D2 diagrams whose nodes can zoom into Ports; Plotly and Vega-Lite plots; sandboxed
  HTML embeds.
- **`scopic serve`:** live preview that updates the open page in place, keeping the
  position; auto-baselines new anchors; "Mark reviewed" and open-in-editor buttons.
- **`scopic build`:** a static folder or one self-contained HTML file that opens from
  disk, offline, with no network requests; deterministic output; a size report and
  budgets.
- **Maps of repositories you do not own:** `init --external` keeps the map outside the
  repository, pins its revision and remote, warns when the checkout moves, and states
  the repository's licence when building.
- **Viewer:** keyboard navigation, screen-reader announcements, reduced-motion
  support, full screen, print stylesheet, deep links to every Port and equation.
- **Distribution:** prebuilt binaries for Linux, macOS and Windows on x64 and arm64
  with installers, checksums and build provenance; `pipx install scopic`;
  `npx scopic`; `cargo install --git`.
- **Documentation:** a [User Guide](docs/USER_GUIDE.md) and a
  [live demo](https://144saeed.github.io/scopic/): a map of ScOpic's own code, and the
  heat-equation showcase.

### Known limitations

- Trails (presentation paths), citations, search and a GitHub Action are planned, not
  in this release.
- `scopic serve` listens on `127.0.0.1` only.
- Graphviz and D2 diagrams need the tool installed and listed in `[build].diagram_tools`.
- ScOpic is not on crates.io yet; Rust users install from Git.
