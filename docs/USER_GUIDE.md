# ScOpic User Guide

This guide covers what ScOpic 0.1 does and how to use it. The design documents
([product blueprint](PRODUCT_BLUEPRINT.md), [architecture](CORE_ARCHITECTURE.md))
describe where the project is going; features they plan for later (Trails,
citations, search, a GitHub Action) are not in 0.1.

To install, update or uninstall ScOpic, see [Install](../README.md#install) in the
README. Check what you have with `scopic version`.

- [1. The idea in one minute](#1-the-idea-in-one-minute)
- [2. First map](#2-first-map)
- [3. Writing Ports](#3-writing-ports)
- [4. Anchoring code](#4-anchoring-code)
- [5. Keeping the map honest: drift](#5-keeping-the-map-honest-drift)
- [6. Rich content](#6-rich-content)
- [7. Building and sharing](#7-building-and-sharing)
- [8. Maps of repositories you do not own](#8-maps-of-repositories-you-do-not-own)
- [9. Configuration (`scop.toml`)](#9-configuration-scoptoml)
- [10. Command reference](#10-command-reference)
- [11. Reading the viewer](#11-reading-the-viewer)
- [12. ScOpic in CI (GitHub Actions)](#12-scopic-in-ci-github-actions)
- [13. Troubleshooting](#13-troubleshooting)

## 1. The idea in one minute

A **map** is a folder of Markdown files, `.scopic/`, next to your code. Each file is a
**Port**: one focused explanation (an overview, a subsystem, an equation, a loop).
Ports nest: a **portal** card in a Port zooms into a child Port, and zooming out
always returns to its one parent. Ports can quote live code through **anchors**;
`scopic check` tells you when that code has changed since you last reviewed the
explanation. `scopic build` turns the map into a static site or a single HTML file
that opens anywhere, offline.

## 2. First map

```sh
cd my-project
scopic init     # write .scopic/: a root Port from README.md, one Port per module
scopic serve    # open http://127.0.0.1:4747, live reload as you edit
```

`init` never overwrites anything: every generated Port starts with a `% scaffold`
comment and lots of `TODO`s, and is yours to rewrite. Run `scopic init --update`
later to add Ports for modules that appeared since.

Commit `.scopic/` (including `scop.lock`). `.scopic/.gitignore` already keeps build
output (`dist/`) and caches out of Git.

## 3. Writing Ports

A Port is MyST Markdown with YAML frontmatter:

````markdown
---
id: solver
title: The Solver
summary: Time stepping and the stability limit.
parent: index
---

The solver advances the state one step at a time.

```{portal} stability
:summary: Why the step size is limited
```
````

| Frontmatter key | Meaning |
| --- | --- |
| `id` | Stable identifier (lowercase, digits, `-`). Default: derived from the file path (`solver/index.md` → `solver`). `scopic check --fix-ids` writes the derived ids in. |
| `title`, `summary` | Shown on the Port and on cards that point at it. |
| `parent` | Canonical parent, when no `{portal}` in another Port already makes this Port its child. The child then gets an automatic card in the parent. |
| `order`, `group`, `emphasis` | Card layout hints: ordering, a heading to group cards under, and `primary` / `normal` / `minor`. |
| `aliases` | Other ids that resolve to this Port (old names, short forms). |
| `links` | Typed cross-links: a list of `{to, type, label}`, where `type` is `see-also`, `implements`, `derives-from`, `uses` or `validates`. |
| `tags` | Free-form tags. |

**Structure.** The map is a tree: every Port except the root has exactly one parent.
A `{portal}` to a Port that is not your child is drawn as a *teleport* card instead
of creating a second parent. Relations that are not containment are cross-links:
`` {port}`other-id` `` inline, or frontmatter `links:`. In the viewer, zoom always
means *inside*, and a sideways slide means *related*.

**Supported MyST.** Headings, paragraphs, emphasis, lists, tables, block quotes,
footnotes, links (`http(s)`, `mailto:` and `#` only), inline math `$…$`, display
math `$$…$$` with `(label)=` or a `{math}` directive with `:label:`, colon fences
(`:::{note}`), and raw HTML (sanitised). MyST features outside this subset produce a
warning (`SCOP-P105`) and are shown as plain text or code, never silently dropped.

| Role | Example | Result |
| --- | --- | --- |
| `port` | `` {port}`Numerics <numerics>` `` | Link to a Port (teleport) |
| `eq` | `` {eq}`eq-heat` `` | Numbered link to a labelled equation, wherever it lives |
| `ref` | `` {ref}`fig-rod` `` | Link to a labelled figure or equation |
| `sym` | `` {sym}`ftcs_step <src/heat.rs#ftcs_step>` `` | Inline reference to a code symbol |
| `math`, `sub`, `sup` | `` {math}`\alpha` `` | Inline math, sub- and superscript |

## 4. Anchoring code

An `{anchor}` shows a live slice of your code:

````markdown
```{anchor} src/heat.rs#ftcs_step
:implements: eq-ftcs
:caption: One forward-time, centred-space step
```
````

| Target | Example | Notes |
| --- | --- | --- |
| Symbol | `src/heat.rs#ftcs_step` | Preferred: survives line shifts and moves |
| Qualified symbol | `py/run.py#Experiment.run` | Classes, impls, namespaces, modules |
| Region | `src/kernel.f90:L120-L158` | When the code is not a symbol of its own (a loop) |
| Whole file | `scripts/run_case.sh` | For short files |

When a name matches more than one symbol, `check` lists the candidates (`SCOP-A505`);
pick one with `path#name~2` or qualify it.

| Option | Meaning |
| --- | --- |
| `:name:` | Anchor name (default: the symbol name), used in lock keys `<port>/<name>` |
| `:implements:` | Equation label(s) this code implements: linked both ways |
| `:caption:` | Caption (MyST inline: math and roles work) |
| `:emphasize-lines:` | Highlighted lines, relative to the slice (`2-4,7`) |
| `:collapse:` | `full` (default) or `signature`: fold the body behind a toggle |
| `:context:` | Region anchors: extra lines around the region (0–10) |
| `:lang:` | Override the language used for highlighting and parsing |

**Languages:** Rust, C, C++, Python, TypeScript, TSX, JavaScript and Fortran.
`.h` files are C unless `[sources.languages] h = "cpp"`.

## 5. Keeping the map honest: drift

`scop.lock` records the code each anchor showed when you last reviewed it. On every
compile ScOpic compares:

| State | Meaning | Severity |
| --- | --- | --- |
| Fresh | Same code as reviewed (reformatting and comments do not count) | — |
| Moved | Same code, found elsewhere (renamed, moved file, shifted region) | info |
| Changed | The code differs from what you reviewed | warning |
| Broken | Not found | error |
| Unreviewed | No lock entry yet | warning (configurable) |

The workflow:

```sh
scopic check                   # report; never writes anything
scopic check --baseline        # record new anchors, forget removed ones
scopic check --ack solver      # I re-read Port `solver`; its code is reviewed
scopic check --ack solver/ftcs_step   # just one anchor
scopic check --ack-all         # everything that changed is reviewed
scopic check --fix-moved       # rewrite moved anchors' arguments in the Port files
```

`scopic serve` baselines new anchors by itself and shows a **Mark reviewed** button on
changed ones. In CI:

```sh
scopic check --deny warnings --format github
```

exits 1 on errors (or warnings) and prints annotations GitHub shows on the pull
request. If two branches both change `scop.lock`, resolve the conflict with
`scopic check --baseline --resolve-lock-conflicts`.

## 6. Rich content

| Directive | Example | Notes |
| --- | --- | --- |
| `{portal}` | `` ```{portal} child-id `` | Card that zooms into a child. Options: `:title:`, `:summary:`, `:emphasis:`, `:group:`; a body becomes the card's teaser |
| `{math}` | `` ```{math} `` + `:label: eq-x` | Numbered display equation |
| `{figure}` | `` ```{figure} ./img/rod.svg `` | Local image, bundled. `:name:`, `:alt:`, `:width:`, `:align:`; the body is the caption |
| `{code-block}` | `` ```{code-block} rust `` | Highlighted code (plain fenced code is highlighted too). `:caption:`, `:emphasize-lines:`, `:linenos:` |
| Admonitions | `:::{note}` | `note`, `tip`, `important`, `warning`, `caution`, `danger`, `attention`, `hint`, `error`, `seealso`; `:title:` |
| `{diagram}` | `:::{diagram}` + `:lang: mermaid` | Mermaid inline or from a file; SVG files; Graphviz/D2 only if listed in `[build].diagram_tools` and installed. `:portals: node -> port, …` makes diagram boxes zoom into Ports |
| `{plot}` | `` ```{plot} results/growth.json `` | Plotly figure or Vega/Vega-Lite spec (≤ 5 MiB). `:height:`, `:caption:`, `:kind:`, `:validates: <port>` |
| `{embed}` | `` ```{embed} demo/ftcs.html `` | Self-contained HTML in a sandboxed frame with no network. `:height:`, `:caption:`, `:allow: popups downloads` |

Paths starting with `./` are relative to the Port file; other paths are relative to
the target repository. Nothing is fetched from the network: Bundles work offline, an
`{embed}` that references remote resources is reported (`SCOP-B608`), and plots load
no remote data.

## 7. Building and sharing

```sh
scopic build                   # static folder: .scopic/dist/ (opens from file://)
scopic build --single-file     # one self-contained HTML file: .scopic/dist/index.html
scopic build -o site/          # somewhere else
```

Both forms run without a server and without network access, in current Chrome,
Firefox, Safari and Edge. A build with errors writes nothing; `--keep-going` writes
anyway (exit 1) and `--allow-errors` writes and exits 0. After each build a size
report lists what takes space; budgets in `[build.budget]` turn sizes into warnings
or errors, and `--report json` prints the report for CI.

To publish on GitHub Pages, build the single file (or the folder) in a workflow and
deploy that directory; it needs no server-side support.

## 8. Maps of repositories you do not own

```sh
scopic init --external ./notes --repo ../the-library
scopic serve --map ./notes
```

The map lives in `./notes` with its own history; the library is only read. `scop.toml`
records the library's remote and revision. When the checkout moves to another
revision, `check` warns (`SCOP-B606`; `[target].pin_policy = "error"` or `"ignore"`
changes that) and `scopic check --repin` records the new one. Building an external map
prints the library's licence (`SCOP-B605`): redistributing its code excerpts is
subject to it.

## 9. Configuration (`scop.toml`)

```toml
format_version = 1

[map]
title = "Heat Equation, End to End"
root = "index"                 # id of the root Port

[target]
path = ".."                    # the repository, relative to the map directory

[sources]                      # which files anchors may resolve in
include = ["src/**", "py/**"]
exclude = ["**/generated/**"]

[math]
macros = { "\\pd" = "\\partial" }

[drift]
unbaselined = "warn"           # "warn" | "error" | "ignore"
show_in_bundle = true          # drift badges in built Bundles

[build]
output = "dist"                # relative to the map directory
single_file_name = "index.html"   # or "{map_slug}.scopic.html"
strict = false                 # warnings fail the build
diagram_tools = []             # ["dot", "d2"] to run Graphviz / D2 at build time

[build.budget]
single_file_warn = "8 MiB"
single_file_max = "32 MiB"
shard_warn = "512 KiB"

[serve]
port = 4747
editor = "code --goto {file}:{line}"
```

Every section is optional except `format_version` and `[map].title`. Unknown top-level
keys are reported (`SCOP-C003`), as are unknown frontmatter keys (`SCOP-P108`); unknown
keys inside a section are not checked yet.

## 10. Command reference

Global options: `--map <DIR>` (default: search upward for `.scopic/scop.toml`) and
`--repo <DIR>` (default: `[target].path`).

| Command | What it does |
| --- | --- |
| `scopic init [DIR]` | Scaffold `.scopic/`. `--update`: add Ports for new modules only. `--external <MAP_DIR>`: a map outside the repository |
| `scopic serve` | Live preview on `127.0.0.1` (`--port`, `--no-watch`). Answers only to `localhost` addresses |
| `scopic check` | Validate. `--format human\|json\|github`, `--deny warnings`, `--baseline`, `--ack <key\|port>…`, `--ack-all`, `--fix-moved`, `--fix-ids`, `--repin`, `--resolve-lock-conflicts` |
| `scopic build` | Bundle. `--single-file`, `-o/--out`, `--keep-going`, `--allow-errors`, `--report human\|json` |
| `scopic version` | Versions of ScOpic, its IR and embedded runtimes |

Exit codes: `0` success, `1` error diagnostics (or warnings with `--deny warnings`),
`2` usage or configuration error, `3` internal error. Every diagnostic has a code
(`SCOP-A502`, …), a location and usually a `help:` line.

## 11. Reading the viewer

| Action | Mouse / touch | Keyboard |
| --- | --- | --- |
| Zoom into a part | Click a card or a diagram box | `Enter` |
| Up to the parent | Breadcrumb; pinch in; scroll up past the top | `U` or `Backspace` |
| Back / forward (history) | Browser buttons | `Alt+←` / `Alt+→` |
| Root | Breadcrumb | `Home` |
| Full screen, help | — | `F`, `?` |

*Up* follows the tree; *Back* follows your history. After a teleport, Back returns
to where you were and Up goes to the new Port's own parent. Motion follows the system
reduced-motion setting (or the setting in the `?` dialog). Every Port has a link of
its own (`index.html#/numerics`), which you can share.

## 12. ScOpic in CI (GitHub Actions)

Save this as `.github/workflows/scopic.yml`. On every pull request it fails when an
anchor is broken, or when code changed since the Ports that show it were last reviewed
(annotations appear on the pull request). On every push to `main` it also publishes
the map on GitHub Pages; set *Settings → Pages → Source* to **GitHub Actions** first,
or delete the `pages` job.

```yaml
name: ScOpic

on:
  pull_request:
  push:
    branches: [main]

permissions:
  contents: read

jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v5
      - run: pipx install scopic==0.1.2
      - run: scopic check --deny warnings --format github

  pages:
    if: github.event_name == 'push'
    needs: check
    runs-on: ubuntu-latest
    permissions:
      pages: write
      id-token: write
    environment:
      name: github-pages
      url: ${{ steps.deploy.outputs.page_url }}
    steps:
      - uses: actions/checkout@v5
      - run: pipx install scopic==0.1.2
      - run: scopic build --single-file -o site
      - uses: actions/upload-pages-artifact@v5
        with:
          path: site
      - id: deploy
        uses: actions/deploy-pages@v5
```

- Pin the version (`scopic==0.1.2`) so a new ScOpic release never changes your CI by
  surprise; raise it when you update.
- `--deny warnings` also fails on Changed and unreviewed anchors. Drop it to fail on
  errors (Broken anchors, bad links, topology) only.
- When the check fails because code changed: read the Port again, then run
  `scopic check --ack <port>` locally and commit `scop.lock` (§5).
- The map is in a subdirectory, or not in `.scopic/`? Add `--map <dir>` to both
  commands.

## 13. Troubleshooting

| Symptom | Cause and fix |
| --- | --- |
| macOS: *"scopic" cannot be opened because Apple cannot check it* | The binaries are not notarized, and macOS blocks files downloaded with a browser. Install with the script, pipx or npm (they are not affected), or clear the flag once: `xattr -d com.apple.quarantine ./scopic` |
| Windows: *Windows protected your PC* (SmartScreen) | The binaries are not signed. Choose *More info → Run anyway*, or install with the PowerShell script, pipx or npm |
| `scopic: command not found` after the script | The install folder is not on your `PATH`. The script prints which folder; add it (`~/.local/bin` on Linux and macOS), or open a new terminal on Windows |
| npm: *the platform package @scopic-cli/… is not installed* | npm skipped optional dependencies. Reinstall without `--omit=optional` / `--no-optional`, and check that `npm config get omit` does not list `optional` |
| npm: *no prebuilt scopic for …* | No binary for that OS and CPU. Install from source with cargo (see Install) |
| *no `.scopic/scop.toml` found here or in any parent directory* | Run the command inside the repository, or pass `--map <dir>` |
| `scopic serve`: the port is in use | `scopic serve --port 0` picks a free port, or choose one with `--port` |
| `scopic check` reports `SCOP-A504` for every anchor | `scop.lock` is missing or not committed. Run `scopic check --baseline` and commit `scop.lock` |

Still stuck? Open an issue at https://github.com/144saeed/scopic/issues with the
output of `scopic version` and the command you ran.
