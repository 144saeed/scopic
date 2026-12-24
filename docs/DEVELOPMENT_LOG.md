# Development log (before 0.1.0)

The milestone-by-milestone record of how ScOpic was built, M0 to M10, kept for
reference. Section numbers (§) refer to [the architecture specification](CORE_ARCHITECTURE.md).
User-facing changes per release are in [CHANGELOG.md](../CHANGELOG.md).


## Added

- **Milestone 0 (Walking Skeleton):**
  - Cargo workspace architecture and strict layer boundaries (`cargo xtask check-layers`).
  - Core IR types (`scopic-ir`) with automated TypeScript (`ts-rs`) and JSON Schema (`schemars`) generation.
  - Configuration and frontmatter parsing (`scopic-config`).
  - MyST subset parser supporting YAML frontmatter, headings, paragraphs, and `{portal}` / `{anchor}` directives (`scopic-myst`).
  - Tree-sitter symbol extraction for Rust and Python with comment/docstring-insensitive body hashing (`scopic-symbols`).
  - Pure compilation pipeline (`scopic-engine`), project scaffolding (`scopic-scaffold`), static & single-file HTML bundle emitter (`scopic-bundle`), local preview server (`scopic-server`), and CLI (`scopic-cli`).
  - Zero-framework TypeScript web shell with FLIP zoom transitions and hash routing (`web/`).

- **Pre-release review:**
  - `[build].output`, `[build].strict` and `[build].single_file_name` now take effect (they were parsed but ignored). The single file is still `index.html` by default; `single_file_name = "{map_slug}.scopic.html"` names it after the map.
  - The hidden `--root` option (an early spelling of `--map`) is removed.
  - Showcase: the call-flow diagram named a `py/driver.py` that does not exist; it is `py/run.py`.
  - Package metadata: author, keywords and issue links; one description everywhere.
  - Documentation: a User Guide (`docs/USER_GUIDE.md`), a new README with a live demo link, `SECURITY.md` and `CONTRIBUTING.md`; the showcase README uses the installed `scopic`.
  - Blueprint v2.2 and spec v1.14: editorial (neutral examples, owner), plus the `[build]` keys as built.

- **Milestone 10c (Publishing):**
  - `release.yml` publishes a tagged release to PyPI, npm and crates.io after a manual approval (GitHub Environment `release`), then publishes the GitHub Release and installs from every registry to check it.
  - Smoke test before any release: `scopic init`, a single-file build and one zoom in a browser, from the Linux, macOS and Windows archives.
  - `cargo xtask publish-crates` (dependency order, skips versions already published, `--dry-run`).
  - Fixed: single-file bundles built by the Windows binary showed a blank page (the shell's CSP hash did not match after line-ending conversion).
  - Install and update instructions in the README; a README and metadata for the `scopic-cli` crate.
  - Spec v1.12 (additive, §20.3).

- **Milestone 10b (PyPI and npm packaging):**
  - `packaging/pypi`: a maturin wheel that installs the `scopic` executable (`pipx install scopic`), plus `python -m scopic`; the release workflow builds wheels for Linux (manylinux and musllinux), macOS and Windows on x64 and arm64, and the sdist.
  - `packaging/npm`: the `scopic` launcher (`npx scopic`) and six platform packages filled from the release archives; no postinstall script.
  - `just ship` no longer merges when a CI check was cancelled.
  - Spec v1.11 (additive, §20.3).

- **Milestone 10a (Release workflow):**
  - `release.yml`: on a `v<version>` tag, builds archives for Linux (static musl), macOS and Windows on x64 and arm64, with `SHA256SUMS`, build provenance and a draft GitHub Release; pull requests that touch it run a dry run.
  - `install.sh` and `install.ps1` installers that verify checksums and need no admin rights.
  - Embedded JavaScript runtimes are compressed: the binary drops from 34.7 to under 30 MiB.
  - `scopic version` prints one line with the commit and all runtime versions.
  - `cargo xtask release-prep`, `check-versions` and `notices`; `THIRD_PARTY_NOTICES.md`.
  - Spec v1.9 (additive, §20.3).

- **Milestone 9b (E2E & accessibility gate):**
  - Playwright suite in `web/e2e/` and an `e2e` CI job: zoom timing and focus, Up vs Back, interrupt, reduced motion, keyboard-only, screen-reader text, embed isolation, axe-core on every Port, `file://` in Chromium, Firefox and WebKit, live update.
  - The shell records each transition as a `scopic:transition` performance measure.
  - Spec v1.8 (additive, §20.3), including npm platform package names.

- **Milestone 9a (Accessibility):**
  - `?` opens a keyboard-shortcut dialog (also a `?` button); `F` toggles full screen.
  - Motion setting (system / reduced / full), saved in the browser; CSS motion follows it.
  - "Content updated." is announced after live updates (at most every 5 s).
  - Print stylesheet: the current Port, full length, without chrome.
  - axe-core fixes: diagram roles and names, code line-number contrast, landmarks.
  - Spec v1.7 (additive, §20.3).

- **Milestone 8 (External Maps, Workflow D):**
  - `scopic init --external <MAP_DIR> --repo <REPO>` scaffolds a map outside the repository and records `[target]` path, remote and revision. The repository is only read.
  - Target identity from Git metadata (HEAD, refs, packed refs, worktrees, `origin`), without running `git`.
  - `SCOP-B606` when the target revision differs from the pin (`pin_policy` warn/error/ignore), `SCOP-B609` when the remote differs, `SCOP-B611` when the target is not in Git. `scopic check --repin` updates the pin.
  - Licence detection (`[target].license`, `Cargo.toml`, `package.json`, `pyproject.toml`, `LICENSE*` fingerprints) and the `SCOP-B605` notice on `build` of an external map.
  - Spec v1.6 (additive, §20.3).

- **Milestone 7 (Static Folder Bundle & Determinism):**
  - The static folder uses the content-addressed layout of §11.2: `index.html` plus `scop/` with `shell.<h>.js|css`, a JSONP manifest shard, JSONP Port shards named by `shard_hash`, assets and only the runtimes in use (KaTeX fonts by hash too). `scop/` is cleared on each build.
  - The shell loads the folder by `<script>` injection (`__scop.manifest/port/asset`), so it opens from `file://` with no server. Plot JSON, embed HTML and diagram SVG get JSONP twins. Folder CSP: `connect-src 'none'`.
  - `THIRD_PARTY_LICENSES.txt` is always written.
  - DT-8 determinism suite (`scopic-testkit/tests/determinism.rs`): every fixture and the showcase built twice (different temp dirs, shuffled map-file enumeration, 1 vs 8 rayon threads); both Bundles must match byte for byte.
  - Spec v1.5 (additive, §20.3).

## Fixed

- **Release builds (M10a):** macOS builds move to the Intel runner (`macos-15-intel`) because arm64 runners were not assigned; artifact actions updated to their Node 24 versions.
- **`serve --repo` (M8):** recompiles used `[target].path` instead of `--repo`.
- **Determinism (M7):** a duplicate Port id (`SCOP-I201`) kept whichever file was listed first, so the output depended on directory enumeration order; the engine now sorts the listing (DT-1).
- **CI & generated IR (M1 step 1):**
  - `ci.yml` was invalid YAML (whole body indented) and never ran; rewritten with `lint`, `test` (Linux/macOS/Windows), `gen-sync` (IR-1) and `web` (typecheck, vitest, `dist/` sync) jobs. Toolchain is now read from `rust-toolchain.toml`.
  - `ts-rs` bindings were exported to `crates/web/` instead of `web/src/ir/generated/` (path was relative to `TS_RS_EXPORT_DIR`, default `./bindings`). Export dir is now set in `.cargo/config.toml`; stray `crates/web/` removed; `web/` type-checks again.
  - `u64` IR fields mapped to `bigint` in TypeScript although JSON carries numbers; now `number` (§4.8). Reserved skip-if-none fields (`dev_rev`, `search`, `overlays`, `federation`) are optional (`?:`) in TS.
  - Committed shell `dist/` was stale relative to `web/src`; rebuilt.
  - Workspace now passes `cargo fmt --check` and `clippy -D warnings`; removed invalid `[workspace.lints.cargo]` key. Temporary `#[allow(clippy::too_many_lines)]` on functions scheduled for refactor (marked `TODO`).
  - Follow-up for Rust 1.100 clippy (`map_unwrap_or`); removed unused dependencies flagged by cargo 1.100 (`scopic-drift`→`scopic-plugin-api`, `scopic-plugin-api`→`scopic-source`, `scopic-scaffold`→`scopic-config`).
  - Web dev toolchain: `vitest` 3 → 5.1, `esbuild` 0.25 → 0.28 (§2.6 pins); clears `npm audit` advisories in `tinypool`/`@vitest/mocker` (dev-only, not shipped in Bundles).

## Security

- **`scopic serve` and DNS rebinding (pre-release review, §14.2):** the dev server now answers only requests addressed to `localhost`, `127.0.0.1` or `[::1]` (others get HTTP 421), and refuses `WebSocket` connections opened by pages of another origin. Before, a web page that rebound its own name to 127.0.0.1 could read the served map and use the live-update socket.

- **Link scheme allowlist (M1 step 2, §14.4 / S-3):** Markdown links are restricted to `http(s)://`, `mailto:` and `#` fragments. Anything else (`javascript:`, `data:`, relative file paths) compiles to `InlineIR::Unresolved` with a `SCOP-P107` warning; the shell re-checks the scheme before creating an `<a>` (defence in depth).

## Changed

- **Content-derived `BlockId` (M1 step 2, §5.4):** ids are now hashed from a span-free canonical form of the block (`Block::content_key`), so inserting lines elsewhere in a Port no longer changes untouched block ids (prerequisite for G-4 in-place updates). `make_block_id` moved to `scopic-plugin-api`; the fixed ids `b-teaser` / `b-admonition-body` are now content-derived.
- Dependencies: `scopic-testkit` deps are dev-only and the crate is `publish = false`; removed unused `scopic-engine`→`scopic-drift`, `scopic-drift`→`scopic-config`/`scopic-source` (re-added in M3). CI actions bumped to `checkout@v5` / `setup-node@v5` (Node 20 deprecation).

## Changed (M1 step 3)

- **D-02a: map directory is `.scopic/`** (supersedes D-02 `.scop/`). `PRODUCT_BLUEPRINT.md` → v2.0 per §0.3, `CORE_ARCHITECTURE.md` → v1.1. File names `scop.toml` / `scop.lock` are unchanged. The code already used `.scopic/`; removed the leftover `.scop/` entries from `.gitignore` and `bundles.json`.
- Removed the remaining unused dependencies flagged by cargo 1.100 (`scopic-cli`→`scopic-drift`; `scopic-drift`→`scopic-ir`, `thiserror`).

## Fixed (M1 step 4a — diagnostics, G-5 / AP-8)

- `InlineIR::Unresolved.diagnostic` always pointed at diagnostic #0; `RenderCtx::diag` now returns the real index. The shell shows that diagnostic's code, message and `file:line` on hover.
- A duplicate Port id no longer aborts the compile: `SCOP-I201` (first path wins, the other file is linked in `related`). Added `SCOP-I202` (invalid explicit id → implicit id), `SCOP-I203` (implicit id hint), `SCOP-I204` (alias collides with an id or an earlier alias; alias dropped). Removed `CompileError::DuplicatePortId`.
- `SCOP-R401`/`R410` (frontmatter `links:`) and `SCOP-R402` (`:implements:` unknown label) now carry source spans.
- Removed the unused `scopic-drift` workspace dependency (re-added in M3).

## Fixed (M1 step 4b — diagnostics catalogue)

- Renderer failures use their catalogue code instead of always `SCOP-P104`: an unknown portal target is `SCOP-R401`, and a disallowed or unreadable path is `SCOP-P107`, reported once (`{figure}` used to emit both P107 and P104).
- `SCOP-P103`: renderers declare `known_options()`; unknown directive options are reported with their line and never reach the renderer (§6.4).
- `SCOP-P105`: MyST directives outside the declared subset (`{include}`, `{literalinclude}`, `{code-cell}`, `{toctree}`, …) and unknown roles are warnings with a raw/code fallback (§6.3, blueprint §8.1). Unknown non-MyST directives remain `SCOP-P102` errors.
- `SCOP-P108` for unknown frontmatter keys (including the reserved `execution:`); `SCOP-C003` for unknown top-level `scop.toml` keys (`[bibliography]` and `[serve]` are spec-defined and accepted).
- `SCOP-T306` (portal to a non-child → teleport card) and `SCOP-T307` (child placed only via `parent:` → auto card) hints (§5.3).

## Fixed (M1 step 5a — KaTeX runtime, CI)

- KaTeX fonts were never bundled (`katex.min.css` pointed at a missing `fonts/` dir). The 20 `woff2` fonts of the vendored KaTeX 0.16.21 are now embedded in `scopic-shell`; the CSS is rewritten to `woff2` only — data URIs in the single-file Bundle, `rt/fonts/` in the static folder. Verified in headless Chrome over `file://`: all formulas render with KaTeX fonts and no console errors.
- KaTeX JS loads lazily on the first formula (§11.4): the Bundle ships it in an inert `<script type="text/plain" id="scopic-rt-katex">` (inline or `data-src`).
- `scopic serve` now serves KaTeX (`/rt/…`) and content-addressed assets (`/assets/<hash>.<ext>`); math and figures were broken in serve mode. The map title in the served page is now HTML-escaped.
- Pinned runtimes in `crates/scopic-shell/runtimes/runtimes.toml` (version, npm tarball SHA-256, per-file SHA-256); KaTeX licence shipped in `THIRD_PARTY_LICENSES.txt` (static folder) or an HTML comment (single file).
- All pages declare an empty favicon, so browsers no longer log a 404.
- CI: PRs test on Linux and Windows; macOS runs only after merge to `main`.

## Known gap

- The vendored KaTeX is 0.16.21; `CORE_ARCHITECTURE.md` §2.6 pins 0.19.1 (available on npm). Upgrading is a separate, deliberate step.

## M1 step 5b — footnotes & raw HTML

- Footnotes are numbered by first reference (§4.4); unreferenced definitions follow. `[^x]` refs resolve to the same number everywhere.
- HTML blocks are kept whole and sanitised as one fragment; inline HTML runs (`<abbr>…</abbr>`) are sanitised with their content instead of tag-by-tag.
- `SCOP-P106` is emitted only when sanitising actually removed an element or attribute (no more noise from re-serialisation).
- Removed the unused duplicate `scopic_render::sanitize_html_fragment`.

## M1 step 6 — topology (§5.3)

- Cycle cut (T-3) now picks the smallest id **on the cycle**, not on the path leading into it; `SCOP-T303` shows the cycle path.
- Auto cards and `children` are ordered by `(group, order, title, id)`; auto cards carry the child's `group` (orphans: `Unplaced`).
- `TeleportCard` cross-links are emitted after portal grids are merged, so their `block` always exists in the shard.
- `resolve_topology` split into step functions (no more `too_many_lines` allow).

## M1 step 7a — shell core (§12.3, §12.4, §12.7)

- `web/src/core/`: `MapIndex` (Euler-tour `isAncestor`, `childOnPath`, aliases, labels), `classify`, the pure navigation reducer (Up reads the tree, Back/Forward read history; deep links seed ancestor entries; history bounded to 200) and §12.9 announcement texts.
- Deep-link routes per §12.7: `#/<id>[?trail=…&step=…][&focus=<kind>:<value>]`; the legacy `#/port/<id>/<block>` form and aliases are accepted and rewritten.

## M1 step 7b — shell layers & motion (§12.2, §12.6, §12.8, §12.9)

- Two-layer stage: each Port renders in its own scroll layer; at rest exactly one exists.
- Motion engine: WAAPI FLIP zoom-in **and zoom-out** with the §12.6.2 geometry and §12.6.4 timing, teleport slide, crossfade for reduced motion or layers over 4,000 elements; `settle()` makes every transition interruptible (MG-1); Up at the root bumps.
- Navigation runs through the reducer with real browser history (`pushState`): Back after a teleport returns to the origin, Up goes to the canonical parent; `Alt+←/→`, `Home`, `Backspace`/`U`, `Space` on cards.
- Cards, breadcrumb, `{port}`/`{eq}`/`{ref}` and Related chips are real `<a href="#/…">` links (middle-click works); breadcrumb has `aria-current="page"`; teleport cards are described as "Related, opens elsewhere in the map".
- Polite live-region announcements (§12.9); focus moves to the Port's `<h1>` or the focus target after each transition; unknown Port → root + "Port not found" toast.
- A leading Markdown H1 that repeats the Port title is no longer rendered twice.
- Removed `web/src/nav/` (superseded).

## M1 step 8 — CLI (§13)

- Exit codes per §13.3: `0` ok · `1` error diagnostics (or warnings with `--deny warnings`) · `2` usage/configuration (`SCOP-C*`, missing root `SCOP-T301`, existing map on `init`) · `3` internal (panics are caught, `SCOP-X900`).
- Global `--map <DIR>` (default: search upward for `.scopic/scop.toml`) and `--repo <DIR>`; the target root now honours `[target].path` (default `..`, `SCOP-C004` if missing). The old `--root` still works but is hidden.
- `build` no longer writes a bundle when there are errors; `--keep-going` writes it and exits 1, `--allow-errors` writes it and exits 0.
- `check --format human|json|github` (`file:line:col: severity[CODE]: message`, one JSON document, or workflow annotations) and `--deny warnings`.
- `serve` defaults to port 4747 (§13.1). New `scopic version` (scopic, IR and KaTeX versions).
- `init` never overwrites: `--force` is gone; it writes `.scopic/.gitignore` (`dist/`, `.cache/`) and `[target] path = ".."`, and escapes the project name for TOML and YAML.
- The repository's own map now checks clean: lateral parser ↔ symbols links are `{port}` cross-links (were ambiguous portals, `SCOP-T305`), and the symbols anchor points at an existing symbol (`SCOP-A501`).

## M1 step 9a — MyST conformance harness (§6.9)

- Vendored the MyST spec cases (`npm:myst-spec@0.0.7`, MIT, tarball SHA-256 pinned) as `crates/scopic-myst/tests/conformance/myst.tests.json` (742 cases).
- `cargo test -p scopic-myst --test conformance`: every case must parse without panicking; `PortAst` is projected to an mdast subset and compared with the spec. `subset.toml` lists the matching cases as a ratchet (a supported case that regresses fails); `SCOPIC_BLESS=1` regenerates it, `SCOPIC_CONFORMANCE_SHOW=<id>` prints one case.
- **Fixed:** text in *tight* list items was dropped (pulldown-cmark emits it without a paragraph) — every ordinary bullet list rendered empty. 555 / 742 spec cases now match (510 before the fix); MyST directive/reference cases compare against post-transform mdast and are tracked as unsupported for now.

## M1 step 9b — fixtures & golden IR snapshots (M1 exit)

- `fixtures/maps/{minimal,golden-path,pathological}` and `fixtures/repos/golden-path` (Rust + Python target). The golden-path map is hand-authored and exercises the whole M1 authoring core; the pathological one must still compile, reporting every problem as a diagnostic (AP-8).
- `cargo test -p scopic-testkit --test fixtures`: IR invariants, determinism (compile twice), and golden snapshots in `fixtures/golden/<map>/` (`manifest.json`, `ports/*.json`, `diagnostics.txt`). `just bless` (or `SCOPIC_BLESS=1`) regenerates snapshots and the conformance subset.
- `.gitattributes` pins fixtures and vendored spec data to LF so spans and hashes match on Windows.
- CI `lint` runs `scopic check --deny warnings` on the repository's own map; `just check-all` does too.
- **Fixed** (found by the fixtures): SVG assets lost `xmlns` and camelCase names (`viewBox`, `clipPath`, `linearGradient`) in sanitising, so figures did not render; figure, code and anchor captions are now parsed as MyST inline (math, roles, links) instead of shown raw; topology diagnostics for a Port without parsable frontmatter pointed at line 0.

## M1 follow-up 10a — KaTeX 0.19.1, undefined footnotes, `{ref}` text

- KaTeX upgraded 0.16.21 → **0.19.1** as pinned by §2.6 (resolves the known gap above). Same UMD global and font set; ScOpic does not target KaTeX-internal CSS classes (0.18.0 breaking change). Verified in Chrome: single-file over `file://` and the directory bundle over HTTP.
- An undefined footnote reference `[^x]` was silently shown as text; it is now `SCOP-R402` at its position, and it takes no number, so the visible footnote numbering has no gaps.
- `{ref}` without explicit text follows MyST/Sphinx: the heading text or the figure caption, else `Figure n` / `(n)`.

## M1 follow-up 10b — wheel/pinch zoom-out, smoothness budget (§12.6.6, MG-7)

- Pinch-in (trackpad `ctrlKey` wheel, positive `deltaY` > 40 within 250 ms) and wheel **overscroll** at the top of a Port (cumulative < −120 within 250 ms) go Up, with a 300 ms cool-down. Deliberate reading of §12.6.6: scrolling up inside a page never zooms out, momentum that reaches the top does not either (the layer must have been at rest at the top for 250 ms), and pinch-*out* (zoom in) is never Up. Inside the stage, Ctrl+wheel-down is Up rather than browser page zoom (Ctrl+− still zooms the page).
- MG-7: frame pacing is sampled during zooms; a zoom with more than 3 frames over 32 ms switches the session to crossfade (`console.info`). Devices with ≤ 2 cores and ≤ 2 GB memory start in crossfade.

## Showcase example

- `examples/showcase/`: a complete map explaining a 1-D heat-equation solver (Rust core, Python driver) — zoom and teleport, numbered equations with `{eq}`/`{ref}`, `:implements:` between equations and code, figure, admonitions, table, footnote, auto cards, Related panel, raw HTML, deep links. `just demo` builds it into one HTML file and opens it; `cargo test -p scopic-testkit --test fixtures` keeps it free of errors and warnings.

## M2 — Languages & Highlighting

## M2a — symbol matching (§7.3)

- One matcher for anchors and `{sym}` (`scopic_plugin_api::match_symbol`): exact or **unique** segment-suffix match (`Foo.bar` matches `ns.Foo.bar`, never `xFoo.bar`), definitions preferred over declarations, ASCII-case-insensitive for case-insensitive languages. Previously the first suffix match was taken silently.
- Several matches → `SCOP-A505` error listing `file:line qualified` (also as related spans); `path~N` picks the N-th match in source order with a `SCOP-A512` hint; `~N` out of range → `SCOP-A501`.
- Rust: a method of `impl Trait for Solver` that clashes with an inherent `Solver.step` is also reachable as `Solver.Trait.step` (the plain path is then ambiguous).
- Python: a decorated definition's range includes its decorators.

## M2b — C, C++, TypeScript/TSX, JavaScript, Fortran (§7.1, §7.3)

- New extractors with ScOpic-owned `symbols.scm` queries: **C** (`.c .h`), **C++** (`.cc .cpp .cxx .hpp .hh .hxx`), **TypeScript** (`.ts .mts .cts`), **TSX**, **JavaScript** (`.js .mjs .cjs .jsx`), **Fortran** (`.f .for .f77 .f90 .f95 .f03 .f08`, also upper-case). `.h` defaults to C; `[sources.languages] h = "cpp"` (or `cu = "cpp"`) switches it. The repository-scan heuristic for `.h` is not implemented yet.
- Qualification per §7.3: C++ namespaces/classes/structs and out-of-line `ns::Foo::bar` (the definition wins over the in-class declaration; destructors and operators included); C prototypes as declarations; TS/JS classes, namespaces, interfaces, and `const f = () => …`; Fortran modules/submodules/programs, case-insensitive matching with `%`, and type-bound procedures (`procedure :: Advance => impl` makes the implementation reachable as `State%Advance`).
- Generic extractor: `@declaration.*` captures (`is_definition: false`), per-language wrapper nodes included in the range (decorators, `template<…>`, `export`), generic arguments stripped from names, only type-like containers make methods (a Python function nested in a function is no longer a "method").
- Fixed: `signature_end_line` is the end of the token before the body (Python `def …:` no longer counts the first body line); nodes ending with their newline (`#define`, Fortran) no longer report one line too many; Python dunders count as public.
- Tests: ABI test (all 8 grammars load into tree-sitter 0.27), extractor goldens for every language (`crates/scopic-symbols/tests/golden/`, `SCOPIC_BLESS=1` to regenerate), qualification-rule checks, and an end-to-end C++/Fortran anchor test.

## M2c — highlighting, region/file anchors, display options (§4.4, §6.5.2, §7.8)

- **Syntax highlighting** with `tree-sitter-highlight` 0.27 and vendored `queries/<lang>/highlights.scm` for all 8 grammars (upstream MIT queries, concatenated in upstream order: C++ = C + C++, TS = JS + TS, TSX = JS + JSX + TS, JS = JS + JSX + params). Capture names map onto IR class table v1 by longest dotted prefix (`crates/scopic-symbols/src/highlight.rs`); unknown languages and highlighter errors fall back to class 0. The whole file is highlighted, so a slice inside a block comment or multi-line string keeps its class.
- Highlighting applies to symbol, region and file anchors, fenced code (```` ```rust ````) and `{code-block}` / `{code}` (language by name or extension: `rust`, `py`, `cpp`, …).
- **Region anchors** `path:L120-L158` / `path:L120` (the second `L` is optional) now resolve (they were always Broken). Default name `file-stem-L120`; `:context:` (0..=10) adds lines around the region; a range outside the file → `SCOP-A501`.
- **File anchors** are highlighted and carry `lang`. **`:lang:`** overrides the extractor for symbol, region and file anchors (e.g. a `.txt` file shown as Python).
- Shell: classes render as `sc-hl-<kw|fn|ty|str|…>` spans; `:collapse: signature` folds the body behind a "⋯ N more lines" toggle (`aria-expanded`); `:emphasize-lines:` stays slice-relative.
- API: `Extractor::highlight_text` (default: plain lines; `highlight(file, range)` now derives from it), `Registry::extractor_for_lang`, `RenderCtx::highlight_code`, and `AnchorOpts` passed to `RenderCtx::resolve_anchor`.
- Tests: highlight goldens per language (lossless, deterministic, line count = `str::lines`; `highlight.txt` next to `expected.txt`), CRLF handling, region/file/`:lang:`/`:context:` and code-block highlighting end to end, shell fold/highlight tests. Golden IR snapshot re-blessed (the anchor slice is now highlighted).

## M3a — `scop.lock` and baselines (§3.5, §7.4 comparison after S1, §7.5, §7.7)

- New `scopic-drift` crate: `scop.lock` model with a deterministic writer (header, entries sorted by key, fixed field order, LF, trailing newline, no timestamps; unknown keys ignored; unsupported `lock_version` / duplicate keys rejected), region normaliser (`region_hash`: CRLF→LF, trailing whitespace trimmed, blank-line runs collapsed, blake3-128) and the baseline comparison.
- Engine: `CompileInputs::lock`; every resolved anchor is compared with its entry. No entry → Fresh + `SCOP-A504` (severity per `[drift].unbaselined`: `warn` | `error` | `ignore`); same normalised hash → Fresh (`drift.baselined = true`; reformatting, comments and line shifts are invisible); different hash, kind or normaliser → **Changed** + `SCOP-A502` warning with the current code as related span. Symbol anchors compare `body_hash`, region and file anchors `region_hash`. `CompileOutput::observed` holds the current lock entry for every resolved anchor.
- CLI: `scop.lock` is read from the map directory (invalid → `SCOP-C001`, exit 2). `scopic check --baseline` adds entries for unbaselined anchors, `--ack <key|port-id>…` and `--ack-all` acknowledge changed code; the lock is written atomically (temp file + rename) and only when it changed. Plain `check` never writes.
- Normaliser v1: leaf text is hashed with CRLF→LF, so Windows `core.autocrlf` checkouts give the same `body_hash`. `.gitattributes` pins `scop.lock` to LF.
- Fixed: a region outside its file is `SCOP-A509` (was `A501`).
- Baselines committed for the dogfood map (`.scopic/scop.lock`), the showcase and the golden-path fixture. **Workflow note:** editing an anchored symbol (`parse_port`, `TreeSitterExtractor`, the showcase functions) now makes `check --deny warnings` fail until the change is acknowledged with `scopic check --ack <key>`; patches that touch them include the updated lock.
- Not yet: S2–S4 (Moved, relocation, body-hash index, sliding region window), `--fix-moved`/`--fix-ids`, `serve` auto-baseline (M4), drift badges polish (M3b–M3d).

## M3b — resolution chain S2–S4, body-hash index (§7.4, §7.6)

- Symbol anchors that miss at S1 continue down the chain: **S1b** the location recorded by the last `--ack` (`file` + `path` in `scop.lock`; same body → Fresh), **S2** a unique same-name definition in the same file, **S3** the baseline's `body_hash` among all definitions of the same language under `[sources]`, **S4** Broken. Same body as the baseline → **Moved** (`SCOP-A503` info, `relocated_to`); S2 with different code → Changed with `relocated_to`; several S3 hits → Broken + `candidates` + `SCOP-A508`. A missing target file no longer stops the chain (moved files are found by S3).
- S4 for symbol anchors: Broken, with the last-known lines shown as a **stale slice** (`stale: true`) when the file still has them.
- Region anchors: when the normalised hash differs, a window of the same height slides over the file looking for the baseline's code → Moved (nearest position), else Changed. Acknowledging a move records the new lines, which are then Fresh.
- Lazy body-hash index (§7.6): built per language on the first anchor that reaches S3, in parallel (`rayon`), memoised for the compile. Binary files, files over 2 MiB and unparsable files are skipped with `SCOP-A507`. `SourceProvider::list_files(&FileFilter)` lists `[sources]` files (`include`/`exclude` globs, `.gitignore` honoured via the `ignore` crate; hidden paths skipped).
- **Normaliser v1 change:** the definition's own name is not part of `body_hash`, so a renamed symbol is found by S3 (Moved) instead of being Broken. All committed `scop.lock` files were regenerated (v0.x preview; no released locks exist yet).
- A lock entry that records another target or kind (the `{anchor}` argument was edited) no longer applies: `SCOP-A504` naming the recorded target; `--baseline` replaces it.
- Tests: the drift scenario suite (§17.1) — unchanged, reformat + comment (Fresh), body edit (Changed), rename and move-file (S3 → Moved), move into module scope (S2 → Moved), delete (Broken + stale slice), duplicate body (A508 + candidates), region shift (Moved) — plus acked moves (S1b), retargeting, `list_files` on disk and in memory, and a CLI rename → `--ack` flow. Scripted git histories (`gix`) are left for later; the scenarios use in-memory sources.

## M3c — explicit Port-file edits and lock conflicts (§3.5, §5.2, §7.7, §13.1–§13.2)

- `scopic check --fix-moved`: for every **Moved** anchor, the old argument on its `{anchor}` line is replaced with the new location (`file#path` or `file:L<a>-L<b>`) and `scop.lock` records the new target, so the anchor resolves at S1 next time. Lines that no longer hold the old argument are left alone with a note. Changed anchors (different code) are never rewritten.
- `scopic check --fix-ids`: writes each Port's implicit id as the first frontmatter key (frontmatter is created if missing; CRLF files stay CRLF).
- `scop.lock` with Git conflict markers is refused (`SCOP-C001`, exit 2) by every command, with a pointer to `scopic check --baseline --resolve-lock-conflicts`, which keeps the entries both sides agree on, re-baselines the conflicted ones from current sources and lists them.
- `check --format json` includes the map-wide `drift` summary (`fresh`, `moved`, `changed`, `broken`).
- Engine: `CompileOutput::relocations` (Moved anchors with their Port file, directive line and suggested argument) and `CompileOutput::implicit_ids`. The `SCOP-A503` help now names `--fix-moved`.
- Port files are edited only by `--fix-moved` and `--fix-ids`, atomically (S-4).

## M3d — drift in the shell and in `check` output (§7.4, §12, §13.2) — M3 complete

- Shell drift badges: `fresh`, `moved` (blue), `changed` (amber), `broken` (red), and `unreviewed` for anchors without a baseline; each pill's tooltip says what to do (`--baseline`, `--fix-moved`, `--ack`).
- A drift note under the anchor header: where a Moved anchor went (`file#path (line N)` or `file:La-Lb`), the closest match of a relocated Changed anchor, the `SCOP-A508` candidates of a Broken anchor, and a warning on stale slices; stale slices are dimmed and hatched.
- `[drift].show_in_bundle = false` hides badges and notes in exported bundles; dev compiles (`serve`) always show them (`MapMetaIR.show_drift`).
- `scopic check` (human) prints a one-line drift summary (`Drift: N fresh, M moved, K changed, B broken`) when the map has anchors.
- M3 exit criterion met: the drift scenario suite (§17.1) passes.

## M4a — live dev server: watcher, scheduler, WebSocket, in-place updates (§4.7, §10.1–§10.7, §12.11)

- `scopic serve` is live: a watcher (`notify` 9 + `notify-debouncer-full` 0.8, 75 ms debounce) on the map directory and the target root drops `.git/`, `.cache/`, `dist/`, `target/`, `node_modules/` and `.gitignore`d target paths (root `.gitignore`); when the OS watch limit is reached it falls back to polling every second with `SCOP-S701`. `--no-watch` serves one compile.
- Scheduler (latest wins): one compile at a time on `spawn_blocking`, requests arriving meanwhile coalesce into one follow-up compile. Each compile re-reads `scop.toml` and `scop.lock`. The immutable snapshot is swapped atomically; `manifest.dev_rev` carries the revision.
- Robustness (§10.6): configuration errors broadcast `Fatal` (`SCOP-C001`) and panics are caught (`SCOP-X900`); the last good map stays served and the server keeps watching.
- Dev protocol (§4.7) in `scopic-ir::dev` (`ServerMsg`, `ClientMsg`, generated TS types) over `/__scop/ws`, guarded by a random per-run session token inlined in the page. `Hello` → current `MapUpdated`; `Subscribe` → `PortUpdated` for newly subscribed Ports; each compile → `Compiling`, `MapUpdated { changed, removed }` (by `shard_hash`), `PortUpdated` for `changed ∩ subscribed`. `/__scop/manifest` and `/__scop/port/<id>` serve the current snapshot (`no-store`).
- Shell: `DevChannel` (reconnect with backoff, re-subscribe on connect). The Port on screen is re-rendered **in place** — no navigation, no zoom reset, scroll position kept; chrome (title, breadcrumbs, diagnostics badge) refreshes from the new manifest; a removed Port sends the reader to the root with a toast; fatal errors show a dismissible banner; a dot pulses on the map title while compiling.
- Not yet (M4b–M4d): auto-baseline and "Mark reviewed" (`Ack` answers "not available"), open-in-editor, self-write suppression for lock writes, `CompileCache` / per-Port fingerprints (every change recompiles the map), scroll anchoring by block, NFR-2 latency gate.

## M4b — auto-baseline, "Mark reviewed", open-in-editor (§7.7, §10.2, §10.8, §14.3)

- `serve` baselines new anchors automatically: anchors that resolve at S1 without an applicable lock entry (`CompileOutput::unbaselined`) are written to `scop.lock` after a 1 s quiet period with no newer compile, then the map recompiles. `check` still never writes.
- "Mark reviewed": Changed and Moved anchors get a button in the dev shell; it sends `ClientMsg::Ack`, the server records the current code (as `--ack` does), answers `AckResult` (toast) and recompiles.
- Self-writes: the server remembers the text of its last lock write; the watcher ignores a `scop.lock` event with exactly that content, so a lock write causes one recompile, not a loop. External lock edits (e.g. `git pull`) still recompile. The watcher also ignores directory events (Windows reports the parent folder of a written file) and hidden files such as the `.tmpXXXX` file of an atomic write.
- Open in editor: in dev, an anchor's `file:lines` is a button that sends `OpenInEditor`; the server checks the path stays inside the target root (or map dir), splits `[serve].editor` (`{file}`, `{line}`) with `shell-words` and spawns it **without a shell**. Default: `$VISUAL`/`$EDITOR` when it is a known GUI editor (VS Code family, Sublime, Zed, JetBrains, gvim, Kate), else `code --goto {file}:{line}`; terminal editors are skipped (no terminal to attach to).
- `[serve]` section in `scop.toml`: `port` (used when `--port` is not given; default 4747) and `editor`. `host`/`open` from §3.3 are not implemented yet.
- Server API: a `DevHost` trait (compile, write lock, open editor) replaces the bare compile closure; the CLI implements it and re-reads `scop.lock` from disk before every write.

## M4c — incremental cache (§10.4, ADR-0002)

- `CompileCache` (`scopic-engine::cache`): memoisation keyed by content hash — Port ASTs (by file hash + path), `FileSymbols` (by file hash + extractor + `ignore_comments`, shared by anchors, `{sym}` and the S3 body-hash index) and whole-file highlighting (by file hash + extractor). A hit returns exactly what a cold compile computes; entries the latest compile did not use are dropped at its end, so the cache follows the working tree. Passed via `CompileInputs::cache`; `serve` keeps one for the session, one-shot commands pass `None`.
- The extractor/renderer registry is built once per process: compiling every language's tree-sitter queries took ≈ 300 ms per `serve` recompile. Warm rebuilds of the showcase went from ≈ 340 ms to 1–6 ms (release build); `serve` prints the time of each rebuild.
- Property test (§17.2): over an edit sequence — prose edit, code edit, rename found by S3, shifted region, removed Port, reverts — compiling with one shared cache is byte-identical to a cold compile (manifest, Ports, diagnostics, lock observations, relocations), and the cache ends holding only the last state's entries.
- Not yet: per-Port fingerprints that skip compiling unchanged Ports (the leaf caches already make a 7-Port rebuild take milliseconds; fingerprints will be added if larger maps need them), NFR-2 gate, scroll anchoring (M4d).

## M4d — in-place reconciliation, scroll anchoring, NFR-2 gate (§12.11, §17.5) — M4 complete

- Shell in-place update (§12.11): the Port on screen is reconciled **by block id** — a block whose IR, own diagnostics and drift-display setting are unchanged keeps its DOM node (hydrated plots and iframes are not re-created); changed, new and reordered blocks are inserted with minimal DOM moves (a node already in place is never moved, so it keeps focus). Title, footnotes and the Related panel are refreshed.
- Scroll anchoring: before the update the first block reaching below the viewport top and every block's offset are recorded; afterwards that block — or, if it disappeared, the nearest preceding survivor — is put back at its offset; otherwise `scrollTop` is kept (clamped).
- Focus: focus inside a surviving block stays; if the focused block was replaced, focus moves to the nearest surviving preceding heading, else the Port title. A removed current Port now goes to its nearest surviving ancestor (was: the root).
- NFR-2 gate (§17.5): `crates/scopic-engine/tests/nfr2.rs` — a 40-Port map with anchors, `{sym}` refs, math and code blocks over 80 Rust/Python files; a warm `serve` cache; p95 of 20 single-Port edits and 20 source edits must be < 200 ms. CI runs it with `--release` on Linux (measured here: ≈ 4 ms / 5 ms; debug ≈ 25 ms / 32 ms, checked against a loose 1 s bound). Uses a synthetic map rather than the golden-path fixture, which has fewer Ports than §17.5 assumes.
- M4 exit criteria met: incremental ≡ cold property test and NFR-2 gate green.

## Demo — live tour of the showcase

- New showcase Port **Inside the Time Loop** (`examples/showcase/.scopic/time-loop.md`): the outer time loop (`solve`, loop lines emphasised) and the inner stencil loop as a **region anchor** with `:context:` — the way to show a loop that is not a symbol of its own.
- `just demo-live` (`devutils/scripts/demo-tour.sh`): serves a scratch copy of the showcase and edits it step by step — prose edit (in-place update), stencil change (Changed), review (“Mark reviewed”, or `--ack-all` as fallback), rename (Moved via body hash; the caller turns Changed), lines inserted above (the region slides: Moved), then `scopic check`. The repository is never modified.
- Fixed: the `SCOP-A503` (Moved) help now names `scopic check --fix-moved`, as the M3c notes said.

## Fixes found with the live tour

- `scopic serve`: a rebuild that leaves the map unchanged (a log file or another
  unrelated file in the watched tree) is no longer broadcast, so the shell no longer
  redraws its breadcrumb and spinner on each one. `Compiling` is sent only for
  compiles over 150 ms, and is always followed by an update. The "rebuilt" line is
  printed only when the map changed, so a server log inside the tree can no longer
  feed an endless rebuild loop.
- `just demo-live` writes the server log outside the scratch copy.

- **Watcher ignored every target-root file** when the target was configured relative to the map (`[target] path = ".."`, as in the showcase and the dogfood map): the root became `…/.scopic/..`, which `std::path::absolute` keeps as is, so it looked like it lay inside the map dir (never watched) and no event path matched it. Watch roots are now normalised lexically (`.`/`..` resolved; not `canonicalize`, which adds `\\?\` on Windows). Regression test: a source edit under a `<map>/..` root triggers a compile (it failed before the fix).
- **Zoom jumped in `serve`**: subscribing to a Port after each navigation made the server answer with that Port's current shard, and the shell's `applyPort` cut the running zoom short (`settle()`) to redraw identical content. The shell now ignores a shard whose `content_hash` matches the one on screen, and a real update that arrives during a transition is applied when the transition has finished.

## M5a — `scopic init`: detection and scaffold generation (§5.8.1–§5.8.2)

- **Module roots** (`scopic-scaffold::detect`): Cargo `[workspace].members` (minus `exclude`), npm `workspaces`, Python top-level packages (`__init__.py` at the root or under `src/`, when `pyproject.toml`/`setup.cfg`/`setup.py` exists), CMake `add_subdirectory(...)`. Fallback when no manifest names any: top-level directories under `src/` (else the repository root) with at least one supported file, plus the base itself when it holds files directly. `tests`, `examples`, `benches`, `docs`, `vendor`, `third_party`, `external` are never fallback modules, and files inside them are not part of a module's surface.
- **Ports:** one per module root (`<id>/index.md`, id from the directory name, unique, never `index`) with `summary: "TODO"`, the scaffold comment, up to 8 `{anchor}` blocks for top-level public definitions in source order (entry files first: `lib.rs`, `mod.rs`, `main.*`, `__init__.py`, `index.*`, headers), up to 24 further symbols as `{sym}` bullets, then a count. Names that occur twice in a file (overloads) are skipped, since their anchor would be ambiguous (`SCOP-A505`).
- **Root:** seeded from `README.md`. Its first H1 becomes the map and Root title; when more H1s follow, every heading moves down one level. Images (Markdown and `<img>`, badges included) are dropped: they point at repository paths or remote hosts, and a Bundle fetches neither (NFR-9). Relative links keep only their text, since the Port lives in `.scopic/`. External links are kept. A line starting with `%` is escaped, so it is not read as a MyST comment. Then one `{portal}` per module, and a "Paper" section listing `*.tex`/`*.bib` files.
- **Tracking:** `scop.lock` gets a `[[scaffold]]` entry (`port`, `file`, `generated_hash`) for every Port actually written. The CLI then baselines all anchors, so `scopic check --deny warnings` passes on a fresh map.
- **Budget (§5.8.3):** at most 2,000 files are parsed, entry files first and interleaved across modules, in parallel, stopping after 2.5 s. Files over 1 MiB are skipped. Skipped files are reported.
- **CLI:** prints *"Your map skeleton — now make it yours."*, one line per generated Port (module directory, origin, anchors, listed symbols), and `Next: scopic serve`.
- **Faster one-shot commands:** `check` and `build` now use a throwaway `CompileCache` too, so several anchors into one file share its parse and highlighting. Dogfood map of this repository (17 Ports, 112 anchors): `check` went from 2.66 s to 0.65 s, and `init` (including baselining) takes 1.0 s.
- **Recorded deviations:**
  - A module with no public top-level symbol (a binary crate) gets its top-level definitions instead of an empty Port.
  - `*.bib` files are listed in the Root's "Paper" section rather than added to `[bibliography].files`: `scop.toml` has no `[bibliography]` yet (BibTeX is post-v0.1, §18). `init_map` now takes the `Registry` (composition root).
- **Not yet (M5b):**
  - `--update` (new module roots only; user-owned files untouched by `generated_hash`).
  - `results/**/*.json` plot suggestions.
  - NFR-1 perf gate (`xtask gen-corpus`, < 3 s @ 50k LOC).

## M5b — `init --update`, NFR-1 gate (§5.8.3–§5.8.4, §17.5) — M5 complete

- **`scopic init --update`:** adds scaffold Ports only for module roots that have none yet. It never edits an existing file. New Ports declare `parent: <map root>`, so they show up as auto cards (`SCOP-T307`) without touching the Root. Their anchors are baselined, so `check` still passes. `--update` with no new roots prints "nothing changed". Without a map it exits 2.
- **Known roots:** `[[scaffold]]` entries now record `module` (the target-relative module dir; optional, absent for the Root). For maps from M5a, which have no `module`, a root counts as known when a Port on disk or a `[[scaffold]]` entry has the id `init` would give it. A scaffold Port the author deleted therefore stays deleted.
- **NFR-1 gate:**
  - `cargo xtask gen-corpus <dir> [--lines N]` writes a deterministic Rust/C++/Python/Fortran corpus (`xtask/src/corpus.rs`, std only).
  - `crates/scopic-cli/tests/nfr1.rs` includes the same file and times the real `scopic init` binary (registry, scan, parse, baseline) over 5 runs, then checks that the result passes `check --deny warnings`.
  - CI runs it with `--release` on ubuntu: gate 3 s p95 at 50k LOC. Debug builds use 5k LOC and a 10 s bound.
  - Measured in the sandbox (2 cores, release): **0.64 s** p95 for 51,206 lines, 850 files, 34 modules.
- **Spec:** `CORE_ARCHITECTURE.md` v1.3, additive, §20.3 amendment log:
  - `[[scaffold]].module` field.
  - The `--update` known-root rule.
  - `init` baselines its anchors.
  - The "Results" scaffold Port (suggested `{plot}` blocks from `results/**/*.json`) moves to M6. Before `{plot}` exists, those blocks would make a fresh scaffold fail `check` with `SCOP-P102`.

## M6a — `{diagram}` and the runtime pipeline (§6.5.5, §11.4–§11.6)

- **`{diagram}`:**
  - Takes a file (`.svg`/`.excalidraw.svg`, `.mmd`/`.mermaid`, `.dot`/`.gv`, `.d2`) or an inline body with `:lang:`.
  - Options: `:caption:` and `:name:`.
  - **svg** is sanitised (no scripts, no foreign objects, no external hrefs) and stored as a content-addressed asset.
  - **mermaid** stays source in the IR and pulls in the Mermaid runtime.
  - **dot/d2** run at compile time **only** when listed in the new `[build].diagram_tools` and found on `PATH`. Results are memoised per `(tool, tool version, source)`, and the output SVG is sanitised. Otherwise `SCOP-B604` (warning) and the source is shown as a code block.
- **Mermaid 13.0.0 vendored:**
  - Pinned in `runtimes.toml` with tarball and per-file SHA-256.
  - A new test checks **every** vendored file against its pin (DT-6), KaTeX included.
  - `.gitattributes` marks `crates/scopic-shell/runtimes/**` as binary: exact bytes, no EOL conversion, binary patches.
- **Runtime pipeline:**
  - `scopic_shell::JS_RUNTIMES` lists script-only runtimes; `RuntimeKindIR::as_str` gives the file name.
  - **Directory bundle:** `rt/<name>.js` plus an inert `data-src` holder.
  - **Single file:** the runtime is carried as **base64** `application/octet-stream` (§11.5). The shell decodes it into a `blob:` script. Escaping `</` in place would have broken Mermaid, which has a `/</gu` regex literal; this was found by loading the bundle in Chrome.
  - **Dev server:** serves `/rt/{name}.js` and always includes every holder, KaTeX's included, so an edit that adds the first diagram or formula renders without a reload.
  - Licences of every shipped runtime go to `THIRD_PARTY_LICENSES.txt` / the single-file comment.
- **Shell:**
  - `render/runtimes.ts`: generic `loadRuntime` that loads once and never rejects, and `whenNearViewport`, an IntersectionObserver with a one-viewport margin (§11.4).
  - `render/diagram.ts`:
    - SVG diagrams are `<img>` with the caption as alt text.
    - Mermaid shows its source until rendered. Renders run serially with `securityLevel: "strict"` and a theme from `prefers-color-scheme`. On a parse error the source stays, with the error below it.
- **Showcase:** *Inside the Time Loop* opens with a Mermaid flowchart of `solve`. Checked in Chrome in all three transports: single file, static folder over HTTP, and `scopic serve`.
- **Not yet:**
  - `{plot}` (M6b).
  - `{embed}`, CSP, and the "Results" scaffold (M6c).
  - Deferred hydration and size budgets (M6d).
  - Diagram Portals (M6.5).
  - The static folder still fetches JSON, so it needs HTTP rather than `file://` (JSONP is M7).

## M6b — `{plot}`: Plotly and Vega-Lite/Vega (§6.5.3, §11.6)

- **`{plot}`:**
  - The argument is a `.json` file. Options: `:kind:` (`auto`, `plotly`, `vega-lite`, `vega`), `:height:` (default `420px`), `:caption:`, `:name:`, `:validates:`.
  - `auto` treats an object with a `data` array as a Plotly figure, and a `$schema` naming `vega-lite`/`vega` as a Vega spec.
  - The file is stored unchanged as a content-addressed JSON asset.
  - Files over 5 MiB, invalid JSON, or an undetectable kind give `SCOP-B607` (error).
  - `:height:` must be a plain CSS length (`px`, `em`, `rem`, `vh`, `%`), so nothing can be injected into the style attribute.
  - `:validates: <port>` adds a `Validates` cross-link (origin `Validates`, §5.5).
- **Plotly bundle selection (`[build].plotly_bundle`, default `auto`):**
  - Each plot records the smallest bundle that covers its trace types: `basic` ⊂ `cartesian` ⊂ `full`; the default type is `scatter`, and an unknown type needs `full`. The trace tables are vendored with the pin.
  - The manifest and Port summaries list **one** Plotly bundle per map, the largest any plot needs, so a Bundle never ships two.
  - The shell picks the smallest shipped bundle that covers each plot. In dev every holder exists, so a larger bundle replaces a smaller one when first needed.
- **Vendored:**
  - Plotly.js 4.3.1 `basic` (1.19 MB), `cartesian` (1.39 MB) and `full` (4.82 MB); only the chosen one ships.
  - Vega 6.4.3 + Vega-Lite 6.5.0 + vega-interpreter 2.3.3 + vega-embed 8.0.0, as one `vega` runtime (1.25 MB).
  - vega-interpreter ships only as an ES module. Its IIFE is built with esbuild, taking its three `vega-util` imports from the `vega` global. The command and the shim (`vega-interpreter.build.js`) are recorded in `runtimes.toml`, and every file is SHA-256 pinned.
- **Shell (`render/plot.ts`):**
  - A plot is drawn when it comes within a viewport. Until then the host shows "Loading plot…"; if drawing fails, the error appears in its place.
  - Plotly:
    - `responsive`, with no logo, "edit in Chart Studio", "send to cloud" or `showLink` (NFR-9).
    - The figure's own `config` and `layout` are kept otherwise.
  - Vega:
    - Uses the expression **interpreter** (`ast: true`), never `new Function`, so it is ready for the CSP in M6c.
    - Uses an **offline loader** that refuses external data URLs, `actions: false`, and the dark theme under `prefers-color-scheme: dark`.
  - JSON assets inside a single file are decoded from their `data:` URL in place, with no `fetch` (CSP `connect-src 'none'`).
- **Showcase:**
  - *The Implementation* shows a Plotly log plot of max |u| per step for r = 0.45, 0.5 and 0.55, with `:validates: stability`.
  - *Why r ≤ 1/2?* shows a Vega-Lite chart of |g(kΔx)|.
  - `results/make_results.py` regenerates both files (standard library only).
  - Checked in Chrome as a single file and with `scopic serve`.

## M6c — `{embed}`, Bundle CSP, "Results" scaffold (§6.5.4, §11.9, §5.8.1)

- **`{embed}`:**
  - A self-contained `.html` shown in an `srcdoc` iframe with `sandbox="allow-scripts"`. `:allow:` may add only `popups` and `downloads`; `same-origin`, `top-navigation` and `forms` are a compile error.
  - Other options: `:height:` (CSS length, default `480px`) and `:caption:`.
  - A no-network CSP is prepended to the document.
  - The iframe is `referrerpolicy="no-referrer"`, loaded when near the viewport.
  - Resize protocol: `postMessage({scopic: "resize", height})` is accepted only from the frame's own window and clamped to 100–4000 px.
  - `SCOP-B608` for `http(s)://` or `//` resources (`src`, `href` except `<a>`, `url(…)`, `@import`, …). New `SCOP-B610` for inline `on…=` handlers.
  - Checked in Chrome: the embed's origin is `null`; `parent.document`, `localStorage` and `fetch` are all refused.
- **Bundle CSP (spec v1.4, measured in Chrome):**
  - An `srcdoc` iframe inherits the page's policy, so the v1.3 design would have blocked every embed script. Embeds are therefore stored with HTML newline normalisation, and the SHA-256 of each inline `<script>` goes into the Bundle's `script-src`.
  - **Single file:**
    - `script-src 'sha256-<shell>' blob: <embed hashes>` and `connect-src 'none'`.
    - The payload is now inert `<script type="application/json" id="scopic-bundle">`, so the shell is the only executable inline script.
    - KaTeX now ships as base64 like the other runtimes.
    - The shell escapes only `</script`.
  - **Static folder:** `script-src 'self' blob: <embed hashes>` and `connect-src 'self'`, because it still fetches JSON until M7.
  - **Dev server:** a CSP header with `'unsafe-inline'`, because live-edited embeds change hash on every save, and `connect-src 'self'` for the WebSocket.
  - KaTeX, Mermaid, Plotly, Vega-Lite and the embed all run with **zero CSP violations** in all three transports.
- **`scopic init` "Results" Port:**
  - Plotly figures (`data` + `layout`) and Vega/Vega-Lite specs under `results/**/*.json` (up to 12, at most 5 MiB each) become suggested `{plot}` blocks, with TODO captions.
  - The Root gets a "Results" portal.
- **Showcase:** *Why r ≤ 1/2?* embeds `demo/ftcs.html`, a live FTCS run with an r slider. Above 0.5 the grid-scale wiggle takes over.

## M6d — deferred hydration, size report and budgets (§12.6.8, §11.7) — M6 complete

- **MG-6:** while a transition runs, the shell holds hydration. Plots, Mermaid diagrams and embeds that come into view start only after the transition ends (`holdHydration`/`releaseHydration` around every animated `MotionEngine.run`; `settle()` releases too). Text is readable at the end of the zoom. Heavy blocks keep their sized placeholders: plot and embed heights come from the IR.
- **`[build.budget]`:** `single_file_warn` (default 8 MiB), `single_file_max` (32 MiB) and `shard_warn` (512 KiB). Values are written as `"8 MiB"`, `"512 KiB"`, `"900 B"` or a byte count; `"0"` disables a budget, and an invalid size is a config error.
- **Budgets in `scopic build`:**
  - `SCOP-B601` (warning) when the single file is over the warn budget.
  - `SCOP-B602` (error) when it is over the max. The size is checked **before** writing, so nothing is written unless `--keep-going`/`--allow-errors` is given.
  - `SCOP-B603` (warning) per Port shard over `shard_warn`.
- **Size report:**
  - After every build there is a §11.7 table: total (with budgets for a single file), shell, manifest, Port shards (the two largest named), assets, and the runtimes as shipped (base64 inside a single file).
  - `--report json` prints the same data plus budgets and budget codes on stdout, for CI; diagnostics stay on stderr.
  - Asset entries are named by short hash and extension: the IR does not keep source paths.
- **Showcase as a single file:** 6.83 MiB, under the 8 MiB warn budget. Runtimes are 6.69 MiB of it: Mermaid 3.38 MiB, Plotly basic 1.52 MiB, Vega 1.08 MiB, KaTeX 716 KiB.

## Chore — test dependency

- `jsdom` 26 → 31.3.0 (devDependency of `web/`, tests only): fixes `npm audit`'s two high-severity findings (`parse5` GHSA-wp8c-jm64-5g84, a denial of service in the HTML parser). Nothing shipped changes: the shell bundle is identical. jsdom 31 needs Node ^22.22.2 (CI uses 22).

## M6.5 — Diagram Portals (D-12, §6.5.5a, §12.6.2a)

- **`{diagram}` `:portals: node -> port, …`.** A diagram node now zooms into a Port (child) or teleports to one; the child Port can hold its own diagram, so diagrams nest.
  - **Topology:** each pair is a containment edge, like a `{portal}` card: canonical parent, ordering, T-rules. A child placed this way gets no auto card. A node pointing at another Port's child is a teleport.
  - **Checks:**

    | Code | Severity | When |
    | --- | --- | --- |
    | `SCOP-T309` | error | Node not in the diagram, or listed twice (the first wins) |
    | `SCOP-T310` | error | Unknown Port |
    | `SCOP-T311` | warning | Mermaid kind without bindable nodes (only flowchart, class and state diagrams have them) |
    | `SCOP-T312` | hint | Mermaid `click` lines are stripped; navigation belongs to `:portals:` |

  - **Where the node key is looked up:**
    - SVG: an element `id`. Graphviz: the node `<title>`.
    - Mermaid and d2: a whole-word match in the source.
  - **IR 1.1.0:** `Diagram.portals: Vec<DiagramPortalIR { node, card }>`, omitted when empty. The change is recorded in `docs/ir/IR_CHANGELOG.md`.
- **Shell:**
  - Portal nodes become links: `role="link"`, `tabindex=0`, the card title as name, and Enter or Space opens them.
  - They carry the same `data-nav` as portal cards, so the zoom starts from the node's box.
  - Mermaid 13 nodes are matched by `g.node[data-id]`, which was checked in Chrome for flowchart, class and state diagrams.
  - Under every diagram with portals there is a **link list** (↘ zoom, ↗ teleport) for keyboard, screen readers, print, and nodes that cannot be matched.
  - An SVG diagram with portals is inlined instead of shown as `<img>`. It was sanitised at compile time.
  - Child and teleport nodes have their own hover/focus styles.
- **Zoom out to the node (§12.6.2a):** a diagram seen once is cached as rendered SVG and re-inserted synchronously when its Port is shown again, so the zoom-out can measure the node at once. The fallback order is portal card, diagram node, then link-list entry.
- **Recorded deviations:**
  - The spec said to hydrate the parent diagram before measuring. The render cache gives the same result without an asynchronous Mermaid render inside the transition.
  - A `dot`/`d2` diagram that cannot be rendered (`SCOP-B604`) becomes a note with its source and its portal cards, so the children stay reachable.
- **Showcase:**
  - The Root opens with a three-box overview: Physics → Numerics → Implementation.
  - *The Implementation* has a call-flow diagram: `solve` zooms into *Inside the Time Loop*, and `stable_dt` teleports to *Why r ≤ 1/2?* (now `parent: numerics`).
  - E2E in Chrome: Root node → Implementation → `solve` (via Enter) → Time Loop, then Backspace twice returns to Root with its nodes bound. No console errors.
