# ScOpic — Core Architecture & Engineering Specification

| Field | Value |
| --- | --- |
| **Document** | `CORE_ARCHITECTURE.md` |
| **Status** | 🔒 **LOCKED** — v1.15 |
| **Version** | v1.25 (2026-12-25: `scopic init` output passes `check --deny warnings` on real repositories; `SCOP-A511` implemented; see §5.8, §20.3). v1.24 (2026-12-25: release day as built: 0.1.0 on PyPI only, 0.1.1 the first full release; see §16.7, §20.3). v1.23 (2026-12-24: npm platform packages in the `@scopic-cli` scope; see §16.4, §20.3). v1.22 (2026-12-24: npm without a token; registry setup as done; see §16.7, §20.3). v1.21 (2026-12-24: `check --baseline` drops lock entries of removed anchors; see §7.7, §20.3). v1.20 (2026-12-24: the top bar stays one line on phones; see §12.2, §20.3). v1.19 (2026-12-24: the live demo is ScOpic's map of itself, the showcase under `heat/`; one map title in the top bar; see §12.2, §16.5, §20.3). v1.18 (2026-12-24: MG-7 jank detection relative to the device frame rate, two janky zooms in a row; see §12.6.9, §20.3). v1.17 (2026-12-24: every transition ends; phone e2e on WebKit; see §12.6.6, §17.4, §20.3). v1.16 (2026-12-24: pull-request dry runs without the macOS jobs; see §16.2, §20.3). v1.15 (2026-12-24: crates.io deferred past v0.1; live demo on GitHub Pages; see §16.5, §18, §20.3). v1.14 (2026-12-24: editorial before the first public release, neutral examples; `[build]` keys as built; see §3.2, §11.1, §20.3). v1.13 (2026-12-24: dev-server Host and Origin checks as built; see §14.2, §20.3). v1.12 (2026-12-24: M10c publishing as built; smoke tests from the archives instead of staging indexes; see §16.5–16.7, §20.3). v1.11 (2026-12-23: PyPI and npm packaging as built; see §16.3, §16.4, §20.3). v1.10 (2026-12-22: macOS release builds on the Intel runner; see §16.2, §20.3). v1.9 (2026-12-22: M10a release workflow, installers, compressed runtimes, version tooling; see §16, §20.3). v1.8 (2026-12-22: M9b e2e suite as built; npm platform package names; registry names reserved; see §16.4, §17.4, §20.3). v1.7 (2026-12-22: M9a shell accessibility as built, axe findings; see §12.8, §20.3). v1.6 (2026-12-22: external maps as built, `SCOP-B611`; see §9.3, §20.3). v1.5 (2026-12-22: static folder on JSONP shards, folder `connect-src 'none'`; DT-8 as built; see §11.2, §11.8, §11.9, §20.3). v1.4 (2026-12-21: Bundle CSP lists embed script hashes; see §11.9, §20.3). v1.3 (2026-12-21: `[[scaffold]].module`, `init --update` rules, results scaffold moved to M6; additive, see §20.3). v1.2 (2026-12-21: Diagram Portals per blueprint D-12, additive; see §20.3). v1.1 (2026-12-14: map directory renamed to `.scopic/` per blueprint D-02a) |
| **Date** | 2026-12-13 |
| **Phase** | Phase 2 — Core System Architecture & Engineering |
| **Authority** | Subordinate to `PRODUCT_BLUEPRINT.md` v2.1 (LOCKED). Any conflict is resolved in favour of the blueprint, via its change-control process (§0.3 there). |
| **Owner** | Saeed Oveisi |
| **License** | MIT OR Apache-2.0 |
| **Dependency versions** | Verified against crates.io and npm on 2026-12-13 (§2.6, §12.7) |

---

## Table of Contents

0. [Reading Guide & Compliance Matrix](#0-reading-guide--compliance-matrix)
1. [Architectural Overview](#1-architectural-overview)
2. [Repository & Cargo Workspace Layout](#2-repository--cargo-workspace-layout)
3. [Configuration & File Schemas](#3-configuration--file-schemas)
4. [The Versioned JSON IR Contract (H-06)](#4-the-versioned-json-ir-contract-h-06)
5. [The Map Compiler: Identity, Topology & Resolution](#5-the-map-compiler-identity-topology--resolution)
6. [MyST Subset Parser & Directive Pipeline](#6-myst-subset-parser--directive-pipeline)
7. [Symbol Extraction, Drift Detection & Acknowledgement](#7-symbol-extraction-drift-detection--acknowledgement)
8. [Plugin Seams: Extractor & Renderer Registries](#8-plugin-seams-extractor--renderer-registries)
9. [Source Layer: Worktrees, Revisions & External Maps](#9-source-layer-worktrees-revisions--external-maps)
10. [Live Dev Server & Incremental Engine](#10-live-dev-server--incremental-engine)
11. [Static & Single-File Deterministic Bundler](#11-static--single-file-deterministic-bundler)
12. [Frontend Shell, Navigation State & Motion Engine](#12-frontend-shell-navigation-state--motion-engine)
13. [CLI Specification](#13-cli-specification)
14. [Security Model](#14-security-model)
15. [Diagnostics Catalogue](#15-diagnostics-catalogue)
16. [Cross-Ecosystem Distribution](#16-cross-ecosystem-distribution)
17. [Testing, CI & Quality Gates](#17-testing-ci--quality-gates)
18. [Implementation Plan: Milestone 0 → v0.1](#18-implementation-plan-milestone-0--v01)
19. [Answers to Blueprint §19 Handoff Questions](#19-answers-to-blueprint-19-handoff-questions)
20. [Architecture Decision Records (Index) & Deferred Items](#20-architecture-decision-records-index--deferred-items)

---

## 0. Reading Guide & Compliance Matrix

### 0.1 Conventions

- **MUST / SHOULD / MAY** carry the same meaning as in the blueprint (§0.2 there).
- Code blocks in this document are **specifications**: schemas, Rust trait/struct signatures, TypeScript interfaces and directory trees. They are not application source code.
- "Map dir" = the directory containing `scop.toml` (`.scopic/` for in-repo maps, `./my-map/` for external maps).
- "Target root" = the root of the target repository that anchors resolve against.
- Paths inside the IR, the lockfile and configs are **`/`-separated, UTF-8, relative** (`RelPath`). Absolute paths never appear in any output artifact.

### 0.2 Compliance Matrix — Locked Decisions

| ID | Satisfied by |
| --- | --- |
| D-01 Name & distribution | §2.2 (package `scopic-cli`, bin `scopic`), §16 |
| D-02a `.scopic/` + `scop.toml` (supersedes D-02) | §3.1, §3.2 |
| D-03 MyST-compatible dialect | §6 |
| D-04 In-repo + external maps | §9, §13 (`--map`, `--repo`) |
| D-05 Tree + typed cross-links + Trails | §5.3, §5.5, §12.3 |
| D-06 MIT OR Apache-2.0 | §2.1 (`LICENSE-MIT`, `LICENSE-APACHE`), §2.5 (`license` field), §16.6 |
| D-07 Authored over generated | §5.8 (scaffold is non-destructive, tracked in the lock) |
| D-08 No free-form canvas | §3.3 (hints only: `order`, `emphasis`, `group`), §12.5 (computed layout) |
| D-09 Local-first, zero-server | §11 (offline bundles), §14 (no telemetry, no network) |
| D-10 Drift detection is core | §7 |
| D-11 Rust core + TS shell | §1, §2, §12 |
| D-12 Diagram Portals | §4.4 (`DiagramPortalIR`), §5.3, §6.5.5, §12.6.2a, §14.4, §15, §18 (M6.5) |

### 0.3 Compliance Matrix — Topology Rules

| ID | Enforced in |
| --- | --- |
| T-1 Single root | §5.3 step 1; `SCOP-T301/T302` |
| T-2 Canonical parent | §5.3 steps 2–4 |
| T-3 Acyclic containment | §5.3 step 5; `SCOP-T303` |
| T-4 Reachability | §5.3 step 6; `SCOP-T304` |
| T-5 Free cross-links | §5.5 |
| T-6 Portal integrity | §5.3 step 7; `SCOP-T306`; `PortalKindIR::Teleport` |
| T-7 Trails are paths | §5.6 (Trails never touch topology) |

### 0.4 Compliance Matrix — Motion Guardrails

| ID | Enforced in |
| --- | --- |
| MG-1 ≤ 300 ms, interruptible | §12.6.4 (duration formula clamped to 300 ms), §12.6.6 (finish-then-proceed) |
| MG-2 Reduced motion | §12.6.7 |
| MG-3 Keyboard navigation | §12.8 |
| MG-4 Zoom = containment only | §12.4 `classify()` |
| MG-5 Teleport for cross-links | §12.4, §12.6.5 |
| MG-6 No reading delay | §12.6.8 (heavy content deferred, text visible at end of transition) |
| MG-7 Smoothness or degrade | §12.6.9 |
| MG-8 Screen-reader announcements | §12.9 |

### 0.5 Compliance Matrix — Non-Functional Requirements

| ID | Enforced in |
| --- | --- |
| NFR-1 `init` < 3 s @ 50k LOC | §5.8.3 budgets, §17.5 perf gate |
| NFR-2 < 200 ms edit-to-preview | §10.3, §10.4, §17.5 |
| NFR-3 Transitions ≤ 300 ms | §12.6.4 |
| NFR-4 Bundle size + report | §11.7 |
| NFR-5 Scale (hundreds of Ports, ≥ 1M LOC) | §7.6 (lazy symbol indexing), §11.4 (lazy shards), §12.10 |
| NFR-6 Offline | §11, §14.1 |
| NFR-7 Linux / macOS / Windows | §9.5 (path normalisation), §16.1 targets, §17.3 CI matrix |
| NFR-8 Determinism | §11.8 |
| NFR-9 No external URLs at runtime | §11.5, §11.6 |
| NFR-10 No telemetry | §14.1 |
| NFR-11 Sandboxed embeds | §11.9, §14.4 |
| NFR-12 Accessibility | §12.8, §12.9, §17.4 |
| NFR-13 `format_version` + migrations | §3.2, §4.9, §20 |
| NFR-14 Robustness | §10.6 (panic isolation), §5.9 (degrade-to-placeholder), §13.3 (exit codes) |

### 0.6 Compliance Matrix — Future Architectural Hooks

| ID | Satisfied by |
| --- | --- |
| H-01 Pure function of inputs | §1.3 (`compile` signature), §9.2 (`SourceProvider` at revision), §10.4 (caches are memoisation only) |
| H-02 Stable / global Port IDs | §5.2, §3.3 (`id`, `aliases`), `[map].namespace` |
| H-03 Pluggable anchor resolver | §7.4 fallback chain, §8.2 `Extractor` |
| H-04 Renderer registry | §8.3 |
| H-05 Extractor registry | §8.2 |
| H-06 Versioned IR | §4 |
| H-07 Overlay layer | §3.6 (reserved `overlays/`), §4.3 reserved fields |
| H-08 Lazy loading, CAS, budgets | §4.6, §11.3–§11.7 |
| H-09 Edge-typed transitions | §4.4 (`PortalKindIR`, `LinkTypeIR`), §12.4 |
| H-10 Three navigation states | §12.3 |
| H-11 Map/target decoupling | §9 |
| H-12 MyST conformance | §6.9 |
| H-13 `format_version` everywhere | §3.2, §3.5, §4.9 |
| H-14 Precomputed outputs | §4.4 `BlockKindIR::Code.outputs` |
| H-15 One binary, thin wrappers | §16 |
| H-16 Isolation of embedded content | §11.9, §14.4 |

### 0.7 Compliance Matrix — Golden Path & Storage Rules

| ID | Satisfied by |
| --- | --- |
| G-1 Offline | §14.1 |
| G-2 No account / config / LLM key | §5.8 (`init` writes config) |
| G-3 `init` < 3 s | §5.8.3 |
| G-4 Reload never resets zoom | §12.11 |
| G-5 Inline errors, server never crashes | §5.9, §10.6 |
| G-6 `init` idempotent | §5.8.4 |
| G-7 Single-file opens in 4 browsers | §11.5, §17.4 |
| R-M1…R-M3 | §9.1 |
| R-E1…R-E4 | §9.3, §9.4 |

---

## 1. Architectural Overview

### 1.1 Architectural Principles

| # | Principle | Consequence |
| --- | --- | --- |
| **AP-1** | **The Map is compiled, not interpreted.** | A sync, pure Rust compiler turns `(config, map files, lock, target source)` into IR. Everything downstream consumes IR. |
| **AP-2** | **The IR is the product's API (H-06).** | Server, bundler, the future IDE extension and the future diff view are all IR consumers. No consumer reads Markdown. |
| **AP-3** | **One shell, three transports.** | The same embedded TS shell runs in dev (WebSocket), as a static folder (JSONP shards) and as a single file (inline JSON shards). The IR is identical across all three. |
| **AP-4** | **Async is confined to the server edge.** | The engine is synchronous and `rayon`-parallel. Only `scopic-server` depends on `tokio`/`axum`. |
| **AP-5** | **Composition root owns the registry.** | Built-in Extractors and Renderers are registered in `scopic-cli`. The engine depends only on traits (`scopic-plugin-api`). |
| **AP-6** | **Read-only target.** | Writes happen only inside the map dir (and an explicit `--out`). No component holds a write handle to the target root (R-E1). |
| **AP-7** | **Determinism by construction.** | Ordered collections (`BTreeMap`/sorted `Vec`), no floats in the IR, no timestamps, content-addressed assets, `/` paths (NFR-8). |
| **AP-8** | **Degrade, don't die.** | Any per-block failure becomes a `DiagnosticIR` plus an `Error` placeholder block. Fatal errors are limited to unreadable configuration (G-5, NFR-14). |

### 1.2 System Data Flow

```text
                     ┌─────────────────────────── scopic (single binary) ───────────────────────────┐
                     │                                                                               │
 map dir (.scopic/)  │  scopic-config ──► MapConfig                                                  │
  scop.toml ─────────┼─►                                                                             │
  *.md (Ports) ──────┼─► scopic-myst ──► PortAst ─┐                                                  │
  trails/*.md ───────┼─►                          │                                                  │
  scop.lock ─────────┼─► scopic-drift ◄───────────┤                                                  │
                     │        ▲                   ▼                                                  │
 target root ────────┼─► scopic-source ──► scopic-symbols ──► scopic-engine ──► MapIR + PortIR[]     │
 (worktree | git rev)│   (SourceProvider)   (Extractors)      (Map Compiler)    + AssetTable         │
                     │                                          ▲      │        + Diagnostics        │
                     │                       scopic-render ─────┘      │                             │
                     │                       (Renderers)               ├──► scopic-bundle ──► dist/  │
                     │                                                 │     (static | single-file)  │
                     │  scopic-shell (embedded TS shell + runtimes) ───┤                             │
                     │                                                 └──► scopic-server ──► WS/HTTP│
                     └───────────────────────────────────────────────────────────────────────────────┘
```

### 1.3 The Pure Compile Function (H-01)

```rust
// crates/scopic-engine/src/lib.rs — specification
pub struct CompileInputs<'a> {
    pub config: &'a MapConfig,              // parsed scop.toml
    pub map_files: &'a dyn MapFileSystem,   // read-only view of the map dir
    pub source: &'a dyn SourceProvider,     // worktree or git revision (§9)
    pub lock: &'a LockFile,                 // acknowledged anchor baselines
    pub registry: &'a Registry,             // extractors + renderers (§8)
    pub mode: CompileMode,                  // Dev | Build | Check
}

pub struct CompileOutput {
    pub manifest: MapIR,
    pub ports: BTreeMap<PortId, PortIR>,
    pub assets: AssetTable,                 // content-addressed blobs (§11.3)
    pub diagnostics: Vec<Diagnostic>,       // also embedded per Port in the IR
    pub lock_proposals: Vec<LockProposal>,  // unbaselined / acked entries (§7.7)
}

pub fn compile(inputs: &CompileInputs, cache: &mut CompileCache) -> CompileOutput;
```

**Invariant:** for any two calls with equal inputs, `CompileOutput` is equal **regardless of cache state**. The cache only memoises (§10.4). This is tested by running cold-cache and warm-cache builds and comparing the bytes (§17.2).

---

## 2. Repository & Cargo Workspace Layout

### 2.1 Directory Tree

```text
scopic/
├── Cargo.toml                         # [workspace], shared deps, lints, profiles
├── Cargo.lock                         # committed (binary product)
├── rust-toolchain.toml                # pinned stable channel + components
├── deny.toml                          # cargo-deny: licences, advisories, bans, sources
├── .cargo/
│   └── config.toml                    # alias: xtask = "run -p xtask --"
├── LICENSE-MIT
├── LICENSE-APACHE
├── README.md
├── CONTRIBUTING.md                    # includes Blueprint §12 Anti-Goals verbatim (R-05)
├── CHANGELOG.md
├── THIRD_PARTY_NOTICES.md             # generated by `cargo xtask notices`
├── docs/
│   ├── PRODUCT_BLUEPRINT.md           # LOCKED v1.0
│   ├── CORE_ARCHITECTURE.md           # this document
│   ├── adr/                           # Architecture Decision Records (§20)
│   │   ├── 0001-ir-is-the-api.md
│   │   ├── 0002-hand-rolled-incremental-cache.md
│   │   └── …
│   ├── ir/
│   │   ├── ir-v1.schema.json          # generated (schemars) — committed, CI-checked
│   │   └── IR_CHANGELOG.md
│   ├── myst-subset.md                 # the declared MyST subset (H-12)
│   ├── directives.md                  # ScOpic directive/role reference
│   └── diagnostics.md                 # generated from the diagnostics catalogue
├── crates/
│   ├── scopic-cli/                    # package `scopic-cli`, [[bin]] name = "scopic"; composition root
│   ├── scopic-ir/                     # IR types (Rust source of truth) + TS/JSON-Schema generation
│   ├── scopic-config/                 # scop.toml, frontmatter, trail, lockfile schemas + validation
│   ├── scopic-source/                 # SourceProvider: worktree + git revision (gix); walking; licence sniffing
│   ├── scopic-myst/                   # MyST subset parser → PortAst
│   ├── scopic-plugin-api/             # Extractor / Renderer / RoleRenderer traits + Registry
│   ├── scopic-symbols/                # tree-sitter extractors, symbol queries, normaliser, highlighter
│   │   └── queries/
│   │       ├── rust/{symbols.scm,highlights.scm}
│   │       ├── c/… cpp/… python/… typescript/… tsx/… javascript/… fortran/…
│   ├── scopic-drift/                  # anchor resolution chain, drift states, lockfile ops
│   ├── scopic-render/                 # built-in Renderers: anchor, portal, plot, embed, diagram, math, figure, cite…
│   ├── scopic-engine/                 # Map Compiler: identity, topology, references, IR emission, AssetTable, cache
│   ├── scopic-scaffold/               # `scopic init` detection + scaffold generation
│   ├── scopic-bundle/                 # static + single-file writers, CSP, budgets, determinism
│   ├── scopic-shell/                  # embedded web shell + vendored runtimes
│   │   ├── build.rs                   # hashes + zstd-compresses dist/ and runtimes/ into OUT_DIR
│   │   ├── dist/                      # BUILT shell (committed; CI dist-sync check)
│   │   │   ├── shell.js  shell.css  BUILD_INFO.json
│   │   └── runtimes/
│   │       ├── runtimes.toml          # pinned name/version/sha256/licence per runtime file
│   │       ├── katex/  plotly/  vega/  mermaid/   # vendored minified files + LICENSE files
│   ├── scopic-server/                 # axum dev server, watcher, WebSocket protocol
│   └── scopic-testkit/                # fixtures, golden/snapshot helpers, conformance harness (publish = false)
├── web/                               # TypeScript shell SOURCE (zero framework)
│   ├── package.json                   # private; devDependencies only
│   ├── package-lock.json
│   ├── tsconfig.json
│   ├── biome.json
│   ├── build.mjs                      # esbuild → ../crates/scopic-shell/dist/
│   ├── src/
│   │   ├── main.ts
│   │   ├── ir/generated/              # ts-rs output — DO NOT EDIT (CI-checked)
│   │   ├── core/        store.ts  nav-reducer.ts  classify.ts  router.ts  events.ts
│   │   ├── loader/      loader.ts  static-jsonp.ts  single-file.ts  dev-ws.ts  prefetch.ts
│   │   ├── view/        render.ts  reconcile.ts  inline.ts  breadcrumb.ts  cards.ts  diagnostics.ts
│   │   │   └── blocks/  heading.ts paragraph.ts list.ts table.ts code.ts math.ts admonition.ts
│   │   │                figure.ts portal-grid.ts anchor.ts plot.ts embed.ts diagram.ts
│   │   │                bibliography.ts footnotes.ts error.ts custom.ts
│   │   ├── motion/      engine.ts  flip-zoom.ts  teleport.ts  crossfade.ts  budget.ts  timing.ts
│   │   ├── a11y/        announcer.ts  focus.ts  keys.ts
│   │   ├── trail/       trail.ts  presenter.ts
│   │   ├── runtimes/    lazy.ts  katex.ts  plotly.ts  vega.ts  mermaid.ts
│   │   └── styles/      shell.css  tokens.css  print.css
│   └── test/
│       ├── unit/                      # vitest: reducer, classify, FLIP math, reconcile
│       └── e2e/                       # Playwright: fixtures × chromium/firefox/webkit
├── packaging/
│   ├── pypi/
│   │   ├── pyproject.toml             # maturin, bindings = "bin"
│   │   └── python/scopic/{__init__.py,__main__.py}   # locate & exec binary only
│   └── npm/
│       ├── scopic/{package.json,bin/scopic.js}       # launcher only
│       └── platforms/<triple>/package.json           # one per target (§16.4)
├── fixtures/
│   ├── maps/                          # minimal, golden-path, external, pathological
│   └── repos/                         # tiny repos per language + drift scenarios (scripted git history)
├── xtask/                             # cargo xtask: gen-ir, web-build, vendor, notices, release-prep, dist-sync
└── .github/
    └── workflows/  ci.yml  release.yml  dist-sync.yml  perf.yml
```

### 2.2 Crate Responsibilities

| Crate | Responsibility | Key dependencies | Published |
| --- | --- | --- | --- |
| `scopic-cli` | CLI parsing, command dispatch, **composition root** (builds `Registry`), human/JSON/GitHub output | `clap`, `miette`, `anyhow`, all internal crates | ✅ (`cargo install scopic-cli`) |
| `scopic-ir` | IR structs, `IR_VERSION`, invariant validator, dev-protocol messages, TS + JSON Schema generation (features) | `serde`, `serde_json`; optional `ts-rs`, `schemars` | ✅ |
| `scopic-config` | `scop.toml`, Port frontmatter, Trail files, `scop.lock` schemas, migrations | `serde`, `toml`, `serde-saphyr` | ✅ |
| `scopic-source` | `SourceProvider` trait, `WorktreeSource`, `GitRevisionSource`, file walking, binary detection, licence sniffing, `RelPath` | `gix`, `ignore`, `globset`, `camino`, `blake3` | ✅ |
| `scopic-myst` | MyST subset parsing: colon-fence prepass, pulldown-cmark event layer, directives/roles/targets/labels → `PortAst` | `pulldown-cmark`, `scopic-config` | ✅ |
| `scopic-plugin-api` | `Extractor`, `Renderer`, `RoleRenderer` traits, `Registry`, `RenderCtx` interface | `scopic-ir`, `scopic-myst` (AST types), `scopic-source` (types) | ✅ |
| `scopic-symbols` | Generic `TreeSitterExtractor` + 7 language configs, symbol queries, token normaliser, highlighter | `tree-sitter`, `tree-sitter-highlight`, grammar crates, `scopic-plugin-api` | ✅ |
| `scopic-drift` | Anchor resolution chain S1–S4, drift states, lockfile read/write/ack | `scopic-plugin-api`, `scopic-config`, `scopic-source` | ✅ |
| `scopic-render` | Built-in Renderers (directives + roles), citation formatting, Plotly bundle selection | `scopic-plugin-api`, `hayagriva`, `biblatex`, `ammonia` | ✅ |
| `scopic-engine` | Map Compiler: discovery, identity, topology, references, numbering, IR emission, `AssetTable`, `CompileCache` | `rayon`, `blake3`, all L0–L3 crates | ✅ |
| `scopic-scaffold` | `init`: project detection, heuristics, scaffold Port generation, idempotency | `scopic-engine`, `scopic-symbols` | ✅ |
| `scopic-bundle` | Static + single-file writers, JSONP shards, CSP hashing, budgets, size report | `scopic-ir`, `scopic-shell`, `blake3`, `base64`, `sha2` | ✅ |
| `scopic-shell` | Embedded built shell + runtimes; `EmbeddedAsset` table | build: `blake3`, `zstd`; runtime: `ruzstd` | ✅ |
| `scopic-server` | Dev HTTP/WS server, watcher, compile scheduler, editor bridge | `tokio`, `axum`, `tower-http`, `notify`, `notify-debouncer-full` | ✅ |
| `scopic-testkit` | Fixture loader, golden IR snapshots, MyST conformance harness, drift scenario builder | `insta`, `similar-asserts`, `gix` | ❌ |
| `xtask` | Developer automation | `xshell`-style helpers | ❌ |

> Every internal crate is published under the `scopic-*` prefix so that `cargo install scopic-cli` works. All prefix names were free on crates.io on 2026-12-13. Internal crates are documented as **unstable APIs** (`0.x`, no semver promises outside `scopic-ir`).

### 2.3 Dependency Layers & Boundaries

```text
L0  scopic-ir
L1  scopic-config        scopic-source
L2  scopic-myst          scopic-plugin-api
L3  scopic-symbols       scopic-drift        scopic-render
L4  scopic-engine
L5  scopic-scaffold      scopic-bundle ── scopic-shell        scopic-server ── scopic-shell
L6  scopic-cli  (composition root)
```

**Boundary rules (enforced by `cargo xtask check-layers`, which parses `cargo metadata` in CI):**

| Rule | Statement |
| --- | --- |
| **B-1** | A crate may depend only on crates in **lower** layers. |
| **B-2** | `scopic-ir` depends on `serde`/`serde_json` only (plus optional `ts-rs`/`schemars` behind features `ts`/`schema`). |
| **B-3** | Only `scopic-server` may depend on `tokio`, `axum`, `tower-http`, `notify`. |
| **B-4** | Only `scopic-cli` may depend on `clap` and `miette`. Library crates return typed errors (`thiserror`). |
| **B-5** | `scopic-engine` **MUST NOT** depend on `scopic-symbols` or `scopic-render` (it sees only `scopic-plugin-api` traits; AP-5). |
| **B-6** | `scopic-shell` has no internal dependencies (pure asset crate). |
| **B-7** | No crate other than `scopic-source` touches the filesystem of the target root; `scopic-source` exposes **read-only** APIs only (AP-6). |
| **B-8** | Workspace lint `unsafe_code = "forbid"` in all ScOpic crates. |

### 2.4 How the TS Shell Is Built & Embedded

1. **Source** lives in `web/src/` (TypeScript, zero framework).
2. `cargo xtask web-build` runs `npm ci` and then `node web/build.mjs`, which:
   - type-checks (`tsc --noEmit`, TypeScript 7.x);
   - bundles with **esbuild** (`format: "iife"`, `target: es2022`, `minify: true`, `legalComments: "eof"`, `charset: "utf8"`, `sourcemap: false`, fixed `define` values);
   - writes `crates/scopic-shell/dist/shell.js` and `shell.css`, plus `BUILD_INFO.json` = `{ "source_tree_hash": "<blake3 of sorted web/src + lockfile>", "esbuild": "<version>" }`.
3. `dist/` is **committed**. CI job `dist-sync` rebuilds and runs `git diff --exit-code crates/scopic-shell/dist`. This guarantees that `cargo install scopic-cli` **never requires Node.js**.
4. `crates/scopic-shell/build.rs` reads `dist/*` and every file listed in `runtimes/runtimes.toml`, verifies each runtime's SHA-256 against the pin, computes `blake3`, compresses with zstd (level 19, single-threaded), and generates `OUT_DIR/embedded.rs`:

```rust
// crates/scopic-shell — generated table (specification)
pub struct EmbeddedAsset {
    pub name: &'static str,          // "shell.js", "katex/katex.min.js", "katex/fonts/KaTeX_Main-Regular.woff2"
    pub kind: EmbeddedKind,          // ShellJs | ShellCss | RuntimeJs | RuntimeCss | Font
    pub runtime: Option<RuntimeKind>,
    pub version: &'static str,       // e.g. "0.19.1"
    pub spdx: &'static str,          // "MIT", "BSD-3-Clause"
    pub hash: &'static str,          // blake3-128 hex of the DECOMPRESSED bytes
    pub raw_len: u64,
    pub zst: &'static [u8],          // include_bytes!(concat!(env!("OUT_DIR"), "/…zst"))
}
pub static ASSETS: &[EmbeddedAsset];
pub fn bytes(asset: &EmbeddedAsset) -> std::sync::Arc<[u8]>;  // ruzstd decode, memoised (OnceLock per asset)
```

1. Runtimes are vendored by `cargo xtask vendor` from pinned npm tarballs (§2.6). Only the minimal files are committed (e.g. `plotly-cartesian.min.js`, not the whole package).
2. Crate-size guard: CI asserts the packaged `.crate` for `scopic-shell` is **< 9 MiB** (crates.io limit is 10 MiB).

### 2.5 Workspace Manifest (normative fields)

```toml
# Cargo.toml (workspace root) — normative excerpt
[workspace]
resolver = "3"
members = ["crates/*", "xtask"]

[workspace.package]
version = "0.1.0"                       # SINGLE source of truth for all versions (§16.5)
edition = "2024"
license = "MIT OR Apache-2.0"
repository = "https://github.com/144saeed/scopic"
rust-version = "<pinned in rust-toolchain.toml policy: latest stable − 2>"

[workspace.lints.rust]
unsafe_code = "forbid"

[workspace.lints.clippy]
pedantic = { level = "warn", priority = -1 }
unwrap_used = "deny"                    # library crates; tests opt out
dbg_macro = "deny"

[profile.release]
lto = "thin"
codegen-units = 1
strip = "symbols"
panic = "unwind"                        # REQUIRED: server isolates panics via catch_unwind (§10.6)

[profile.dist]
inherits = "release"
lto = "fat"
```

### 2.6 Pinned Third-Party Choices (verified 2026-12-13)

| Purpose | Crate / package | Version at verification | Notes |
| --- | --- | --- | --- |
| CLI | `clap` | 4.6.x | derive API |
| Diagnostics rendering | `miette` | 7.6.x | CLI only |
| Errors | `thiserror` / `anyhow` | 2.0.x / 1.0.x | `anyhow` only in `scopic-cli`/`xtask` |
| Markdown | `pulldown-cmark` | 0.13.x | options: math, YAML metadata, tables, footnotes, strikethrough |
| YAML | `serde-saphyr` | 3.1.x | `serde_yaml` deprecated; `serde_yml` unmaintained — both **banned** in `deny.toml` |
| TOML | `toml` | 1.2.x | |
| Parsing (code) | `tree-sitter` | 0.27.x | + `tree-sitter-language` 0.1.x ABI shim |
| Highlighting | `tree-sitter-highlight` | 0.27.x | |
| Grammars | `tree-sitter-rust` 0.24, `-c` 0.24, `-cpp` 0.23, `-python` 0.25, `-typescript` 0.23 (TS+TSX), `-javascript` 0.25, `-fortran` 0.6 | | ABI compatibility test in CI (§17.1) |
| Git | `gix` | 0.91.x | `default-features = false`; minimal features |
| Walking | `ignore`, `globset` | 0.4.x | |
| Paths | `camino` | 1.2.x | UTF-8 paths |
| Hashing | `blake3` (content), `sha2` (CSP / SRI) | 1.8.x / — | |
| Compression | `zstd` (build-dep), `ruzstd` (runtime decode) | 0.14.x / 0.9.x | |
| Bibliography | `hayagriva` + `biblatex` | 0.10.x / 0.12.x | BibTeX in, CSL-capable formatting |
| HTML sanitising | `ammonia` | 4.2.x | |
| Parallelism | `rayon` | 1.12.x | |
| Server | `tokio` 1.54.x, `axum` 0.8.x, `tower-http` 0.7.x | | |
| Watching | `notify` 9.0.x, `notify-debouncer-full` 0.8.x | | |
| Type generation | `ts-rs` 12.x, `schemars` 1.2.x | | |
| Testing | `insta` 1.49.x, `similar-asserts` 2.0.x | | |
| Shell bundler | `esbuild` | 0.28.x | dev-only |
| Type-check | `typescript` | 7.0.x | dev-only |
| Lint/format | `@biomejs/biome` | 2.6.x | dev-only |
| Unit / E2E | `vitest` 5.1.x, `@playwright/test` 1.66.x | | dev-only |
| Math runtime | `katex` | 0.19.1 | MIT |
| Plot runtimes | `plotly.js-{basic,cartesian}-dist-min`, `plotly.js-dist-min` | 4.3.1 | MIT; partial bundle auto-selected (§11.6) |
| | `vega` / `vega-lite` / `vega-embed` | 6.4.2 / 6.5.0 / 7.5.0 | BSD-3-Clause; CSP-safe interpreter mode |
| Diagram runtime | `mermaid` | 12.4.1 | MIT; `securityLevel: "strict"` |

---

## 3. Configuration & File Schemas

### 3.1 Map Directory Layout (normative)

```text
<map dir>/                 # ".scopic/" (in-repo) or any dir (external)
├── scop.toml              # REQUIRED — project configuration
├── scop.lock              # GENERATED — anchor baselines + scaffold tracking (commit it)
├── .gitignore             # GENERATED by init: "dist/\n.cache/\n"
├── index.md               # Root Port (default root id "index")
├── **/*.md                # Ports (directory layout has NO semantic meaning — §5.3)
├── trails/*.md            # Trail files (kind: trail)
├── assets/**              # OPTIONAL map-local assets (images, svg, html)
├── overlays/              # RESERVED for v2 (H-07); ignored with a hint in v1
├── dist/                  # DEFAULT build output (gitignored)
└── .cache/                # RESERVED for future on-disk caches (gitignored)
```

**Discovery rule:** Port files = `**/*.md` under the map dir, **excluding** `trails/`, `overlays/`, `dist/`, `.cache/`, any path matched by `[map].exclude`, and hidden files and directories (starting with `.`).

### 3.2 `scop.toml` Schema

```toml
# ─────────────────────────── scop.toml (format_version 1) ───────────────────────────
format_version = 1                    # REQUIRED. Integer. Unknown/greater → SCOP-C002 (fatal)

[map]
title       = "Heat Solver"           # REQUIRED. Shown in shell header and <title>
root        = "index"                 # Port id of the Root Port. Default "index"
namespace   = "example-org/heat"      # OPTIONAL. ^[a-z0-9-]+/[a-z0-9-]+$ — global ids "ns:id" (H-02)
description = "Interactive map of a 1-D heat-equation solver."
exclude     = ["drafts/**"]           # OPTIONAL. Globs relative to map dir, excluded from Port discovery

[target]
path   = ".."                         # Target root RELATIVE TO MAP DIR. Default "..". Ignored if --repo given
# ── External-map fields (written by `scopic init --external` / `scopic check --repin`) ──
remote     = "https://github.com/example/solver.git"   # OPTIONAL identity (R-E2)
revision   = "3f9c2a7d0b1e…"          # OPTIONAL pinned commit (40 hex). Required for external maps
pin_policy = "warn"                   # "warn" | "error" | "ignore" — behaviour on mismatch (R-E3)
license    = "BSD-3-Clause"           # OPTIONAL SPDX override; else auto-detected (R-E4)

[sources]
include           = ["src/**", "python/**", "include/**"]   # Globs relative to target root. Default ["**"]
exclude           = ["**/tests/**", "third_party/**"]       # Default []
respect_gitignore = true              # Default true
max_file_size     = "2 MiB"           # Larger files skipped → SCOP-A507. Default "2 MiB"
[sources.languages]                   # Extension → language override
"f90" = "fortran"
"inc" = "fortran"
"cu"  = "cpp"

[bibliography]
files = ["paper/refs.bib"]            # Target-root-relative or "./"-map-relative (§3.7)
style = "author-year"                 # "author-year" | "numeric" | "csl:<path-to-.csl>"

[math]
macros = { "\\RR" = "\\mathbb{R}", "\\Re" = "\\mathrm{Re}" }   # KaTeX macros, map-wide
numbering = "map"                     # "map" (preorder, §5.7) | "port" (per-Port restart)

[drift]
ignore_comments = true                # Comment-only edits do not count as Changed. Default true
unbaselined     = "warn"              # "warn" | "error" | "ignore" — anchors missing from scop.lock
show_in_bundle  = true                # Show drift badges in exported bundles. Default true

[content]
allow_raw_html = false                # false → raw HTML sanitised with ammonia (SCOP-P106). Default false
external_links = "new-tab"            # "new-tab" | "same-tab"

[build]
output           = "dist"             # Relative to MAP DIR. Default "dist"
single_file_name = "{map_slug}.scopic.html"
plotly_bundle    = "auto"             # "auto" | "basic" | "cartesian" | "full"
diagram_tools    = []                 # Opt-in external renderers: ["dot", "d2"] (§6.6.5)
strict           = false              # true → warnings fail build

[build.budget]
single_file_warn = "8 MiB"            # SCOP-B601
single_file_max  = "32 MiB"           # SCOP-B602 (error). "0" disables
shard_warn       = "512 KiB"          # per-Port shard warning

[serve]
host   = "127.0.0.1"                  # Non-loopback requires --host flag explicitly (§14.2)
port   = 4747                         # 0 = auto
open   = true                         # open browser on start
editor = "code --goto {file}:{line}"  # Template; split with shell-words, NO shell (§14.3)
```

**Validation rules**

| Rule | Diagnostic |
| --- | --- |
| Unknown top-level key or table | `SCOP-C003` warning (forward-compatibility aid) |
| `format_version` missing or > supported | `SCOP-C002` fatal, with migration hint |
| `[target].path` does not exist (and no `--repo`) | `SCOP-C004` fatal |
| Size strings parse `^\d+(\.\d+)?\s*(B\|KiB\|MiB\|GiB)$` | `SCOP-C001` on failure |
| Any configured path escapes its base after normalisation | `SCOP-C005` fatal |

```rust
// crates/scopic-config — typed schema (specification)
#[derive(Deserialize)] #[serde(deny_unknown_fields = false)]
pub struct MapConfig {
    pub format_version: u32,
    pub map: MapSection,
    #[serde(default)] pub target: TargetSection,
    #[serde(default)] pub sources: SourcesSection,
    #[serde(default)] pub bibliography: BibliographySection,
    #[serde(default)] pub math: MathSection,
    #[serde(default)] pub drift: DriftSection,
    #[serde(default)] pub content: ContentSection,
    #[serde(default)] pub build: BuildSection,
    #[serde(default)] pub serve: ServeSection,
    #[serde(flatten)] pub unknown: BTreeMap<String, toml::Value>,   // → SCOP-C003
}
pub const SUPPORTED_FORMAT_VERSION: u32 = 1;
```

### 3.3 Port Frontmatter Schema (YAML)

```yaml
---
id: galerkin-assembly          # OPTIONAL but RECOMMENDED. ^[a-z0-9]+(-[a-z0-9]+)*$, length 1..=64
title: Galerkin Assembly       # OPTIONAL. Default: first H1 text; else id
summary: How the weak form becomes a banded matrix.   # OPTIONAL. Card text (plain inline MyST)
parent: solver                 # OPTIONAL. Explicit canonical parent (overrides portal inference, §5.3)
order: 20                      # OPTIONAL. i32. Sort key for AUTO-PLACED portal cards in the parent
emphasis: primary              # OPTIONAL. primary | normal (default) | minor  → card size class
group: Numerics                # OPTIONAL. Card group label within the parent's auto section
aliases: [assembly, galerkin]  # OPTIONAL. Former ids → permanent redirects (deep links survive renames)
links:                         # OPTIONAL. Typed cross-links (T-5)
  - { to: linear-solver, type: uses }
  - { to: les-calibration, type: validates, label: "Calibrated against LES" }
tags: [numerics, spectral]     # OPTIONAL. Search facets (v1.0)
---
```

```rust
// crates/scopic-config — Port frontmatter (specification)
#[derive(Deserialize, Default)]
pub struct PortFrontmatter {
    pub id: Option<String>,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub parent: Option<String>,           // PortId or GlobalPortId (global only in v2 federation)
    pub order: Option<i32>,
    pub emphasis: Option<Emphasis>,       // Primary | Normal | Minor
    pub group: Option<String>,
    #[serde(default)] pub aliases: Vec<String>,
    #[serde(default)] pub links: Vec<FrontmatterLink>,
    #[serde(default)] pub tags: Vec<String>,
    pub kind: Option<FileKind>,           // absent/"port" for Ports; "trail" only in trails/
    #[serde(flatten)] pub unknown: BTreeMap<String, serde_saphyr::Value>,  // → SCOP-P108
}
#[derive(Deserialize)]
pub struct FrontmatterLink { pub to: String, #[serde(rename = "type")] pub link_type: LinkType, pub label: Option<String> }
pub enum LinkType { SeeAlso, Implements, DerivesFrom, Uses, Validates }  // kebab-case in YAML
```

**Frontmatter rules**

| Rule | Statement | Diagnostic |
| --- | --- | --- |
| **F-1** | If `id` is absent, the **implicit id** is derived from the map-relative path: strip `.md`; `foo/index` → `foo`; root `index` → `index`; replace `/` with `-`; lowercase; replace invalid chars with `-`; collapse repeats. | `SCOP-I203` hint ("pin this id") |
| **F-2** | Ids are unique across the Map, **including aliases**. | `SCOP-I201` / `SCOP-I204` error |
| **F-3** | Invalid explicit id | `SCOP-I202` error; the Port falls back to its implicit id |
| **F-4** | `summary` falls back to the first paragraph's first sentence (≤ 160 chars) | — |
| **F-5** | Unknown keys | `SCOP-P108` warning |

### 3.4 Trail File Schema (`trails/<id>.md`)

~~~markdown
---
kind: trail                    # REQUIRED
id: group-meeting              # OPTIONAL; default = file stem (F-1 rules)
title: Group meeting — Dec 2026
steps:                         # REQUIRED, ≥ 1
  - port: index
  - port: theory
    focus: eq:eq-momentum      # OPTIONAL focus target (§12.7)
    note: Start from the continuous form.        # OPTIONAL inline MyST
  - port: galerkin-assembly
    focus: anchor:assemble_galerkin
  - port: validation
    focus: heading:spectral-convergence
---
Optional intro (MyST). Shown in presenter view (v1.x).
~~~

**Focus target grammar:** `eq:<label>` | `anchor:<anchor-name>` | `heading:<slug>` | `ref:<label>` | `block:<block-id>`.
Unresolvable step Port → `SCOP-R407` error; unresolvable focus → `SCOP-R408` warning (the step remains, without focus).

### 3.5 Lockfile Schema (`scop.lock`)

```toml
# GENERATED by scopic — commit this file. Edit only via `scopic check --ack/--baseline`.
lock_version = 1

[[anchor]]                                     # sorted by `key` (byte order) — merge-friendly
key           = "galerkin-assembly/assemble_galerkin"   # "<port-id>/<anchor-name>"
target        = "src/solver/assembly.rs#assemble_galerkin"
kind          = "symbol"                       # "symbol" | "region" | "file"
lang          = "rust"
file          = "src/solver/assembly.rs"       # last resolved file
path          = "assemble_galerkin"            # last resolved qualified symbol path (symbol only)
body_hash     = "9b1c…(32 hex)"                # normalised token hash (§7.5)
normalizer    = 1                              # normaliser algorithm version
lines         = [120, 158]                     # last resolved 1-based inclusive span (informational; S4 display)
region_hash   = "…"                            # region/file anchors: normalised line-hash of the span
acked_rev     = "3f9c2a7d…"                    # OPTIONAL: target HEAD at ack time (informational)

[[scaffold]]                                   # init-generated Ports (G-6, §5.8.4)
port           = "solver"
file           = "solver/index.md"
generated_hash = "…"                           # blake3 of file bytes as generated
module         = "src/solver"                  # OPTIONAL (v1.3): target-relative module dir; absent for the Root
```

**Lock rules**

- `lock_version` follows the same policy as `format_version` (H-13).
- **No timestamps** in the file (merge-friendliness, determinism).
- On a Git merge conflict inside `scop.lock`, `scopic check --baseline --resolve-lock-conflicts` rebuilds conflicted entries from current sources and lists them for review.

### 3.6 Reserved Paths & Fields

| Reserved | For | v1 behaviour |
| --- | --- | --- |
| `overlays/` | Review Overlays (H-07, v2) | Ignored with hint `SCOP-C006` if present |
| `.cache/` | On-disk compile cache | Unused in v0.x (in-memory only, ADR-0002) |
| Frontmatter `execution:` | Executable Ports (H-14, v2) | Rejected as unknown key (`SCOP-P108`) |
| `[federation]` table | Federated maps (v2) | `SCOP-C003` warning |

### 3.7 Path Resolution Rules (all directives, roles, config)

| Form | Resolves relative to | Example |
| --- | --- | --- |
| `./x`, `../x` | The **containing file** (Port, Trail or `scop.toml`) inside the map dir | `./assets/schematic.svg` |
| `x/y` (no leading `.`) | The **target root** (R-M2) | `src/solver/assembly.rs`, `results/profiles.json` |
| `/x`, `C:\x`, `~/x`, URLs | **Rejected** → `SCOP-P107` | — |

After normalisation (`.`/`..` folding), a path **MUST** remain inside its base (map dir or target root), otherwise `SCOP-P107`. Symlinks are resolved and re-checked against the base.

---

## 4. The Versioned JSON IR Contract (H-06)

### 4.1 Design Rules

| Rule | Statement |
| --- | --- |
| **IR-1** | Rust structs in `scopic-ir` are the **single source of truth**. TS interfaces (`ts-rs`) and JSON Schema (`schemars`) are generated and committed; CI fails on drift. |
| **IR-2** | The IR consists of **one manifest** (`MapIR`, small, always loaded) and **one shard per Port** (`PortIR`, lazily loaded). |
| **IR-3** | The IR is **transport-agnostic**: no URLs or file paths for shards. The shell's loader maps `(port id, shard hash)` to a location per mode (§11.4). |
| **IR-4** | **No floating-point numbers** anywhere in the IR. Sizes are integers or CSS-length strings. |
| **IR-5** | All collections are **deterministically ordered** (rules stated per field). Maps serialise as sorted arrays, never JSON objects with dynamic keys. |
| **IR-6** | Enums use `#[serde(tag = "type", rename_all = "snake_case")]` (internally tagged) or plain snake_case strings. |
| **IR-7** | Optional fields are **omitted** when `None` (`skip_serializing_if`). Empty vectors are serialised as `[]` (fixed shape). |
| **IR-8** | `content_hash` = blake3-128 of the canonical JSON serialisation of the object **with `content_hash` set to `""`**. |
| **IR-9** | Reserved future fields exist **now** as `Option`s that **MUST be `None` in IR 1.x** writers and **MUST be ignored** by 1.x readers if present. |

### 4.2 Primitive Types

```rust
// crates/scopic-ir/src/primitives.rs
pub const IR_VERSION: &str = "1.0.0";

pub type PortId = String;      // ^[a-z0-9]+(-[a-z0-9]+)*$, len 1..=64
pub type GlobalPortId = String;// "<namespace>:<port-id>"  (v2 federation; not emitted in 1.x)
pub type LabelId = String;     // ^[A-Za-z][A-Za-z0-9_:.\-]*$  (MyST label grammar)
pub type AnchorKey = String;   // "<port-id>/<anchor-name>"
pub type BlockId = String;     // "b-<8 hex>" or "b-<8 hex>~<n>" (§5.4)
pub type Hash128 = String;     // 32 lowercase hex chars (blake3, first 128 bits)
pub type RelPath = String;     // "/"-separated, relative, NFC, no "." or ".." segments
```

### 4.3 Manifest: `MapIR`

```rust
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct MapIR {
    pub ir_version: String,                    // IR_VERSION
    pub content_hash: Hash128,                 // IR-8
    pub generator: GeneratorIR,
    pub map: MapMetaIR,
    pub target: TargetIR,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dev_rev: Option<u64>,                  // Some(n) in serve only; None in bundles (NFR-8)
    pub ports: Vec<PortSummaryIR>,             // ORDER: containment preorder (§5.7)
    pub cross_links: Vec<CrossLinkIR>,         // ORDER: (from.preorder, to.preorder, link_type, origin)
    pub trails: Vec<TrailIR>,                  // ORDER: id
    pub labels: Vec<LabelIR>,                  // ORDER: label id
    pub aliases: Vec<AliasIR>,                 // ORDER: alias
    pub runtimes: Vec<RuntimeRefIR>,           // ORDER: RuntimeKind declaration order; only USED runtimes
    pub diagnostics: DiagnosticCountsIR,       // totals across the map
    pub map_diagnostics: Vec<DiagnosticIR>,    // not attributable to a Port (config, topology-wide)
    // ── reserved (IR-9) ──
    #[serde(skip_serializing_if = "Option::is_none")] pub search: Option<AssetRefIR>,          // v1.0 search index
    #[serde(skip_serializing_if = "Option::is_none")] pub overlays: Option<Vec<OverlayRefIR>>, // v2 (H-07)
    #[serde(skip_serializing_if = "Option::is_none")] pub federation: Option<Vec<FederatedMapRefIR>>, // ecosystem
}

pub struct GeneratorIR { pub name: String /* "scopic" */, pub version: String /* "0.1.0" */ }

pub struct MapMetaIR {
    pub title: String,
    pub description: Option<String>,
    pub namespace: Option<String>,
    pub root: PortId,
    pub format_version: u32,
    pub numbering: NumberingIR,                // Map | Port
    pub math_macros: Vec<(String, String)>,    // ORDER: macro name
    pub show_drift: bool,
}

pub struct TargetIR {
    pub mode: TargetModeIR,                    // InRepo | External
    pub remote: Option<String>,
    pub revision: Option<String>,              // resolved HEAD (40 hex) if a git repo
    pub pinned_revision: Option<String>,       // external maps (R-E2)
    pub dirty: bool,                           // worktree has uncommitted changes
    pub license: Option<String>,               // SPDX (R-E4)
}

pub struct PortSummaryIR {
    pub id: PortId,
    pub title: String,
    pub summary: Option<Vec<InlineIR>>,        // rendered card text
    pub parent: Option<PortId>,                // None only for root
    pub children: Vec<PortId>,                 // ORDER: as placed in parent (§5.3 step 8)
    pub depth: u32,                            // root = 0
    pub preorder: u32,                         // contiguous 0..n
    pub emphasis: EmphasisIR,
    pub group: Option<String>,
    pub tags: Vec<String>,
    pub shard_hash: Hash128,                   // = PortIR.content_hash (IR-3 lookup key)
    pub shard_bytes: u64,                      // for prefetch decisions & size report
    pub drift: DriftSummaryIR,
    pub diagnostics: DiagnosticCountsIR,
    pub runtimes: Vec<RuntimeKindIR>,          // runtimes this Port needs (prewarm on approach)
    pub source_path: RelPath,                  // map-relative .md path
}

pub struct CrossLinkIR {
    pub from: PortId,
    pub to: PortId,
    pub link_type: LinkTypeIR,
    pub label: Option<String>,
    pub origin: LinkOriginIR,
}
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LinkOriginIR {
    Frontmatter,                               // `links:` entry
    InlineRole { block: BlockId },             // {port} role
    Implements { anchor: AnchorKey, label: LabelId },   // {anchor} :implements:
    Validates { block: BlockId },              // {plot} :validates:
    TeleportCard { block: BlockId },           // T-6 portal to non-child
}

#[serde(rename_all = "kebab-case")]
pub enum LinkTypeIR { SeeAlso, Implements, DerivesFrom, Uses, Validates }

pub struct TrailIR {
    pub id: String,
    pub title: String,
    pub intro: Option<Vec<BlockIR>>,
    pub steps: Vec<TrailStepIR>,
}
pub struct TrailStepIR { pub port: PortId, pub focus: Option<FocusIR>, pub note: Option<Vec<InlineIR>> }

#[serde(tag = "type", rename_all = "snake_case")]
pub enum FocusIR {
    Equation { label: LabelId, block: BlockId },
    Anchor { key: AnchorKey, block: BlockId },
    Heading { slug: String, block: BlockId },
    Ref { label: LabelId, block: BlockId },
    Block { block: BlockId },
}

pub struct LabelIR {
    pub label: LabelId,
    pub kind: LabelKindIR,                     // Equation | Figure | Heading | Target
    pub port: PortId,
    pub block: BlockId,
    pub number: Option<String>,                // "12", "3.2", or ":tag:" override
}
pub struct AliasIR { pub alias: String, pub port: PortId }

pub struct RuntimeRefIR { pub kind: RuntimeKindIR, pub assets: Vec<AssetRefIR> }  // JS/CSS/font assets
#[serde(rename_all = "kebab-case")]
pub enum RuntimeKindIR { Katex, PlotlyBasic, PlotlyCartesian, PlotlyFull, Vega, Mermaid }

pub struct DriftSummaryIR { pub fresh: u32, pub moved: u32, pub changed: u32, pub broken: u32 }
pub struct DiagnosticCountsIR { pub error: u32, pub warning: u32, pub info: u32, pub hint: u32 }
```

### 4.4 Port Shard: `PortIR`, Blocks & Inlines

```rust
pub struct PortIR {
    pub ir_version: String,
    pub id: PortId,
    pub content_hash: Hash128,                 // IR-8
    pub title: Vec<InlineIR>,
    pub blocks: Vec<BlockIR>,                  // ORDER: document order
    pub bibliography: Vec<BibEntryIR>,         // entries cited in this Port; ORDER: style order
    pub footnotes: Vec<FootnoteIR>,
    pub diagnostics: Vec<DiagnosticIR>,        // ORDER: (severity desc, line, code)
    pub source_path: RelPath,
}

pub struct BlockIR {
    pub id: BlockId,
    #[serde(flatten)]
    pub kind: BlockKindIR,
}

#[serde(tag = "type", rename_all = "snake_case")]
pub enum BlockKindIR {
    Heading      { level: u8, slug: String, inlines: Vec<InlineIR>, label: Option<LabelId> },
    Paragraph    { inlines: Vec<InlineIR> },
    List         { ordered: bool, start: Option<u64>, items: Vec<Vec<BlockIR>> },
    Table        { align: Vec<AlignIR>, head: Vec<Vec<InlineIR>>, rows: Vec<Vec<Vec<InlineIR>>> },
    BlockQuote   { children: Vec<BlockIR> },
    ThematicBreak,
    Code {                                     // static fenced code (not an anchor)
        lang: Option<String>,
        lines: Vec<HlLineIR>,
        emphasize: Vec<u32>,                   // 1-based line numbers
        caption: Option<Vec<InlineIR>>,
        outputs: Vec<OutputIR>,                // H-14: precomputed outputs; [] in v0.x
    },
    Math {
        tex: String,
        label: Option<LabelId>,
        number: Option<String>,
        implemented_by: Vec<AnchorRefIR>,      // P3 bidirectional binding
        terms: Vec<TermLinkIR>,                // RESERVED v1.x term-level highlighting; [] in 1.0
    },
    Admonition   { kind: AdmonitionKindIR, title: Option<Vec<InlineIR>>, children: Vec<BlockIR> },
    Figure       { asset: AssetRefIR, alt: String, caption: Option<Vec<InlineIR>>,
                   label: Option<LabelId>, number: Option<String>, width: Option<String> },
    PortalGrid   { cards: Vec<PortalIR> },     // consecutive {portal} directives grouped (§12.5)
    Anchor       (AnchorIR),
    Plot         { asset: AssetRefIR, plot_kind: PlotKindIR, runtime: RuntimeKindIR,
                   height: String /* CSS length, e.g. "400px" */, caption: Option<Vec<InlineIR>>,
                   label: Option<LabelId> },
    Embed        { asset: AssetRefIR, height: String, caption: Option<Vec<InlineIR>>,
                   sandbox: Vec<SandboxTokenIR> },
    Diagram      { source: DiagramSourceIR, caption: Option<Vec<InlineIR>>, label: Option<LabelId>,
                   portals: Vec<DiagramPortalIR> },   // D-12 (IR 1.1); [] when none, omitted on the wire
    Html         { sanitized: String },        // only reachable when raw HTML is present (sanitised)
    Bibliography,                              // marker: render PortIR.bibliography here (auto-appended)
    Error        { diagnostic: u32 },          // index into PortIR.diagnostics (G-5 placeholder)
    Custom       { renderer: String, data: serde_json::Value },  // H-04 third-party seam; unused by built-ins
}

pub struct PortalIR {
    pub target: PortId,
    pub kind: PortalKindIR,
    pub title: Vec<InlineIR>,                  // override or target title
    pub summary: Option<Vec<InlineIR>>,        // override or target summary
    pub teaser: Option<Vec<BlockIR>>,          // directive body (optional)
    pub emphasis: EmphasisIR,
    pub group: Option<String>,
    pub auto: bool,                            // true = auto-appended (§5.3 step 8, SCOP-T307)
}
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PortalKindIR {
    Child,                                     // zoom (containment edge)
    Teleport { link_type: LinkTypeIR },        // T-6: target's canonical parent is elsewhere
}

pub struct AnchorIR {
    pub key: AnchorKey,
    pub name: String,
    pub target: AnchorTargetIR,
    pub caption: Option<Vec<InlineIR>>,
    pub implements: Vec<LabelRefIR>,
    pub collapse: CollapseIR,                  // Full | Signature
    pub slice: Option<CodeSliceIR>,            // None when Broken without last-known region
    pub drift: DriftIR,
}
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AnchorTargetIR {
    Symbol { file: RelPath, path: String },
    Region { file: RelPath, start: u32, end: u32 },
    File   { file: RelPath },
}
pub struct CodeSliceIR {
    pub file: RelPath,
    pub lang: Option<String>,
    pub start_line: u32,                       // 1-based, inclusive
    pub end_line: u32,
    pub symbol_kind: Option<SymbolKindIR>,
    pub qualified_path: Option<String>,
    pub signature_lines: Option<u32>,          // lines forming the signature (for collapse)
    pub lines: Vec<HlLineIR>,
    pub emphasize: Vec<u32>,                   // relative to start_line
    pub stale: bool,                           // true when showing last-known region (S4)
}

pub struct DriftIR {
    pub state: DriftStateIR,                   // Fresh | Moved | Changed | Broken
    pub baselined: bool,
    pub relocated_to: Option<SymbolLocIR>,     // Moved / Changed-relocated
    pub candidates: Vec<SymbolLocIR>,          // Broken with suggestions; ORDER: (file, path)
}
#[serde(rename_all = "snake_case")]
pub enum DriftStateIR { Fresh, Moved, Changed, Broken }
pub struct SymbolLocIR { pub file: RelPath, pub path: String, pub start_line: u32 }

/// Highlighted line: tuples of (class index, text). Class table fixed per IR major version.
pub struct HlLineIR(pub Vec<(u8, String)>);
// Class table v1 (index → CSS class): 0 plain, 1 keyword, 2 function, 3 type, 4 string,
// 5 number, 6 comment, 7 operator, 8 punctuation, 9 variable, 10 constant, 11 attribute,
// 12 module, 13 property, 14 macro, 15 label

pub struct AnchorRefIR { pub port: PortId, pub key: AnchorKey, pub block: BlockId }
pub struct LabelRefIR  { pub label: LabelId, pub port: PortId, pub block: BlockId, pub number: Option<String> }
pub struct AssetRefIR  { pub hash: Hash128, pub mime: String, pub bytes: u64, pub ext: String }

#[serde(tag = "type", rename_all = "snake_case")]
pub enum DiagramSourceIR { Svg { asset: AssetRefIR }, Mermaid { code: String } }

/// D-12: one diagram node that zooms (or teleports) into a Port. Order = order in `:portals:`.
pub struct DiagramPortalIR {
    pub node: String,                          // node key as written by the author (§6.5.5)
    pub card: PortalIR,                        // same semantics as a portal card: kind, title, summary
}

#[serde(rename_all = "kebab-case")]
pub enum SandboxTokenIR { AllowScripts, AllowPopups, AllowDownloads }  // NEVER allow-same-origin (§14.4)

pub enum PlotKindIR { Plotly, VegaLite, Vega }
pub enum EmphasisIR { Primary, Normal, Minor }
pub enum CollapseIR { Full, Signature }
pub enum AlignIR { None, Left, Center, Right }
pub enum AdmonitionKindIR { Note, Tip, Important, Warning, Caution, Danger, Attention, Hint, Error, Seealso, Generic }
pub enum SymbolKindIR { Function, Method, Struct, Class, Enum, Trait, Interface, Module, Macro, Constant, Type, Subroutine, Program }

#[serde(tag = "type", rename_all = "snake_case")]
pub enum OutputIR {                            // H-14 (reserved; [] in v0.x)
    Text { text: String },
    Image { asset: AssetRefIR },
    Html { sanitized: String },
}
pub struct TermLinkIR { pub tex_span: (u32, u32), pub anchor: AnchorKey, pub lines: (u32, u32) } // reserved

#[serde(tag = "type", rename_all = "snake_case")]
pub enum InlineIR {
    Text      { text: String },
    Emph      { children: Vec<InlineIR> },
    Strong    { children: Vec<InlineIR> },
    Strike    { children: Vec<InlineIR> },
    Sub       { children: Vec<InlineIR> },
    Sup       { children: Vec<InlineIR> },
    Code      { text: String },
    Math      { tex: String },
    Link      { href: String, title: Option<String>, children: Vec<InlineIR> },   // http(s)/mailto only
    PortRef   { target: PortId, link_type: LinkTypeIR, children: Vec<InlineIR> }, // teleport (MG-5)
    SymRef    { target: String, resolved: Option<SymbolLocIR>, anchor: Option<AnchorRefIR>,
                children: Vec<InlineIR> },
    EqRef     { label: LabelId, port: PortId, block: BlockId, number: Option<String> },
    Ref       { label: LabelId, port: PortId, block: BlockId, children: Vec<InlineIR> },
    Cite      { keys: Vec<String>, mode: CiteModeIR, rendered: String },
    Image     { asset: AssetRefIR, alt: String },
    FootnoteRef { n: u32 },
    SoftBreak,
    HardBreak,
    Html      { sanitized: String },
    Unresolved { text: String, diagnostic: u32 },   // broken reference placeholder (G-5)
}
pub enum CiteModeIR { Parenthetical, Narrative }

pub struct BibEntryIR { pub key: String, pub rendered: Vec<InlineIR>, pub doi: Option<String>, pub url: Option<String> }
pub struct FootnoteIR { pub n: u32, pub blocks: Vec<BlockIR> }

pub struct DiagnosticIR {
    pub code: String,                          // "SCOP-A502"
    pub severity: SeverityIR,                  // Error | Warning | Info | Hint
    pub message: String,
    pub port: Option<PortId>,
    pub block: Option<BlockId>,
    pub span: Option<SourceSpanIR>,
    pub help: Option<String>,
    pub related: Vec<SourceSpanIR>,
}
pub struct SourceSpanIR { pub file: RelPath, pub origin: SpanOriginIR /* Map | Target */,
                          pub line: u32, pub col: u32, pub end_line: u32, pub end_col: u32 }
```

### 4.5 Reserved Diff IR (H-01, v2 — specified now, not emitted in 1.x)

```rust
/// Produced by `scopic diff <base>..<head>` (v2) from TWO CompileOutputs of the same map.
pub struct MapDiffIR {
    pub ir_version: String,
    pub base: RevisionRefIR,                   // { revision, manifest_hash }
    pub head: RevisionRefIR,
    pub ports: Vec<PortDiffIR>,                // ORDER: head preorder, then removed by base preorder
}
pub struct PortDiffIR {
    pub id: PortId,
    pub status: DiffStatusIR,                  // Added | Removed | Modified | Unchanged
    pub anchors: Vec<AnchorDiffIR>,            // per anchor: base/head slices + drift transition
    pub content_changed: bool,                 // authored text changed (shard hash differs)
}
```

**Why this works without changing 1.x:** because `compile` is a pure function of `(config, map files, SourceProvider@rev, lock)` (H-01), a diff is just two compiles plus a structural comparison of IR keyed by stable `PortId` / `AnchorKey`. The shell renders a `MapDiffIR` as an Overlay on the head `MapIR`.

### 4.6 How One IR Serves Every Mode

| Mode | Manifest delivery | Shard delivery | Lazy loading (H-08) |
| --- | --- | --- | --- |
| **Dev (`serve`)** | WS `map_updated` message | WS `port_updated` (subscribed Ports) or `GET /__scop/port/<id>?h=<hash>` | Fetch on demand; prefetch children |
| **Static folder** | `scop/manifest.<hash>.js` (JSONP) | `scop/ports/<shard_hash>.js` (JSONP `__scop.port(...)`) | `<script>` injection on demand (works on `file://`) |
| **Single file** | `<script type="application/json" id="scop-manifest">` | `<script type="application/json" id="scop-p-<shard_hash>">` | `JSON.parse` on demand (text is inert until parsed) |
| **Diff (v2)** | Head manifest + `MapDiffIR` | Base + head shards | Same loader |

### 4.7 Dev Protocol (WebSocket) Messages

```rust
// crates/scopic-ir/src/dev.rs
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    Hello      { ir_version: String, server_version: String, session: String /* random per server run */ },
    MapUpdated { rev: u64, manifest: MapIR, changed: Vec<PortId>, removed: Vec<PortId> },
    PortUpdated{ rev: u64, port: PortIR },     // only for Ports the client subscribed to
    Compiling  { rev: u64 },                   // optional progress hint (spinner)
    Fatal      { rev: u64, diagnostic: DiagnosticIR },   // e.g. scop.toml unreadable — shell shows banner, keeps last good map
    ShellReload,                               // embedded shell changed (only during ScOpic development)
    AckResult  { keys: Vec<AnchorKey>, ok: bool, message: Option<String> },
}
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMsg {
    Hello     { shell_ir_version: String, have_manifest: Option<Hash128> },
    Subscribe { ports: Vec<PortId> },          // current + prefetched Ports
    Ack       { keys: Vec<AnchorKey> },        // "Mark reviewed" (§7.7)
    OpenInEditor { origin: SpanOriginIR, file: RelPath, line: u32 },
}
```

### 4.8 Matching TypeScript Interfaces (generated by `ts-rs`; normative excerpt)

```ts
// web/src/ir/generated/*.ts — GENERATED, DO NOT EDIT
export type PortId = string; export type LabelId = string; export type AnchorKey = string;
export type BlockId = string; export type Hash128 = string; export type RelPath = string;

export interface MapIR {
  ir_version: string; content_hash: Hash128; generator: GeneratorIR; map: MapMetaIR;
  target: TargetIR; dev_rev?: number; ports: PortSummaryIR[]; cross_links: CrossLinkIR[];
  trails: TrailIR[]; labels: LabelIR[]; aliases: AliasIR[]; runtimes: RuntimeRefIR[];
  diagnostics: DiagnosticCountsIR; map_diagnostics: DiagnosticIR[];
  search?: AssetRefIR; overlays?: OverlayRefIR[]; federation?: FederatedMapRefIR[];
}
export interface GeneratorIR { name: string; version: string }
export interface MapMetaIR {
  title: string; description: string | null; namespace: string | null; root: PortId;
  format_version: number; numbering: "map" | "port"; math_macros: [string, string][]; show_drift: boolean;
}
export interface TargetIR {
  mode: "in_repo" | "external"; remote: string | null; revision: string | null;
  pinned_revision: string | null; dirty: boolean; license: string | null;
}
export interface PortSummaryIR {
  id: PortId; title: string; summary: InlineIR[] | null; parent: PortId | null; children: PortId[];
  depth: number; preorder: number; emphasis: EmphasisIR; group: string | null; tags: string[];
  shard_hash: Hash128; shard_bytes: number; drift: DriftSummaryIR; diagnostics: DiagnosticCountsIR;
  runtimes: RuntimeKindIR[]; source_path: RelPath;
}
export type LinkTypeIR = "see-also" | "implements" | "derives-from" | "uses" | "validates";
export interface CrossLinkIR { from: PortId; to: PortId; link_type: LinkTypeIR; label: string | null; origin: LinkOriginIR }
export type LinkOriginIR =
  | { type: "frontmatter" } | { type: "inline_role"; block: BlockId }
  | { type: "implements"; anchor: AnchorKey; label: LabelId } | { type: "validates"; block: BlockId }
  | { type: "teleport_card"; block: BlockId };
export interface TrailIR { id: string; title: string; intro: BlockIR[] | null; steps: TrailStepIR[] }
export interface TrailStepIR { port: PortId; focus: FocusIR | null; note: InlineIR[] | null }
export type FocusIR =
  | { type: "equation"; label: LabelId; block: BlockId } | { type: "anchor"; key: AnchorKey; block: BlockId }
  | { type: "heading"; slug: string; block: BlockId } | { type: "ref"; label: LabelId; block: BlockId }
  | { type: "block"; block: BlockId };
export interface LabelIR { label: LabelId; kind: "equation" | "figure" | "heading" | "target"; port: PortId; block: BlockId; number: string | null }
export interface AliasIR { alias: string; port: PortId }
export type RuntimeKindIR = "katex" | "plotly-basic" | "plotly-cartesian" | "plotly-full" | "vega" | "mermaid";
export interface RuntimeRefIR { kind: RuntimeKindIR; assets: AssetRefIR[] }
export interface DriftSummaryIR { fresh: number; moved: number; changed: number; broken: number }
export interface DiagnosticCountsIR { error: number; warning: number; info: number; hint: number }

export interface PortIR {
  ir_version: string; id: PortId; content_hash: Hash128; title: InlineIR[]; blocks: BlockIR[];
  bibliography: BibEntryIR[]; footnotes: FootnoteIR[]; diagnostics: DiagnosticIR[]; source_path: RelPath;
}
export type BlockIR = { id: BlockId } & BlockKindIR;
export type BlockKindIR =
  | { type: "heading"; level: number; slug: string; inlines: InlineIR[]; label: LabelId | null }
  | { type: "paragraph"; inlines: InlineIR[] }
  | { type: "list"; ordered: boolean; start: number | null; items: BlockIR[][] }
  | { type: "table"; align: AlignIR[]; head: InlineIR[][]; rows: InlineIR[][][] }
  | { type: "block_quote"; children: BlockIR[] } | { type: "thematic_break" }
  | { type: "code"; lang: string | null; lines: HlLineIR[]; emphasize: number[]; caption: InlineIR[] | null; outputs: OutputIR[] }
  | { type: "math"; tex: string; label: LabelId | null; number: string | null; implemented_by: AnchorRefIR[]; terms: TermLinkIR[] }
  | { type: "admonition"; kind: AdmonitionKindIR; title: InlineIR[] | null; children: BlockIR[] }
  | { type: "figure"; asset: AssetRefIR; alt: string; caption: InlineIR[] | null; label: LabelId | null; number: string | null; width: string | null }
  | { type: "portal_grid"; cards: PortalIR[] }
  | ({ type: "anchor" } & AnchorIR)
  | { type: "plot"; asset: AssetRefIR; plot_kind: "plotly" | "vega_lite" | "vega"; runtime: RuntimeKindIR; height: string; caption: InlineIR[] | null; label: LabelId | null }
  | { type: "embed"; asset: AssetRefIR; height: string; caption: InlineIR[] | null; sandbox: SandboxTokenIR[] }
  | { type: "diagram"; source: DiagramSourceIR; caption: InlineIR[] | null; label: LabelId | null; portals?: DiagramPortalIR[] }
  | { type: "html"; sanitized: string } | { type: "bibliography" }
  | { type: "error"; diagnostic: number } | { type: "custom"; renderer: string; data: unknown };
export interface PortalIR {
  target: PortId; kind: { type: "child" } | { type: "teleport"; link_type: LinkTypeIR };
  title: InlineIR[]; summary: InlineIR[] | null; teaser: BlockIR[] | null;
  emphasis: EmphasisIR; group: string | null; auto: boolean;
}
export interface AnchorIR {
  key: AnchorKey; name: string; target: AnchorTargetIR; caption: InlineIR[] | null;
  implements: LabelRefIR[]; collapse: "full" | "signature"; slice: CodeSliceIR | null; drift: DriftIR;
}
export type AnchorTargetIR =
  | { type: "symbol"; file: RelPath; path: string }
  | { type: "region"; file: RelPath; start: number; end: number } | { type: "file"; file: RelPath };
export interface CodeSliceIR {
  file: RelPath; lang: string | null; start_line: number; end_line: number; symbol_kind: SymbolKindIR | null;
  qualified_path: string | null; signature_lines: number | null; lines: HlLineIR[]; emphasize: number[]; stale: boolean;
}
export type HlLineIR = [number, string][];
export interface DriftIR { state: "fresh" | "moved" | "changed" | "broken"; baselined: boolean; relocated_to: SymbolLocIR | null; candidates: SymbolLocIR[] }
export interface SymbolLocIR { file: RelPath; path: string; start_line: number }
export interface AnchorRefIR { port: PortId; key: AnchorKey; block: BlockId }
export interface LabelRefIR { label: LabelId; port: PortId; block: BlockId; number: string | null }
export interface AssetRefIR { hash: Hash128; mime: string; bytes: number; ext: string }
export type DiagramSourceIR = { type: "svg"; asset: AssetRefIR } | { type: "mermaid"; code: string };
export interface DiagramPortalIR { node: string; card: PortalIR }   // D-12, IR 1.1
export type SandboxTokenIR = "allow-scripts" | "allow-popups" | "allow-downloads";
export type EmphasisIR = "primary" | "normal" | "minor";
export type AlignIR = "none" | "left" | "center" | "right";
export type AdmonitionKindIR = "note" | "tip" | "important" | "warning" | "caution" | "danger" | "attention" | "hint" | "error" | "seealso" | "generic";
export type SymbolKindIR = "function" | "method" | "struct" | "class" | "enum" | "trait" | "interface" | "module" | "macro" | "constant" | "type" | "subroutine" | "program";
export type OutputIR = { type: "text"; text: string } | { type: "image"; asset: AssetRefIR } | { type: "html"; sanitized: string };
export interface TermLinkIR { tex_span: [number, number]; anchor: AnchorKey; lines: [number, number] }
export type InlineIR =
  | { type: "text"; text: string } | { type: "emph"; children: InlineIR[] } | { type: "strong"; children: InlineIR[] }
  | { type: "strike"; children: InlineIR[] } | { type: "sub"; children: InlineIR[] } | { type: "sup"; children: InlineIR[] }
  | { type: "code"; text: string } | { type: "math"; tex: string }
  | { type: "link"; href: string; title: string | null; children: InlineIR[] }
  | { type: "port_ref"; target: PortId; link_type: LinkTypeIR; children: InlineIR[] }
  | { type: "sym_ref"; target: string; resolved: SymbolLocIR | null; anchor: AnchorRefIR | null; children: InlineIR[] }
  | { type: "eq_ref"; label: LabelId; port: PortId; block: BlockId; number: string | null }
  | { type: "ref"; label: LabelId; port: PortId; block: BlockId; children: InlineIR[] }
  | { type: "cite"; keys: string[]; mode: "parenthetical" | "narrative"; rendered: string }
  | { type: "image"; asset: AssetRefIR; alt: string } | { type: "footnote_ref"; n: number }
  | { type: "soft_break" } | { type: "hard_break" } | { type: "html"; sanitized: string }
  | { type: "unresolved"; text: string; diagnostic: number };
export interface BibEntryIR { key: string; rendered: InlineIR[]; doi: string | null; url: string | null }
export interface FootnoteIR { n: number; blocks: BlockIR[] }
export interface DiagnosticIR {
  code: string; severity: "error" | "warning" | "info" | "hint"; message: string;
  port: PortId | null; block: BlockId | null; span: SourceSpanIR | null; help: string | null; related: SourceSpanIR[];
}
export interface SourceSpanIR { file: RelPath; origin: "map" | "target"; line: number; col: number; end_line: number; end_col: number }

export type ServerMsg =
  | { type: "hello"; ir_version: string; server_version: string; session: string }
  | { type: "map_updated"; rev: number; manifest: MapIR; changed: PortId[]; removed: PortId[] }
  | { type: "port_updated"; rev: number; port: PortIR } | { type: "compiling"; rev: number }
  | { type: "fatal"; rev: number; diagnostic: DiagnosticIR } | { type: "shell_reload" }
  | { type: "ack_result"; keys: AnchorKey[]; ok: boolean; message: string | null };
export type ClientMsg =
  | { type: "hello"; shell_ir_version: string; have_manifest: Hash128 | null }
  | { type: "subscribe"; ports: PortId[] } | { type: "ack"; keys: AnchorKey[] }
  | { type: "open_in_editor"; origin: "map" | "target"; file: RelPath; line: number };
```

### 4.9 IR Versioning Policy

| Change | Version bump | Reader behaviour |
| --- | --- | --- |
| New optional field, new enum variant in a **reserved** slot | **minor** (`1.0 → 1.1`) | 1.x readers ignore unknown fields; unknown block `type` renders as a neutral "unsupported block" placeholder |
| Field removal or meaning change, new required field | **major** (`1.x → 2.0`) | Shell refuses with a clear message |
| Highlight class table change | **major** | — |

- Bundles always embed the **matching shell**, so a Bundle stays readable forever (NFR-9). Version negotiation matters only for future federation and IDE consumers.
- `docs/ir/IR_CHANGELOG.md` records every IR change. CI fails if `scopic-ir` types change without a matching changelog entry (checked via the schema-hash diff).

### 4.10 IR Invariant Validator

`scopic_ir::validate(manifest, ports) -> Result<(), Vec<InvariantViolation>>` runs in **debug builds after every compile** and in **all tests**. Invariants:

1. Port ids unique; aliases are disjoint from ids.
2. Exactly one Port has `parent == None`, and it equals `map.root`.
3. `children` lists match the `parent` relations exactly (bijection).
4. `preorder` values are contiguous `0..n` and consistent with a DFS over `children`.
5. Every `PortId` / `BlockId` / `AnchorKey` / `LabelId` reference resolves.
6. Every `shard_hash` equals the referenced `PortIR.content_hash`.
7. All collections satisfy their declared order (IR-5).
8. No `dev_rev` in `Build` mode.

---

## 5. The Map Compiler: Identity, Topology & Resolution

### 5.1 Compile Phases

| # | Phase | Parallelism | Output |
| --- | --- | --- | --- |
| 1 | Load `scop.toml`, `scop.lock` | — | `MapConfig`, `LockFile` |
| 2 | Discover Port & Trail files (§3.1) | — | sorted `Vec<RelPath>` |
| 3 | Parse files → `PortAst` (§6) | `rayon` per file | ASTs + parse diagnostics |
| 4 | Identity: ids, aliases (§5.2) | — | `IdTable` |
| 5 | Collect: portals, links, labels, anchors, refs, citations | per Port | `Collected` |
| 6 | Topology resolution (§5.3) | — | `Tree` (parent, children, preorder) |
| 7 | Anchor resolution + drift (§7) | `rayon` per **source file** | `ResolvedAnchors` |
| 8 | Reference resolution & numbering (§5.6, §5.7) | — | label numbers, xref targets |
| 9 | Block compilation via the Renderer registry (§8.3) | `rayon` per Port | `PortIR` + asset requests |
| 10 | Asset collection (CAS), runtime selection | — | `AssetTable`, `runtimes` |
| 11 | Manifest assembly, hashing, validation | — | `MapIR` |

### 5.2 Port Identity (H-02) — answers Blueprint Q2

| Aspect | Rule |
| --- | --- |
| **Source of identity** | Frontmatter `id` (explicit, survives file moves) or the implicit path-derived id (F-1) |
| **Renaming a file** | With explicit `id`: no effect. With implicit id: the id changes; `check` reports any broken references with `SCOP-R401` plus a "did you mean" hint. |
| **Changing an id** | Author adds the old id to `aliases`. References via the alias resolve with an `SCOP-I205` hint; deep links (`#/old-id`) redirect via `AliasIR`. |
| **Pinning ids** | `scopic check --fix-ids` writes the implicit id into each Port's frontmatter (the only command that edits Port files, and only on request). |
| **Global ids** | `GlobalPortId = "<[map].namespace>:<id>"`. In 1.x they are accepted only as **output metadata**; cross-map references (`{port}` with `ns:`) produce `SCOP-R409` "federation not yet supported". |
| **Determinism** | Implicit ids depend only on the relative path, so they are identical across machines and OSes. |

### 5.3 Topology Resolution Algorithm — answers Blueprint Q3

Inputs: `IdTable`, `portals: Vec<(from_port, to_port, block, position)>`, `explicit_parent: Map<PortId, PortId>`, `config.map.root`.

> **v1.2 (D-12):** `portals` also contains every **diagram portal** (§6.5.5a), with `position = (block position, index in :portals:)`. All steps below treat it exactly like a `{portal}` card: it counts for inference (step 3) and ambiguity (T305), a diagram portal to a non-child becomes `PortalKindIR::Teleport` (step 7), and a child with a diagram portal in its parent gets **no** auto card (step 8).

1. **Root (T-1).** `root = config.map.root`. Missing → `SCOP-T301` fatal for build/check; in dev the shell shows a fatal banner. The root's `parent:`, if set, is ignored with `SCOP-T302` warning.
2. **Explicit parent wins.** For every non-root Port `p` with `parent: q`: `q` must exist (`SCOP-T308` error → treated as absent); set `parent(p) = q`.
3. **Portal inference.** For every non-root Port without an explicit parent:
   - exactly **one** Port has a `{portal}` to `p` → that Port is the parent;
   - **zero** portals → unresolved (step 6);
   - **two or more** portals → `SCOP-T305` error, "ambiguous canonical parent; add `parent:`". Deterministic fallback: the portal source with the **lowest preorder of a provisional tree** is chosen. In practice: the lexicographically smallest source `PortId`, so the map still renders.
4. **Directory layout has no semantic meaning.** It is not used anywhere in resolution. (The file tree is for the author; containment is authored.)
5. **Cycles (T-3).** Detect with an iterative DFS over parent pointers. For each cycle, cut the edge whose **child id** is lexicographically smallest and mark that Port unresolved. `SCOP-T303` error lists the cycle path.
6. **Orphans (T-4).** Unresolved Ports become **orphans**: `SCOP-T304` error. To keep them reachable in dev and in `--keep-going` builds, orphans are attached to the root as **auto cards** in an "Unplaced" group (`auto: true`, `group: "Unplaced"`). Strict builds fail.
7. **Portal integrity (T-6).** A `{portal}` in Port `a` targeting `p` where `parent(p) ≠ a` compiles to `PortalKindIR::Teleport { link_type: SeeAlso }` and emits a `CrossLinkIR` with origin `TeleportCard`. `SCOP-T306` hint.
8. **Child ordering.**
   - Children with a `{portal}` in the parent appear in the parent's **document order** (by portal position).
   - Children made children by explicit `parent:` but **without** a portal card in the parent get **auto cards** appended at the end of the parent in a single `PortalGrid`, ordered by `(group, order, title, id)`. `SCOP-T307` hint ("place a portal to control where this card appears").
   - `children` in `PortSummaryIR` = portal-ordered children followed by auto children.
9. **Preorder.** DFS from the root over `children` gives `preorder` and `depth`.

### 5.4 Block Identity (stable keys for reconciliation)

- `BlockId = "b-" + hex8(blake3(kind_tag ‖ normalized_source_text))`; a duplicate within the same Port gets `~2`, `~3`, … in document order.
- Consequence: editing one paragraph changes **only that block's id**, so the shell reconciler replaces exactly that DOM node (§12.11).
- Headings additionally carry a `slug` (GitHub-style; duplicates `-1`, `-2`), used for `heading:` focus targets and URL fragments.

### 5.5 Cross-Links (T-5)

| Source | Resulting `CrossLinkIR` |
| --- | --- |
| Frontmatter `links:` | `link_type` as declared, origin `Frontmatter` |
| Inline `` {port}`text <id>` `` | `SeeAlso`, origin `InlineRole` |
| `{anchor}` with `:implements: eq-x` | `Implements` from the anchor's Port to the equation's Port (if different), origin `Implements` |
| `{plot}` with `:validates: port-id` | `Validates`, origin `Validates` |
| Portal to a non-child (T-6) | `SeeAlso`, origin `TeleportCard` |

- Self-links (`from == to`) are dropped with `SCOP-R410` hint.
- Duplicate `(from, to, link_type)` from different origins are **all kept** (each origin renders in a different place). The "Related" footer de-duplicates by `(to, link_type)`.

### 5.6 Reference Resolution

| Reference | Resolution | Failure |
| --- | --- | --- |
| `{eq}` | Map-global `LabelId` of kind Equation | `SCOP-R402` → `InlineIR::Unresolved` |
| `{ref}` / `(label)=` targets | Map-global label of any kind | `SCOP-R402` |
| `{port}` | Port id or alias | `SCOP-R401` |
| `{sym}` | Same resolution chain as anchors (§7.4), without drift | `SCOP-R405` |
| `{cite}`, `[@key]`, bare `@key` | Keys in `[bibliography].files`; **bare `@key` is a citation only if the key exists** (avoids e-mail/handle false positives) | `SCOP-R404` (bracketed/role forms only) |
| Duplicate labels | First by Port preorder wins | `SCOP-R403` error on the others |

### 5.7 Numbering

- `numbering = "map"`: equations and figures are numbered **separately**, sequentially in **containment preorder, then document order**. Numbers are stable as long as structure is stable.
- `numbering = "port"`: numbering restarts per Port and is displayed as `<port-preorder>.<n>`.
- `{math}` with `:tag: 12` overrides the display number (to match a paper). Overridden labels do **not** consume a sequential number.

### 5.8 Scaffold Generation (`scopic init`) — D-07, G-2, G-3, G-6

#### 5.8.1 Detection

| Signal | Effect |
| --- | --- |
| Languages (by extension + `[sources.languages]`) | Selects extractors |
| Project manifests: `Cargo.toml` (workspace members), `pyproject.toml`/`setup.cfg` (packages), `package.json` (workspaces), `CMakeLists.txt`, `fpm.toml` | Module roots |
| Fallback | Top-level directories under `src/` (else repo root) containing ≥ 1 supported source file |
| `README.md` | Seeds the Root Port (copied text, with heading levels shifted so that the H1 becomes the title) |
| `*.bib` | Added to `[bibliography].files` |
| `*.tex` | Listed in a "Paper" section of the Root Port (links only in v0.x) |
| `results/**/*.json` with Plotly (`data` + `layout`) or Vega-Lite (`$schema` contains `vega-lite`) | Suggested `{plot}` blocks in a "Results" scaffold Port. **v1.3:** generated from M6 on, when `{plot}` exists (a scaffold must compile cleanly) |

#### 5.8.2 Output

- `scop.toml` (minimal: `format_version`, `[map]`, `[target]`, detected `[bibliography]`), `.gitignore`, `index.md` (Root), one Port per module root (`<module>/index.md`) with `id`, `title`, `summary: "TODO"`, and up to **8** `{anchor}` blocks for the module's top-level **public** symbols in source order (the rest listed as `{sym}` bullets). The Root contains one `{portal}` per module Port.
- Each generated Port starts with the MyST comment `% scaffold: edit freely — ScOpic will never overwrite this file once changed`.
- The terminal prints the *"Your map skeleton — now make it yours"* message and the next command (`scopic serve`).

#### 5.8.3 Performance Budget (NFR-1, G-3)

| Step | Budget @ 50k LOC |
| --- | --- |
| Walk (`ignore`, parallel) | ≤ 250 ms |
| Parse + symbol query on module-root files only (rayon) | ≤ 1.5 s |
| Write files | ≤ 50 ms |
| **Total** | **< 3 s** (CI perf gate §17.5) |

For very large repositories (NFR-5), `init` parses at most **2,000 files** and stops at **2.5 s**, prioritising entry files (`lib.rs`, `mod.rs`, `main.*`, `__init__.py`, public headers, Fortran `module` files). It reports what it skipped.

#### 5.8.4 Idempotency (G-6)

- If `scop.toml` exists, `scopic init` **refuses** with guidance. `scopic init --update` adds scaffold Ports **only for new module roots** and never modifies existing files.
- **v1.3 — which roots are new:** a module root is known when a `[[scaffold]]` entry records it in `module`, or (maps generated before `module` existed) when a Port on disk or a `[[scaffold]]` entry already has the id `init` would give it. A scaffold Port the author deleted therefore stays deleted. New Ports declare `parent: <map root>` (the Root file is not edited), so they appear as auto cards (`SCOP-T307`). `init` and `init --update` baseline the new anchors, so `scopic check` passes on the result.
- A scaffold file is considered **user-owned** as soon as its bytes differ from `[[scaffold]].generated_hash`. User-owned files are never touched, even by `--update`.

> **v1.25 (2026-12-25) — a fresh `init` passes `check`:**
>
> | Assumed | Observed | Rule now |
> |---|---|---|
> | v1.3: `init` baselines its anchors, so `scopic check` passes on the result | Released 0.1.1 on 15 public repositories (Python, Rust, TypeScript, JavaScript), `init` then `check --deny warnings`: 4 failed. ripgrep, ky: `SCOP-A505`: a picked name was also the last segment of a nested symbol (`escape` / `tests.escape`, `Captures` / `M.Captures`), since `init` counted only exact duplicates. serde: `SCOP-R405` for a listed `{sym}` (same cause). ruff: `SCOP-A504` that never cleared: `Args` from two files of one module gave two anchors the key `<port>/Args`, one lock entry; `SCOP-A511` (§7.1) was specified but not implemented. ripgrep: `SCOP-P107`: a relative README link whose text wraps onto the next line | `init` picks a name only if `match_symbol` (the resolver's own rule, with the language's case sensitivity) finds exactly that symbol, and at most once per module. README seeding also rewrites per paragraph (wrapped links) and reduces reference links (`[text][label]`, `[label][]`, `[label]`) whose definition is a repository path, dropping that definition. The engine reports a duplicate anchor name in a Port as `SCOP-A511` (error, help: `:name:`). All 15 repositories pass `check --deny warnings` and `build --single-file` after `init` |

### 5.9 Failure Semantics (G-5, NFR-14, AP-8)

| Failure | Behaviour |
| --- | --- |
| Unreadable or invalid `scop.toml` | Fatal (`SCOP-C0xx`); `serve` keeps the last good map and shows a banner |
| Unparseable frontmatter | Port compiled with defaults + `SCOP-P101` |
| Directive compile error | `BlockKindIR::Error` placeholder + diagnostic |
| Broken reference | `InlineIR::Unresolved` + diagnostic |
| Panic inside a Renderer or Extractor | Caught at the per-Port / per-file task boundary (`catch_unwind`) → `SCOP-X901` internal error diagnostic; other Ports compile normally |

---

## 6. MyST Subset Parser & Directive Pipeline

### 6.1 Strategy (D-03)

```text
raw bytes
  │ 1. decode UTF-8 (invalid → SCOP-P100 error, lossy decode), CRLF→LF
  ▼
  │ 2. COLON-FENCE PREPASS: rewrite `:::{name} args … :::` → backtick fences of
  │    sufficient length (fence-aware line scanner; never touches code fences).
  │    Source map kept: rewritten offset → original offset.
  ▼
  │ 3. pulldown-cmark 0.13 with Options:
  │    ENABLE_MATH | ENABLE_YAML_STYLE_METADATA_BLOCKS | ENABLE_TABLES |
  │    ENABLE_FOOTNOTES | ENABLE_STRIKETHROUGH   (into_offset_iter for spans)
  ▼
  │ 4. MyST EVENT LAYER (stateful fold over events):
  │    • YAML metadata block → PortFrontmatter (serde-saphyr)
  │    • Fenced code with info `{name} args` → DirectiveNode
  │    • Text ending in `{role}` immediately followed by Code → RoleNode
  │      (unless the source byte before `{` is `\` — escape check on raw source)
  │    • Paragraph == "(label)=" → TargetNode, attached to the next block
  │    • Paragraph consisting solely of DisplayMath [+ " (label)"] → MathBlock
  │    • Citations: `[@k1; @k2]` and bare `@key` → CiteNode (validated later)
  │    • Lines starting with `%` (MyST comments) → dropped
  ▼
  │ 5. DIRECTIVE BODY PARSING: options (`:key: value` lines, or a leading
  │    `---` YAML block), then body: re-parsed recursively as MyST for container
  │    directives, kept raw for literal directives.
  ▼
PortAst (mdast-like, spans in ORIGINAL coordinates)
```

**Why pulldown-cmark plus a layer, not a full MyST port:** it is CommonMark-compliant, fast, supports math and YAML metadata natively, and exposes offset iterators for exact spans. MyST's extensions are syntactically CommonMark-compatible (directives are fenced code; roles are text followed by a code span), so a thin semantic layer suffices.

### 6.2 `PortAst` (internal, not part of the IR)

```rust
// crates/scopic-myst — specification
pub struct PortAst {
    pub frontmatter: Option<(PortFrontmatter, Span)>,
    pub blocks: Vec<Node<Block>>,
    pub diagnostics: Vec<Diagnostic>,
    pub source_hash: Hash128,
}
pub struct Node<T> { pub value: T, pub span: Span /* original byte range + line/col */ }
pub enum Block {
    Heading { level: u8, inlines: Vec<Node<Inline>>, target: Option<String> },
    Paragraph(Vec<Node<Inline>>),
    List { ordered: bool, start: Option<u64>, items: Vec<Vec<Node<Block>>> },
    Table { align: Vec<Align>, head: Vec<Vec<Node<Inline>>>, rows: Vec<Vec<Vec<Node<Inline>>>> },
    BlockQuote(Vec<Node<Block>>),
    ThematicBreak,
    Code { lang: Option<String>, text: String },
    Math { tex: String, label: Option<String> },
    Directive(DirectiveNode),
    Html(String),
    FootnoteDef { label: String, blocks: Vec<Node<Block>> },
}
pub struct DirectiveNode {
    pub name: String,                     // "portal", "anchor", "note", "math", …
    pub argument: Option<String>,         // text after `{name}` on the fence line, trimmed
    pub options: Vec<(String, String, Span)>,  // ORDER: as written; duplicates → SCOP-P109
    pub body: DirectiveBody,              // Parsed(Vec<Node<Block>>) | Raw(String) | Empty
    pub target: Option<String>,           // from preceding "(label)="
}
pub enum Inline {
    Text(String), Emph(Vec<Node<Inline>>), Strong(Vec<Node<Inline>>), Strike(Vec<Node<Inline>>),
    Code(String), Math(String), Link { href: String, title: Option<String>, children: Vec<Node<Inline>> },
    Image { src: String, alt: String }, Role { name: String, content: String },
    Cite { keys: Vec<String>, bracketed: bool }, FootnoteRef(String), SoftBreak, HardBreak, Html(String),
}
```

### 6.3 Declared MyST Subset (v0.x) — published as `docs/myst-subset.md`

| Category | Supported | Not supported (→ `SCOP-P105` warning + raw fallback) |
| --- | --- | --- |
| CommonMark core | ✅ all | — |
| GFM | tables, strikethrough, footnotes | task lists (rendered as plain text), autolinks extension |
| Math | `$…$`, `$$…$$`, `$$…$$ (label)`, `{math}` directive (`:label:`, `:tag:`), `{math}` role | bare `\begin{align}` (amsmath ext.) outside `$$`; blank lines inside `$$` (use `{math}`) |
| Fences | backtick fences, colon fences `:::` | — |
| Targets | `(label)=` | — |
| Admonitions | `note tip important warning caution danger attention hint error seealso admonition` (+ `:class:` ignored) | `:class: dropdown` (rendered expanded + hint) |
| Figures / images | `{figure}` (`:alt: :width: :name:`), `{image}` | `:align:` (ignored with hint) |
| Code | fenced code, `{code-block}` / `{code}` (`:caption: :emphasize-lines: :linenos:`) | `{literalinclude}` → use `{anchor}` (hint) |
| Roles | `eq ref cite cite:p cite:t math sub sup` + ScOpic `port sym` | `doc download abbr` etc. |
| Citations | `[@key]`, `[@a; @b]`, bare `@key` (if key exists), `{cite}` | CSL-JSON bibliographies (v1.x) |
| Comments | `% line comment` | block comments `+++` (treated as thematic break + hint) |
| Includes | — | `{include}` |
| Notebooks | — | `{code-cell}`, `{glue}` (v1.x via notebook ingestion) |

### 6.4 Directive Option Grammar

```text
fence-line   := FENCE "{" name "}" [ WS argument ] EOL
name         := [a-z][a-z0-9-]*
option-block := ( ":" key ":" [ WS value ] EOL )*        ; MUST be the first lines of the body
             |  "---" EOL yaml-mapping "---" EOL           ; alternative YAML option block
key          := [a-z][a-z0-9-]*
value        := rest of line, trimmed; typed per directive spec (string | bool | int | css-length |
                enum | id | label-list (comma-separated) | line-ranges "3-5,8")
body         := remaining lines (first blank line after options optional)
```

- Unknown option → `SCOP-P103` warning (ignored). Missing required argument → `SCOP-P104` error → `Error` block.
- Option values are validated by `OptionSpec` declared per Renderer (§8.3), so validation is generic and consistent.

### 6.5 ScOpic Directives — Exact Specification

#### 6.5.1 `{portal}` — containment card (zoom)

| Part | Spec |
| --- | --- |
| Argument | **Required.** `PortId` or alias |
| Options | `:title:` string · `:summary:` inline MyST · `:emphasis:` `primary\|normal\|minor` · `:group:` string |
| Body | Optional MyST teaser (≤ 1 short paragraph recommended; > 400 chars → `SCOP-P110` hint) |
| Semantics | Declares placement and (via §5.3 step 3) canonical-parent inference. Consecutive portals (with only blank lines between them) are grouped into one `PortalGrid` |
| Compiles to | `PortalIR` (`Child` or `Teleport`) |

#### 6.5.2 `{anchor}` — live code slice

| Part | Spec |
| --- | --- |
| Argument | **Required.** `path#symbol.path` · `path:L120-L158` · `path:L120` · `path` |
| Options | `:name:` anchor name (default: last symbol segment; else `file-stem`, `file-stem-L120`) · `:implements:` label-list · `:caption:` inline MyST · `:emphasize-lines:` line ranges (relative to the slice) · `:collapse:` `full\|signature` (default `full`) · `:lang:` override · `:context:` int 0..=10 extra lines around region anchors |
| Body | Must be empty (a non-empty body → `SCOP-P111` warning, ignored) |
| Identity | `AnchorKey = "<port-id>/<name>"`; duplicate names in one Port → `SCOP-A511` error (add `:name:`) |
| Compiles to | `AnchorIR` (§7) |

#### 6.5.3 `{plot}` — interactive plot

| Part | Spec |
| --- | --- |
| Argument | **Required.** Path to `.json` (Plotly figure: object with `data` array) or Vega/Vega-Lite spec (`$schema`) |
| Options | `:kind:` `auto\|plotly\|vega-lite\|vega` (default `auto`) · `:height:` css-length (default `420px`) · `:caption:` · `:name:` label · `:validates:` PortId |
| Validation | Max 5 MiB (`SCOP-B607`); JSON must parse; Plotly trace types collected for runtime selection (§11.6) |
| Compiles to | `Plot` block + asset (raw JSON, content-addressed) |

#### 6.5.4 `{embed}` — sandboxed HTML

| Part | Spec |
| --- | --- |
| Argument | **Required.** Path to a self-contained `.html` file |
| Options | `:height:` css-length (default `480px`) · `:caption:` · `:allow:` subset of `popups, downloads` (scripts are always allowed) |
| Rules | `allow-same-origin`, `allow-top-navigation`, `allow-forms` are **impossible** to request (§14.4). The file must not reference external resources (NFR-9). Detected `http(s)://` resource URLs → `SCOP-B608` warning |
| Compiles to | `Embed` block + asset |

#### 6.5.5 `{diagram}` — diagram-as-code

| Part | Spec |
| --- | --- |
| Argument | Optional path: `.svg` (including `.excalidraw.svg`), `.mmd`/`.mermaid`, `.dot`/`.gv`, `.d2` |
| Body | Inline source when no argument (requires `:lang:`) |
| Options | `:lang:` `svg\|mermaid\|dot\|d2` · `:caption:` · `:name:` · `:portals:` (D-12, below) |
| Rendering | **svg** → sanitised (ammonia SVG profile: no scripts, no foreign objects, no external hrefs) and stored as an asset. **mermaid** → client-side, lazy Mermaid runtime, `securityLevel: "strict"`. **dot/d2** → rendered at compile time **only if** listed in `[build].diagram_tools` (see §3.2) and the tool is on `PATH`; output SVG is sanitised and content-addressed by `(tool, tool --version, source)`. Tool missing → `SCOP-B604` + source shown as code. |
| Compiles to | `Diagram` block (with `portals`, D-12) |

##### 6.5.5a Diagram Portals (D-12, added in v1.2)

```markdown
:::{diagram} overview.mmd
:caption: Solver overview
:portals: assemble -> galerkin-assembly, solve -> time-loop, bc -> boundary-conditions
:::
```

| Part | Spec |
| --- | --- |
| Grammar | `:portals:` = comma-separated `node -> port-id` pairs. `node` is the author's node key; `port-id` is a Port id or alias. A node appears at most once (`SCOP-T309` error otherwise; the first pair wins) |
| Node key per language | **mermaid:** the flowchart / class / state node id as written in the source (`A[Assemble]` → `A`). **dot:** the node name (Graphviz emits it as the node `<title>`). **d2:** the shape key. **svg:** an element `id`. The shell matches keys to rendered elements through the attribute each pinned renderer emits; this mapping is covered by a shell test per renderer and pinned version (§17) |
| Supported diagram kinds | Mermaid `flowchart`/`graph`, `classDiagram`, `stateDiagram-v2`; all dot, d2 and svg. Portals on any other Mermaid kind → `SCOP-T311` warning; the portals still work through the link list below |
| Compile-time checks | Unknown Port → `SCOP-T310` error; the pair is dropped. Node not found: for svg/dot/d2 the engine checks the produced SVG → `SCOP-T309` error. For Mermaid the engine performs a **lexical** check of node ids (no Mermaid in Rust) and emits `SCOP-T309` only when the id clearly does not occur; anything it cannot decide is left to the shell (below) |
| Topology | Each pair is a portal edge `(this Port → port-id, block, position)` for §5.3. Position = (block position, index in `:portals:`), so children reached through a diagram are ordered by the diagram's place in the document, then by the `:portals:` order |
| Rendering | The diagram renders as before. The shell then makes every matched node a focusable link (`role="link"`, `tabindex="0"`, `aria-label` = card title) and styles it by `card.kind` (child vs teleport, same tokens as cards). Under the diagram a compact **portal list** of real `<a href="#/id">` links is always rendered (keyboard, screen reader, print, no-JS, reduced motion, unmatched nodes, and the period before a lazy diagram is hydrated) |
| Mermaid source | `click` / `callback` / `href` lines in Mermaid source are ignored by `strict`; the engine also strips them and emits `SCOP-T312` hint ("use `:portals:`"). Navigation is attached by the shell only |

#### 6.5.6 Roles

| Role | Content grammar | Compiles to |
| --- | --- | --- |
| `{port}` | `` `id` `` or `` `link text <id>` `` | `InlineIR::PortRef` (`SeeAlso`, teleport) |
| `{sym}` | `` `path#symbol` `` or `` `text <path#symbol>` `` | `InlineIR::SymRef` (hover preview; click → the Port anchoring it if one exists, else the slice in a popover) |
| `{eq}` | `` `label` `` | `InlineIR::EqRef` |
| `{ref}` | `` `label` `` or `` `text <label>` `` | `InlineIR::Ref` |
| `{cite}` / `{cite:p}` / `{cite:t}` | `` `key1,key2` `` | `InlineIR::Cite` |
| `{math}` | `` `tex` `` | `InlineIR::Math` |
| `{sub}` / `{sup}` | `` `text` `` | `Sub` / `Sup` |

### 6.6 Equation Label Extraction

1. **Dollar-math paragraphs.** A paragraph whose events are exactly `[DisplayMath(tex)]` or `[DisplayMath(tex), Text(t)]` where `t` matches `^\s*\(([A-Za-z][A-Za-z0-9_:.\-]*)\)\s*$` → `Math { tex, label }`.
2. **`{math}` directive.** Raw body = tex; `:label:` (alias `:name:`) = label; `:tag:` = display override.
3. **Target syntax.** `(label)=` directly before a math block also labels it (conflicting labels → `SCOP-R403`).
4. **Within-tex `\label{}`.** Detected and **stripped** with `SCOP-P112` hint ("use MyST label syntax") — KaTeX does not support cross-references.
5. Labels are registered in the map-global label table in phase 5.

### 6.7 Raw HTML

- `allow_raw_html = false` (default): sanitised with `ammonia` (block and inline), `SCOP-P106` info when something was stripped.
- `allow_raw_html = true`: passed through, but still stripped of `<script>`, `on*=` handlers and `javascript:` URLs. Scripts are possible only via `{embed}` (§14.4).

### 6.8 Spans & Error Reporting

Every node carries an original-source `Span` (byte range + 1-based line/col), corrected through the colon-fence source map. All diagnostics point to exact positions, which the CLI renders through `miette` and the shell displays inline.

### 6.9 Conformance Testing (H-12)

| Layer | Method |
| --- | --- |
| **MyST spec cases** | Vendor `myst.tests.json` from the upstream MyST spec repository at a **pinned commit** into `crates/scopic-myst/tests/conformance/`. Each case is tagged `supported` / `unsupported` in `subset.toml`. |
| **Supported cases** | Our `PortAst` is converted to an **mdast-subset JSON** and compared with the case's expected mdast (normalised: positions dropped; MyST-only data fields mapped). |
| **Unsupported cases** | Assert that parsing **never panics**, emits `SCOP-P105`, and degrades to raw text or code. |
| **ScOpic directives** | Golden snapshot tests (`insta`) for every directive × option combination, including error paths. |
| **Fuzzing** | `cargo-fuzz` target `myst_parse` (no panics, bounded time) runs nightly. |
| **Subset drift** | Bumping the pinned spec commit is a dedicated PR. `docs/myst-subset.md` is regenerated from `subset.toml`. |

---

## 7. Symbol Extraction, Drift Detection & Acknowledgement

### 7.1 Language Coverage (v0.x)

| Language | Grammar crate | Extensions | Case-sensitive | Qualified path separator in source → canonical `.` |
| --- | --- | --- | --- | --- |
| Rust | `tree-sitter-rust` | `.rs` | yes | `::` |
| C | `tree-sitter-c` | `.c .h` | yes | — |
| C++ | `tree-sitter-cpp` | `.cc .cpp .cxx .hpp .hh .hxx .h`*`.cu`* | yes | `::` |
| Python | `tree-sitter-python` | `.py .pyi` | yes | `.` |
| TypeScript / TSX | `tree-sitter-typescript` | `.ts .mts .cts` / `.tsx` | yes | `.` |
| JavaScript | `tree-sitter-javascript` | `.js .mjs .cjs .jsx` | yes | `.` |
| Fortran | `tree-sitter-fortran` | `.f .for .f77 .f90 .f95 .f03 .f08 .F .F90` | **no** | `%` / module-contains |

\* `.h` defaults to C; it switches to C++ if `[sources.languages]` says so or the repository contains no `.c` files but does contain C++ files. `.cu` → C++ via config.

### 7.2 Symbol Model

```rust
// crates/scopic-plugin-api — shared types
pub struct FileSymbols {
    pub file: RelPath,
    pub lang: LanguageId,
    pub content_hash: Hash128,              // blake3 of file bytes
    pub extractor_version: u32,
    pub symbols: Vec<SymbolRecord>,         // ORDER: start byte
    pub parse_errors: u32,                  // count of ERROR/MISSING nodes (SCOP-A510 if > 0 near anchors)
}
pub struct SymbolRecord {
    pub name: String,                       // unqualified
    pub qualified: String,                  // canonical, "."-joined container chain: "Solver.step"
    pub kind: SymbolKind,
    pub byte_range: (u32, u32),             // whole definition (excl. leading doc comments)
    pub lines: (u32, u32),                  // 1-based inclusive
    pub signature_end_line: u32,            // for :collapse: signature
    pub body_hash: Hash128,                 // normalised token hash (§7.5)
    pub is_public: bool,                    // best-effort visibility (scaffold ranking only)
    pub is_definition: bool,                // false for C/C++ prototypes / forward decls
}
```

### 7.3 Extraction via ScOpic-Owned Queries

- Each language ships **ScOpic's own** `queries/<lang>/symbols.scm` (versioned with the extractor). Upstream `tags.scm` files are not relied upon (Fortran has none; the others vary).
- Capture convention: `@definition.<kind>` on the definition node + `@name` on its name node. Containers are captured as `@container.<kind>` + `@name`.
- **Qualification:** for each definition, walk ancestors and collect enclosing container names.

| Language | Containers contributing to `qualified` | Notes |
| --- | --- | --- |
| Rust | `mod_item`, `impl_item` (type name), `trait_item` | `impl Trait for Solver { fn step }` → `Solver.step`. A clash with an inherent `Solver.step` → the trait method also gets `Solver.<Trait>.step`, and the plain path is ambiguous (§7.4) |
| C++ | `namespace_definition`, `class_specifier`, `struct_specifier`; out-of-line `qualified_identifier` declarators (`void ns::Foo::bar()`) | Definitions preferred over declarations |
| C | — (flat) | `static` functions are included |
| Python | `class_definition`, enclosing `function_definition` | Decorated definitions: the range includes decorators |
| TS/JS | `class_declaration`, `namespace`/`module`, `interface_declaration`; exported `const f = () =>` counts as a function | |
| Fortran | `module`, `submodule`, `program`, type-bound `contains` | Matching is ASCII-case-insensitive; the canonical path keeps the source casing |

- **Suffix matching:** an anchor path matches a record whose `qualified` **ends with** the anchor path at a segment boundary (`Foo.bar` matches `ns.Foo.bar`) **if unique**.
- **Overloads / ambiguity:** multiple matches → `SCOP-A505` error listing candidates `file:line qualified`. Disambiguate with `~N` (`Foo.bar~2`, N = 1-based source order among matches), which carries a `SCOP-A512` hint ("positional; fragile").

### 7.4 Resolution Fallback Chain (H-03)

Input: `AnchorTarget`, optional baseline `B` from `scop.lock`.

| Step | Name | Procedure | Result |
| --- | --- | --- | --- |
| **S1** | Symbol path | Parse the target file; match path (exact, else unique suffix) | found → compare with `B` (below) |
| **S2** | AST span (same file) | Not found by path: search the same file for a **unique** record with the same **unqualified name** and a compatible kind (e.g. a function moved into an `impl` or class) | found → **Moved** if `body_hash == B.body_hash`; else **Changed** with `relocated_to` |
| **S3** | Normalised body hash (repository-wide) | Requires `B`. Look up `B.body_hash` in the lazily built **same-language** body-hash index (§7.6) | exactly 1 match → **Moved** (`relocated_to`); > 1 → **Broken** + `candidates` (`SCOP-A508`); 0 → S4 |
| **S4** | File region | Region anchors: check range validity; compare the normalised `region_hash`; if it differs, slide a window of the same line count over the file looking for `B.region_hash` → found = **Moved**, file exists = **Changed**, missing = **Broken**. Symbol anchors that reach S4: **Broken**; if the file exists and `B.lines` fits, show the last-known region as a **stale slice** (`stale: true`) | |

**Comparison after S1 succeeds:**

| Condition | State |
| --- | --- |
| `B` absent | **Fresh** + `SCOP-A504` "unbaselined" (severity per `[drift].unbaselined`) |
| `body_hash == B.body_hash` | **Fresh** (line shifts within the file are invisible by design) |
| `body_hash ≠ B.body_hash` | **Changed** (`SCOP-A502` warning) |

**Severity mapping (blueprint §8.4):** Fresh → none · Moved → Info (`SCOP-A503`) · Changed → Warning (`SCOP-A502`) · Broken → Error (`SCOP-A501`).

**Unsupported language with a symbol anchor** → `SCOP-A506` error ("use a region anchor").

### 7.5 Normalisation (algorithm version `normalizer = 1`)

**Symbol body hash (tree-sitter languages):**

1. Take the definition node's subtree.
2. Walk the **leaf nodes** in order. Skip nodes whose kind is in the language's `comment_kinds` set (if `ignore_comments`). Also skip docstring expression statements in Python when they are the first statement of a function or class body (if `ignore_comments`).
3. For each kept leaf, append `kind_id:u16 ‖ utf8(text)` with **no whitespace**. Fortran: lowercase identifier and keyword text.
4. `body_hash = blake3-128(sequence)`.

**Consequences:** reformatting (rustfmt, black, clang-format) → **Fresh**. Comment/docstring edits → **Fresh** (configurable). Renaming a local variable → **Changed** (intended: it is a semantic edit).

**Region hash (any file):** CRLF→LF, trim trailing whitespace, collapse runs of blank lines, then `blake3-128` of the joined lines.

**Version bumps:** any change to steps 1–4 increments `normalizer`. Lock entries with an older `normalizer` are **re-baselined silently** if the anchor resolves at S1 with the old algorithm's hash matching (both algorithms are kept for one major version); otherwise they are reported as Changed with a `SCOP-A513` note.

### 7.6 Indexing Strategy & Scale (NFR-5)

| Index | When built | Scope |
| --- | --- | --- |
| Per-file `FileSymbols` | On demand, for files referenced by anchors/`{sym}` | Only referenced files |
| Body-hash index (S3) | **Lazily**, only when ≥ 1 anchor reaches S3 | All files of the anchor's language within `[sources]`, built in parallel with `rayon`; memoised in `CompileCache` |
| Name index ("did you mean") | Same trigger as S3 | Unqualified name → records |

- Binary files (NUL in the first 8 KiB) and files > `max_file_size` are skipped (`SCOP-A507`).
- Parse time budget per file: 2 s (tree-sitter timeout); exceeded → `SCOP-A514` and region fallback.

### 7.7 Acknowledgement Workflow (D-10)

| Action | Command / UI | Effect on `scop.lock` |
| --- | --- | --- |
| Baseline new anchors | `serve`: **automatic** for unbaselined anchors that resolve at S1 (written after a 1 s quiet period); `scopic check --baseline` explicitly | Adds entries |
| Acknowledge changed/moved anchors | `scopic check --ack <anchor-key\|port-id>…` · `--ack-all` · Shell (dev only): **"Mark reviewed"** button on a drift badge → `ClientMsg::Ack` | Updates `body_hash`, `file`, `path`, `lines`, `region_hash`, `acked_rev` |
| Apply suggested relocation | `scopic check --fix-moved` | Rewrites the `{anchor}` argument in the Port file to `relocated_to` **and** updates the lock (one of the only two Port-file edits, both explicit) |
| CI | `scopic check` | **Never writes.** Fails on Error (Broken, unresolved refs, topology errors); `--deny warnings` also fails on Changed / unbaselined |

**Writer rules:** the lock is written atomically (temp file + rename), sorted, with a trailing newline. In external maps it lives in the map dir (R-E1). `check` in CI with a missing lock → every anchor is unbaselined → `SCOP-A504` per anchor (warning by default).

> **v1.21:** `--baseline` also removes entries of anchors no longer in the map, only when the map compiles without errors (see the v1.21 note in §16.5).

### 7.8 Highlighting

`tree-sitter-highlight` with ScOpic-vendored `highlights.scm` per language. Highlight names are mapped onto the fixed IR class table (§4.4). Unknown or unsupported languages → class 0 (plain). Output is deterministic.

---

## 8. Plugin Seams: Extractor & Renderer Registries

### 8.1 Philosophy (H-04, H-05)

- **Static registration now; dynamic loading later.** All built-ins implement the same public traits a future plugin will implement. Dynamic plugins (WASM components) are an ecosystem-stage ADR and are **not** built in v0.x/v1.
- The engine sees only `&Registry` (AP-5). `scopic-cli::registry::builtin()` is the single place where built-ins are wired.

### 8.2 `Extractor` Trait

```rust
// crates/scopic-plugin-api/src/extractor.rs
pub trait Extractor: Send + Sync + 'static {
    /// Stable id, e.g. "rust". Used in lock entries and cache keys.
    fn id(&self) -> &'static str;
    /// Bump on ANY change to extraction, qualification or normalisation output.
    fn version(&self) -> u32;
    /// Extensions and language names this extractor claims (config can override).
    fn languages(&self) -> &[LanguageSpec];
    fn case_sensitive(&self) -> bool { true }

    /// Parse and extract all symbols with precomputed body hashes.
    fn extract(&self, file: &SourceFile, opts: &NormalizeOpts) -> Result<FileSymbols, ExtractError>;

    /// Syntax-highlight a 1-based inclusive line range of an already-read file.
    fn highlight(&self, file: &SourceFile, lines: (u32, u32)) -> Vec<HlLine>;

    /// Optional: language-specific path parsing ("ns::Foo::bar" → ["ns","Foo","bar"]).
    fn split_path<'a>(&self, path: &'a str) -> Vec<&'a str> { path.split('.').collect() }
}

pub struct LanguageSpec { pub name: &'static str, pub extensions: &'static [&'static str] }
pub struct SourceFile { pub path: RelPath, pub bytes: std::sync::Arc<[u8]>, pub content_hash: Hash128 }
pub struct NormalizeOpts { pub ignore_comments: bool }
```

**Built-in implementation:** one generic `TreeSitterExtractor` configured by data:

```rust
// crates/scopic-symbols
pub struct TreeSitterLanguageConfig {
    pub id: &'static str,
    pub version: u32,
    pub language: tree_sitter_language::LanguageFn,
    pub languages: &'static [LanguageSpec],
    pub symbols_query: &'static str,       // include_str!("../queries/<lang>/symbols.scm")
    pub highlights_query: &'static str,
    pub comment_kinds: &'static [&'static str],
    pub docstring_rule: DocstringRule,     // None | PythonFirstStatement
    pub case_sensitive: bool,
    pub path_separators: &'static [&'static str],   // ["::"], ["."], ["%"]
}
pub struct TreeSitterExtractor { cfg: &'static TreeSitterLanguageConfig, query: tree_sitter::Query /* compiled once */ }
```

A non-tree-sitter extractor (e.g. a future OpenFOAM dictionary or HDF5 metadata extractor) implements `Extractor` directly.

### 8.3 `Renderer` and `RoleRenderer` Traits

```rust
// crates/scopic-plugin-api/src/renderer.rs
pub trait Renderer: Send + Sync + 'static {
    /// Directive name without braces: "plot".
    fn name(&self) -> &'static str;
    fn version(&self) -> u32;
    fn option_spec(&self) -> &'static OptionSpec;      // generic validation (§6.4)
    fn argument(&self) -> ArgumentSpec;                // Required | Optional | None + type
    fn body(&self) -> BodySpec;                        // Empty | Raw | Markdown
    /// Compile one directive occurrence. MUST be deterministic and side-effect free
    /// except through `ctx` (assets, diagnostics, runtime requests, edges).
    fn compile(&self, ctx: &mut dyn RenderCtx, node: &DirectiveNode) -> Result<BlockKindIR, RenderError>;
}

pub trait RoleRenderer: Send + Sync + 'static {
    fn name(&self) -> &'static str;                    // "port", "sym", "eq", …
    fn compile(&self, ctx: &mut dyn RenderCtx, content: &str, span: Span) -> Result<InlineIR, RenderError>;
}

/// Capability surface handed to renderers by the engine.
pub trait RenderCtx {
    fn port_id(&self) -> &PortId;
    fn config(&self) -> &MapConfig;
    fn resolve_path(&self, raw: &str, from: PathBase) -> Result<ResolvedPath, PathError>;   // §3.7
    fn read(&self, path: &ResolvedPath) -> Result<std::sync::Arc<[u8]>, ReadError>;          // map dir or target (read-only)
    fn add_asset(&mut self, bytes: std::sync::Arc<[u8]>, mime: &str, ext: &str) -> AssetRefIR; // CAS
    fn require_runtime(&mut self, kind: RuntimeKindIR);
    fn resolve_anchor(&mut self, target: &AnchorTargetSpec, name: &str) -> ResolvedAnchor;   // §7.4
    fn resolve_port(&self, id: &str) -> Option<PortId>;
    fn resolve_label(&self, label: &str) -> Option<LabelRefIR>;
    fn register_edge(&mut self, edge: PendingEdge);    // cross-links (implements, validates)
    fn compile_markdown(&mut self, blocks: &[Node<Block>]) -> Vec<BlockIR>;   // nested bodies
    fn compile_inlines(&mut self, inlines: &[Node<Inline>]) -> Vec<InlineIR>;
    fn diag(&mut self, d: Diagnostic);
}
```

### 8.4 Registry

```rust
// crates/scopic-plugin-api/src/registry.rs
pub struct Registry {
    extractors: Vec<std::sync::Arc<dyn Extractor>>,                       // ORDER: registration
    by_extension: std::collections::BTreeMap<String, usize>,
    renderers: std::collections::BTreeMap<&'static str, std::sync::Arc<dyn Renderer>>,
    roles: std::collections::BTreeMap<&'static str, std::sync::Arc<dyn RoleRenderer>>,
}
impl Registry {
    pub fn builder() -> RegistryBuilder;
    pub fn extractor_for(&self, path: &RelPath, overrides: &LanguageOverrides) -> Option<&dyn Extractor>;
    pub fn renderer(&self, name: &str) -> Option<&dyn Renderer>;
    pub fn role(&self, name: &str) -> Option<&dyn RoleRenderer>;
    /// Fingerprint of all (id, version) pairs — part of every cache key (§10.4).
    pub fn fingerprint(&self) -> Hash128;
}
// RegistryBuilder::register_* panics on duplicate names (programmer error, caught by tests).
```

**Built-in registration table (`scopic-cli::registry::builtin()`):**

| Kind | Names |
| --- | --- |
| Extractors | `rust`, `c`, `cpp`, `python`, `typescript`, `tsx`, `javascript`, `fortran` |
| Renderers (ScOpic) | `portal`, `anchor`, `plot`, `embed`, `diagram` |
| Renderers (MyST) | `note`, `tip`, `important`, `warning`, `caution`, `danger`, `attention`, `hint`, `error`, `seealso`, `admonition`, `math`, `figure`, `image`, `code-block`, `code` |
| Roles | `port`, `sym`, `eq`, `ref`, `cite`, `cite:p`, `cite:t`, `math`, `sub`, `sup` |

### 8.5 Shell-Side Seam

The TS shell keeps a parallel **view registry** keyed by block `type`. Built-in views register at startup. `Custom { renderer, data }` blocks look up `renderer` in the same registry; if it is unknown, a neutral placeholder is shown. A future plugin package ships a Rust `Renderer` **and** a TS view module that the bundler inlines. The IR does not change.

---

## 9. Source Layer: Worktrees, Revisions & External Maps

### 9.1 Map/Target Decoupling (H-11, R-M1–R-M3)

```rust
// crates/scopic-source — specification
pub trait SourceProvider: Send + Sync {
    fn identity(&self) -> &TargetIdentity;                 // remote, revision, dirty, license
    fn walk(&self, filter: &SourceFilter) -> Vec<RelPath>; // sorted; respects gitignore + [sources]
    fn read(&self, path: &RelPath) -> Result<std::sync::Arc<[u8]>, ReadError>;
    fn exists(&self, path: &RelPath) -> bool;
    fn content_hash(&self, path: &RelPath) -> Result<Hash128, ReadError>;  // memoised
}
pub struct WorktreeSource { root: camino::Utf8PathBuf, /* read-only handles only */ }
pub struct GitRevisionSource { repo: gix::ThreadSafeRepository, tree: gix::ObjectId }  // H-01, --rev
pub struct TargetIdentity {
    pub remote: Option<String>,
    pub revision: Option<String>,     // HEAD commit (WorktreeSource) or the requested rev
    pub dirty: bool,
    pub license: Option<String>,
}
```

- **In-repo:** target root = `<map dir>/<[target].path>` (default `..`). `.scopic/` itself is always excluded from `walk`.
- **External:** `--repo <dir>` overrides `[target].path`; `--map <dir>` selects the map dir.
- Anchors are always target-root-relative (R-M2). An in-repo map can be moved out (or vice versa) by changing only `[target].path`.

### 9.2 Revisions (H-01)

- `GitRevisionSource` reads blobs directly from the object database through `gix`; the worktree is never checked out or modified.
- v0.x exposes `--rev` **only** on `scopic build` and `scopic check`, behind `--experimental` (the full time-travel UX is v2). The engine contract is fully exercised now.

### 9.3 External-Map Pinning (R-E2, R-E3)

| Situation | Behaviour |
| --- | --- |
| `scopic init --external --repo ../lib` | Writes `[target] remote` (from `origin`, if present) and `revision` = HEAD |
| `--repo` HEAD ≠ pinned `revision` | `SCOP-B606` with severity from `pin_policy` (`warn` default; `error` fails `check`/`build`). Drift is computed against **the provided repo** (showing what changed since the pin) |
| `--repo` remote ≠ recorded `remote` | `SCOP-B609` warning ("is this the same repository?") |
| Target is not a git repo | Identity is `None`; pinning is unavailable → `SCOP-B610` info (**v1.6:** `SCOP-B611`, see below) |
| `scopic check --repin` | Updates `revision` (and `remote`) in `scop.toml` — inside the map dir only |

**v1.6 — as built in M8:**

| Assumed (v1.5) | Observed / decided (M8) | Rule (v1.6) |
| --- | --- | --- |
| Identity through `gix` | Only `HEAD`, refs, `packed-refs`, `commondir` and `[remote]` in `config` are needed for the identity; `gix` would add ~100 crates for that | `scopic_source::git` reads those files directly, read-only and without running `git` (linked worktrees and `.git` files included). `gix` stays planned for `GitRevisionSource` (`--rev`, §9.2) |
| `TargetIdentity.dirty` | Needs a full status scan on every compile | Not computed (always `false`) |
| "External" = `--repo` given | `--repo` also works for in-repo maps; `[target].path` can point outside | External ⇔ the map dir is not inside the target root (canonical paths). Recorded as `TargetIR.mode` |
| Not a Git repository → `SCOP-B610` | B610 already names the embed-handler warning (v1.4) | `SCOP-B611` info, for external maps and pinned in-repo maps only (an unpinned in-repo map outside Git is silent) |
| Pin required for external maps (§3.2) | — | An external map without a pin gets `SCOP-B606` warning; a pin may be abbreviated (≥ 7 hex digits). Remotes compare as `host/path` (SSH and HTTPS forms, `.git` and case ignored) |
| `init --external <DIR> --repo ../lib` | — | The target is `--repo`, else `init`'s positional DIR; `[target].path` is written relative to the map dir, so `--repo` becomes optional. A map dir inside the repository is refused before anything is created. `init --update --map DIR` works for external maps |
| `--repin` updates `scop.toml` | — | Only the `revision` and `remote` lines of `[target]` change; comments and other keys stay |
| `serve --repo` | Recompiles re-located the map without `--repo` (fell back to `[target].path`) | `--repo` is kept for every recompile, lock write and editor jump (R-M3) |

### 9.4 Licence Notice (R-E4)

Detection order: `[target].license` → manifest fields (`Cargo.toml` `package.license`, `package.json` `license`, `pyproject.toml` `project.license`) → `LICENSE*`/`COPYING*` header fingerprints for MIT, Apache-2.0, BSD-2/3-Clause, GPL-2.0/3.0, LGPL-2.1/3.0, MPL-2.0 (built-in table). Unknown → `"unknown"`.
For **external** maps whose Bundles embed code slices, `scopic build` prints `SCOP-B605`: *"This bundle includes N code excerpts from `<remote>` (licence: X). Redistribution is subject to that licence."* It never blocks the build.

### 9.5 Cross-Platform Paths (NFR-7)

- Internally, `camino::Utf8PathBuf` for OS paths and `RelPath` (validated `/`-separated, NFC-normalised strings) for everything that is emitted.
- Non-UTF-8 paths are skipped with `SCOP-S702`.
- Case-insensitive filesystems: anchor file lookups are exact-case. A case mismatch is detected via directory listing → `SCOP-A515` "case differs" (resolution still succeeds, but the warning prevents Linux-only breakage).

---

## 10. Live Dev Server & Incremental Engine

### 10.1 Process Architecture

``` text
                    ┌────────────── scopic serve ──────────────┐
 fs events ──► [Watcher task] ──► [Debouncer 75 ms] ──► [Scheduler]
                                                         │  latest-wins coalescing
                                                         ▼
                                            [Compile worker] (spawn_blocking + rayon)
                                                         │  CompileOutput + diff vs previous
                                                         ▼
                                          [State: Arc<Snapshot>] ──► broadcast ──► [WS clients]
                                                         ▲                                │
 HTTP GET (axum) ────────────────────────────────────────┘◄──── subscribe / ack / open ──┘
```

- **Runtime:** `tokio` multi-thread. Compilation runs on `spawn_blocking`, with `rayon` inside.
- **Snapshot:** an immutable `Arc<Snapshot { rev, output: CompileOutput, port_index }>` swapped atomically (`arc-swap`-style `RwLock<Arc<…>>`). Readers never block the compiler.

### 10.2 Watcher (`notify` 9 + `notify-debouncer-full` 0.8)

| Concern | Rule |
| --- | --- |
| Roots | Map dir (recursive) **and** target root (recursive) |
| Filtering | Drop events under `dist/`, `.cache/`, `.git/`; for target paths, apply `.gitignore` (`ignore` matcher) + `[sources]` include/exclude. Map-dir `.md` and `scop.toml`/`scop.lock` changes always pass |
| Self-writes | Lock writes by the server are recorded with their content hash; matching events are ignored (no feedback loop) |
| Editor atomic saves | Handled by the debouncer's rename tracking |
| Limits | inotify watch-limit error → fall back to `PollWatcher` (1 s interval) for the target root, with `SCOP-S701` warning and the `sysctl` hint |
| Debounce | 75 ms quiet period |

### 10.3 Change Classification → Minimal Recompute

| Changed file | Invalidates |
| --- | --- |
| `scop.toml` | Everything (full compile) |
| `scop.lock` (external edit, e.g. `git pull`) | Drift states of all anchors (no re-parse) |
| Port `.md` | That Port's AST → its collected facts → topology (recomputed fully; O(n), cheap) → recompile **that Port** + Ports whose fingerprint depends on it (§10.4) |
| Trail `.md` | Manifest only |
| Target source file `f` | `FileSymbols(f)` → anchors/`{sym}` referencing `f` → their Ports; S3 index entry for `f` (if built) |
| Asset file (plot JSON, svg, html) | Ports referencing it |
| `.bib` | Ports with citations |

### 10.4 Incremental Cache (memoisation only — ADR-0002)

```rust
// crates/scopic-engine/src/cache.rs — specification
pub struct CompileCache {
    file_hashes: HashMap<FileKey, (Metadata /*mtime,len*/, Hash128)>,
    asts:        HashMap<(Hash128 /*file*/, u32 /*parser ver*/), std::sync::Arc<PortAst>>,
    symbols:     HashMap<(Hash128 /*file*/, &'static str /*extractor*/, u32 /*ver*/, bool /*ignore_comments*/), std::sync::Arc<FileSymbols>>,
    body_index:  HashMap<LanguageId, std::sync::Arc<BodyHashIndex>>,   // rebuilt incrementally per file
    ports:       HashMap<PortId, (Fingerprint, std::sync::Arc<PortIR>, Vec<AssetRefIR>)>,
}
/// A Port's compile fingerprint = hash of everything its PortIR depends on:
pub struct Fingerprint(Hash128);
// inputs: AST hash · config hash · registry fingerprint · lock entries of its anchors ·
//         FileSymbols hashes of anchored files · titles/summaries of Ports it shows as cards or links ·
//         numbers of labels it references · bib hash (if it cites) · asset content hashes ·
//         its own topology facts (parent, children ids, portal kinds)
```

- **Why hand-rolled instead of `salsa`:** the dependency graph is shallow and explicit (≈ 10 input kinds), Port-granular fingerprints suffice for the < 200 ms target, and a hand-rolled cache keeps the engine sync, simple and auditable. Revisit if profiling shows topology or fingerprinting dominating at > 2,000 Ports (ADR-0002).
- **Correctness test:** for every fixture, every incremental edit sequence must produce output byte-identical to a cold compile (§17.2).

### 10.5 HTTP & WebSocket Surface

| Route | Method | Purpose |
| --- | --- | --- |
| `/` | GET | Shell `index.html` (dev variant: transport = `dev-ws`, CSRF-free WS session token inlined) |
| `/__scop/shell.<hash>.js`, `/__scop/shell.<hash>.css` | GET | Embedded shell |
| `/__scop/rt/<hash>.<ext>` | GET | Runtime assets |
| `/__scop/asset/<hash>.<ext>` | GET | Map assets (CAS only — no path-based serving) |
| `/__scop/port/<id>?h=<hash>` | GET | PortIR JSON fallback (reconnect / non-subscribed) |
| `/__scop/manifest` | GET | Current MapIR |
| `/__scop/ws` | GET → WS | Dev protocol (§4.7) |

- **Caching:** hash-addressed routes use `Cache-Control: immutable, max-age=31536000`; the others use `no-store`.
- **Compression:** `tower-http` `CompressionLayer` (gzip/br) for JSON and JS.

### 10.6 Robustness (G-5, NFR-14)

- The compile worker wraps each run in `std::panic::catch_unwind`. On panic: keep the previous snapshot, broadcast `Fatal` with `SCOP-X900`, log the backtrace, and continue watching.
- Fatal configuration errors: keep the last good snapshot and broadcast `Fatal`. The shell shows a dismissible banner and the last good map stays navigable.

### 10.7 Push Protocol & In-Place Update Contract

1. After compile `rev = n`, the server computes `changed = { ports whose shard_hash changed }` and `removed`.
2. It broadcasts `MapUpdated { rev, manifest, changed, removed }`. The manifest is sent whole (≈ 1 KB per 10 Ports; hundreds of Ports fit within a few tens of KB).
3. For each client, `PortUpdated` is sent for `changed ∩ subscribed`.
4. The shell applies the update **in place** (§12.11). It never navigates and never resets the zoom stack (G-4).
5. On reconnect: `Hello { have_manifest }` → the server sends the current `MapUpdated`, and the shell re-subscribes.

### 10.8 Editor Bridge

`ClientMsg::OpenInEditor` → the server resolves `file` against the map dir or target root (validated `RelPath`), formats `[serve].editor` (default: `$VISUAL`/`$EDITOR` heuristics, else `code --goto {file}:{line}`), splits it with `shell-words`, and spawns it with `std::process::Command` (**no shell**, §14.3). Dev only.

---

## 11. Static & Single-File Deterministic Bundler

### 11.1 Commands

| Command | Output |
| --- | --- |
| `scopic build` | Static folder at `<map dir>/dist/` (or `--out`) |
| `scopic build --single-file` | `<out>/<map_slug>.scopic.html` |
| `scopic build --keep-going` | Errors become placeholders; exit code 1 is still reported unless `--allow-errors` |
| `scopic build --report json` | Machine-readable size report |

> **v1.14 — `[build]` (§3.2) as built:**
>
> | Assumed (v1.13) | Observed (pre-release review) | Rule (v1.14) |
> | --- | --- | --- |
> | `[build].output`, `single_file_name` and `strict` take effect | They were parsed but ignored: the bundle always went to `<map dir>/dist/`, the single file was always `index.html`, warnings never failed a build | `scopic build` writes to `[build].output` (default `dist`, relative to the map dir) unless `--out` is given. `[build].strict = true` counts warnings as errors. `single_file_name` names the single file, `{map_slug}` being the map title as a lowercase id; the **default is now `index.html`** (was `{map_slug}.scopic.html`), so a single file and a folder open the same way and a Pages site serves it as is. `[content].external_links` is not implemented: the key is not read (unknown keys inside a section are not reported; only top-level ones, `SCOP-C003`) |

### 11.2 Static Folder Layout

```text
dist/
├── index.html                        # tiny bootstrap; references manifest by content hash
├── scop/
│   ├── shell.<h>.js  shell.<h>.css
│   ├── manifest.<h>.js               # __scop.manifest({...MapIR...})
│   ├── ports/<shard_hash>.js         # __scop.port("<id>", {...PortIR...})
│   ├── assets/<h>.<ext>              # images, svg, plot JSON (as <h>.js JSONP), embed html
│   └── rt/<h>.<ext>                  # only runtimes used (katex js/css/fonts, plotly-*, vega, mermaid)
└── THIRD_PARTY_LICENSES.txt          # licences of embedded runtimes (always present)
```

- **JSONP shards** (`.js` calling `__scop.port(...)`) load via `<script>` injection, which works on `file://` in every browser, unlike `fetch()`/XHR. Data assets needed by the shell (plot JSON) are also JSONP-wrapped (`__scop.asset("<h>", …)`). Binary assets (images, fonts) are referenced by URL (fine on `file://`).
- **As built (v1.5, M7):** `index.html` names the manifest shard in `<meta name="scopic-manifest" content="scop/<h>.js">` and holds the runtimes as inert `<script type="text/plain" data-src="scop/rt/<h>.js">` holders (lazy, §11.4). `<h>` is the 128-bit `blake3` of the file's bytes, KaTeX fonts included (`scop/rt/<h>.woff2`, referenced from the rewritten KaTeX CSS). Port shards are named by the manifest's `shard_hash`. `scop/` is cleared on every build, so no file of an earlier build remains. `THIRD_PARTY_LICENSES.txt` is always written (it says so when no runtime is embedded). Shards use compact JSON (DT-2).

### 11.3 Content-Addressed Asset Store

- `hash = blake3-128(bytes)`, file name `<hash>.<ext>`; identical bytes are stored once.
- `AssetTable` is a `BTreeMap<Hash128, AssetEntry { bytes, mime, ext, origin }>`, which makes iteration deterministic.
- MIME is decided from the extension via a **fixed built-in table** (never `mime_guess` heuristics that could vary).

### 11.4 Lazy Loading (H-08)

1. On boot the shell parses only the manifest.
2. Showing a Port loads its shard (inject `<script>` / `JSON.parse` the inline element).
3. **Prefetch** during idle time (`requestIdleCallback`, with a `setTimeout` fallback): the current Port's children and cross-link targets, total ≤ 1 MiB of `shard_bytes`.
4. Runtimes load when the first block needing them scrolls within 1 viewport (IntersectionObserver), or when a Port that lists the runtime is being approached (prewarm on card hover/focus).

### 11.5 Single-File Assembly (G-7)

```text
<!doctype html><html lang="en"><head>
  <meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
  <meta http-equiv="Content-Security-Policy" content="…§11.9…">
  <meta name="generator" content="scopic <version>">
  <title>{map title}</title>
  <style>{shell.css}</style>
</head><body>
  <noscript>This ScOpic map requires JavaScript.</noscript>
  <div id="scop-root"></div>
  <script type="application/json" id="scop-manifest">{MapIR JSON, "<" escaped as \u003c}</script>
  <script type="application/json" id="scop-p-{shard_hash}">{PortIR}</script>        ×N (preorder)
  <script type="application/octet-stream" id="scop-a-{hash}" data-mime="…">{base64}</script>  ×assets (non-JSON)
  <script type="application/json" id="scop-a-{hash}">{json asset}</script>                    ×JSON assets
  <script type="application/octet-stream" id="scop-rt-{hash}" data-mime="…">{base64}</script> ×runtime files
  <script>{shell.js}</script>
</body></html>
```

| Concern | Rule |
| --- | --- |
| Inert data | `type="application/json"` / `application/octet-stream` scripts are never executed. JSON escapes `<`, `>`, `&`, U+2028, U+2029 as `\uXXXX` so `</script>` cannot occur |
| Binary & runtimes | base64. On demand: decode → `Blob` → `URL.createObjectURL` → `<script src=blob:…>` / `<link href=blob:…>` / `@font-face src: url(blob:…)` |
| KaTeX fonts | Only `woff2` files are embedded (≈ 20 files); the CSS is rewritten at build time to reference the runtime asset ids, and the shell substitutes blob URLs |
| Images | `<img src=blob:…>` created from the inline base64 when rendered |
| Embeds | `iframe.srcdoc` from the decoded HTML (§11.9) |
| Ordering | Manifest, then shards in preorder, then assets by hash, then runtimes by hash, then the shell — fixed |

### 11.6 Runtime Selection (NFR-4)

| Runtime | Included when | Notes |
| --- | --- | --- |
| KaTeX | any `Math` block or `InlineIR::Math` | JS + CSS + woff2 fonts |
| Plotly | any `Plot` with `plot_kind = plotly` | **`plotly_bundle = "auto"`**: collect all trace `type`s (default `scatter`) → choose the **smallest** of `basic` (scatter, bar, pie) ⊂ `cartesian` (+ box, heatmap, histogram, histogram2d, histogram2dcontour, contour, image, violin, …) ⊂ `full`. The mapping table is vendored with the runtime pin. Unknown trace type → `full` |
| Vega | any `vega`/`vega-lite` plot | `vega` + `vega-lite` + `vega-embed`; expression interpreter mode for CSP (§11.9) |
| Mermaid | any `Diagram { Mermaid }` | `securityLevel: "strict"` |

### 11.7 Size Budget & Report (NFR-4)

```text
scopic build --single-file
  ✔ heat-solver.scopic.html  3.84 MiB  (budget: warn 8 MiB · max 32 MiB)
    shell            72 KiB
    manifest         18 KiB
    ports (41)      612 KiB   largest: galerkin-assembly 96 KiB, validation 71 KiB
    assets (12)     930 KiB   largest: results/profiles.json 410 KiB
    runtimes      2.22 MiB    plotly-cartesian 1.39 MiB · katex 0.61 MiB · (base64 +33%)
```

- `SCOP-B601` when > `single_file_warn`; `SCOP-B602` **error** when > `single_file_max`; per-shard `SCOP-B603` when > `shard_warn`.
- The JSON report (`--report json`) has the same data for CI tracking.

### 11.8 Determinism Rules (NFR-8)

| Rule | Implementation |
| --- | --- |
| **DT-1** Ordered iteration | `BTreeMap`/sorted `Vec` everywhere in engine output; `HashMap` only inside caches and never iterated to produce output |
| **DT-2** Stable serialisation | `serde_json` compact writer over structs (fixed field order); no `serde_json::Value` maps except `Custom.data` (normalised via sorted re-serialisation) |
| **DT-3** No ambient inputs | No timestamps, hostnames, absolute paths, env vars, locale, or thread counts in output. Only `scopic` version + inputs |
| **DT-4** Parallel collection | `rayon` results collected then **sorted** by a stable key before use |
| **DT-5** Text normalisation | LF line endings; NFC for paths and ids; UTF-8 without BOM |
| **DT-6** Fixed runtimes | Embedded runtime bytes are pinned (SHA-256 verified at build time of `scopic`) |
| **DT-7** External tools | `dot`/`d2` outputs keyed by tool version; their use is opt-in and flagged in the report as a "non-hermetic input" |
| **DT-8** Verification | CI builds every fixture twice (different temp dirs, shuffled directory enumeration via a test `MapFileSystem` shim, `RAYON_NUM_THREADS=1` vs `=8`) on Linux, macOS and Windows and compares bytes |

> **DT-8 as built (v1.5, M7):** `crates/scopic-testkit/tests/determinism.rs`. Each fixture map and the showcase are copied into two temporary directories and built once from each: plain `DiskMapFs` with a 1-thread rayon pool, and a `ShuffledFs` shim (reversed, rotated enumeration) with an 8-thread pool (`ThreadPool::install`, same effect as `RAYON_NUM_THREADS`, without process-global state). Both the static folder and the single file must match byte for byte. It runs inside `cargo test`, so in the `test` job: Linux and Windows on every PR, plus macOS after merge to `main` (instead of a separate nightly `determinism` job, §17.3). **Found on first run:** a duplicate Port id (`SCOP-I201`) kept whichever file the `MapFileSystem` listed first, so the output followed the enumeration order. The engine now sorts and de-duplicates the listing itself (DT-1); the first path in sorted order keeps the id.

### 11.9 Isolation of `{embed}` & CSP (H-16, NFR-11)

**Embed iframe:**

```html
<iframe sandbox="allow-scripts[ allow-popups][ allow-downloads]"
        srcdoc="…escaped HTML…"
        referrerpolicy="no-referrer" loading="lazy" title="{caption or 'Embedded content'}"></iframe>
```

- **Never** `allow-same-origin` → the iframe has an **opaque origin**: no access to the shell DOM, storage or the parent's blob URLs. The bundler and Renderer have no code path that can emit it (enforced by the `SandboxTokenIR` enum).
- An injected `<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; font-src data:">` is prepended to the `srcdoc` head, which blocks network access from embeds (NFR-9).
- Resizing: the embed may `postMessage({scopic:"resize", height})`. The shell accepts only messages whose `source === iframe.contentWindow` and clamps height to 100–4000 px.

**Bundle CSP (meta tag):**

```text
default-src 'none';
script-src 'sha256-<shell.js>' blob:;          ← hash computed at build (deterministic)
style-src 'unsafe-inline' blob:;               ← KaTeX/Plotly inject styles
img-src 'self' data: blob:;
font-src 'self' data: blob:;
frame-src 'self' blob: about:;                 ← srcdoc iframes
connect-src 'none';                            ← no network (static); dev server uses its own CSP with ws://127.0.0.1
base-uri 'none'; form-action 'none'; object-src 'none'
```

- The static folder variant uses `script-src 'self' blob:` (shell loaded from a file).

**v1.4 — what M6c found in Chrome, and the rules that replace the assumptions above:**

| Assumed (v1.3) | Observed | Rule (v1.4) |
| --- | --- | --- |
| The embed's own CSP meta governs its scripts | An `srcdoc` (also `blob:`/`data:`) iframe **inherits the page's policy**; both policies apply. With `script-src 'sha256-<shell>' blob:` every inline embed script was blocked | The compiler stores each embed with HTML-parser newline normalisation (CRLF/CR → LF), so the SHA-256 of each inline `<script>` equals the browser's. Bundles add those `'sha256-…'` sources to `script-src`. Inline event-handler attributes (`onclick=`) cannot be allowed without `'unsafe-hashes'` → `SCOP-B610` warning (use `addEventListener`) |
| `window.__SCOPIC_BUNDLE__ = {…}` inline script | It would need its own hash (MBs hashed) and is executable data | The payload is inert `<script type="application/json" id="scopic-bundle">`; the shell is the **only** executable inline script |
| Runtimes as inert `text/plain`, executed via `textContent` | Blocked by `script-src` without `'unsafe-inline'`; escaping every `</` broke Mermaid's `/</gu` | Every runtime (KaTeX included) is base64 `application/octet-stream`, run as a `blob:` script. The inline shell escapes only `</script` |
| Static folder `connect-src 'none'` | The folder still `fetch`es manifest/shards/plot JSON until JSONP (M7) | Folder: `connect-src 'self'`; single file: `connect-src 'none'` (JSON assets are decoded from `data:` in place) |
| Dev server "its own CSP" (unspecified) | Embeds edited live change their hashes on every save | Dev: HTTP header, `script-src 'self' 'unsafe-inline' blob:`, `connect-src 'self'` (WebSocket); still no other network |

Verified in Chrome for all three transports: KaTeX, Mermaid, Plotly, Vega-Lite and an embed run with **no CSP violations**; the embed has `origin null`, cannot reach `parent.document` or `localStorage`, and its `fetch` is refused.

**v1.5 — M7 closes the folder row above:**

| Assumed (v1.4) | Observed (M7) | Rule (v1.5) |
| --- | --- | --- |
| Folder: `connect-src 'self'` until JSONP | With JSONP shards (§11.2) the folder makes no request but `<script>`/`<link>`/`<img>` loads. Chrome on `file://` runs `'self'` scripts injected this way | Folder: `connect-src 'none'`, same as the single file. Only the dev server keeps `connect-src 'self'` (WebSocket, `fetch` fallback) |
| Only plot JSON needs a JSONP twin (§11.2) | The shell also reads embed HTML (`srcdoc`) and diagram SVG (portal binding) as text | Every `application/json`, `text/html` and `image/svg+xml` asset is written twice: `assets/<h>.<ext>` and `assets/<h>.js` (`__scop.asset("<h>", "<text>")`) |

Verified in Chrome from `file:///…/index.html`: KaTeX, Mermaid, Plotly, Vega-Lite, the embed and the diagram-portal round trip work, with no console error. Firefox and WebKit on `file://` are not yet checked (the `e2e` job, §17.3, is not built).
- Vega runs with the CSP-safe expression interpreter. Plotly and KaTeX need no `eval`.

---

## 12. Frontend Shell, Navigation State & Motion Engine

### 12.1 Shell Architecture (zero-framework TypeScript)

| Module | Responsibility |
| --- | --- |
| `core/store.ts` | Single state container; `dispatch(event)` → pure reducer → state + effects |
| `core/nav-reducer.ts` | Navigation state machine (§12.3) — **pure**, fully unit-tested |
| `core/classify.ts` | Transition classification (§12.4) — pure |
| `core/router.ts` | Hash URL ⇄ state (§12.7); `history.pushState` integration |
| `loader/*` | Transport adapters: `dev-ws`, `static-jsonp`, `single-file` — common `ShardSource` interface |
| `view/render.ts`, `view/reconcile.ts` | IR → DOM; keyed reconciliation by `BlockId` (§12.11) |
| `motion/*` | Zoom (FLIP), teleport, crossfade, budget/degradation |
| `a11y/*` | Live region, focus management, key bindings |
| `trail/*` | Trail mode, presenter affordances |
| `runtimes/*` | Lazy KaTeX/Plotly/Vega/Mermaid activation |

**Shell size budget:** `shell.js` ≤ 60 KiB minified, `shell.css` ≤ 16 KiB (CI gate). No runtime dependencies.

```ts
// web/src/loader/loader.ts — specification
export interface ShardSource {
  manifest(): Promise<MapIR>;
  port(id: PortId, hash: Hash128): Promise<PortIR>;
  asset(ref: AssetRefIR): Promise<AssetHandle>;            // { url: string (blob:/relative), json?: unknown }
  runtime(kind: RuntimeKindIR): Promise<void>;             // idempotent
  subscribe?(ports: PortId[]): void;                       // dev only
  onUpdate?(cb: (u: LiveUpdate) => void): void;            // dev only
  send?(msg: ClientMsg): void;                             // dev only (ack, open-in-editor)
}
```

### 12.2 Layer Model (DOM)

```text
#scop-root
├── header  (breadcrumb nav, map title, drift indicator, trail controls, search[v1])
├── main.scop-stage                (position: relative; overflow: hidden; contains layers)
│   ├── section.scop-layer[data-port=…][data-active]   ← current Port view (own scroll container)
│   └── section.scop-layer[data-port=…]                ← incoming/outgoing during a transition only
├── aside.scop-related             (cross-links "Related" panel; collapsible)
└── div[aria-live=polite].sr-only  (announcer)
```

Each Port renders into its **own scroll container** (layer). During a transition, exactly two layers exist; at rest, exactly one.

### 12.3 Navigation State Machine (H-10) — answers Blueprint Q9

```ts
// web/src/core/nav-reducer.ts — specification
export interface NavState {
  current: PortId;                                  // CONTAINMENT POSITION (ancestors derived from manifest)
  scroll: ReadonlyMap<PortId, ScrollMemo>;          // per-Port remembered position
  history: { entries: HistoryEntry[]; index: number };   // HISTORY STACK (browser-like, bounded 200)
  trail: TrailCursor | null;                        // TRAIL CURSOR
  focus: FocusIR | null;                            // pending focus target for current Port
  phase: Idle | Transitioning;
}
export interface ScrollMemo { anchorBlock: BlockId | null; offset: number }   // block-relative (§12.11)
export interface HistoryEntry { id: number; port: PortId; via: TransitionKind; focus: FocusIR | null }
export interface TrailCursor { trailId: string; step: number; detoured: boolean }
export type Idle = { kind: "idle" };
export type Transitioning = { kind: "transitioning"; from: PortId; to: PortId; transition: TransitionKind; startedAt: number };

export type TransitionKind =
  | { kind: "zoom-in"; via: PortId /* branch card: child of `from` on path */ ; levels: number }
  | { kind: "zoom-out"; via: PortId /* branch card in `to` */; levels: number }
  | { kind: "teleport"; direction: 1 | -1; linkType: LinkTypeIR | null }
  | { kind: "crossfade" }            // reduced motion or degradation
  | { kind: "none" };                // initial load, same-port focus

export type NavEvent =
  | { type: "ZOOM_IN"; target: PortId }                 // portal card activation (Child)
  | { type: "UP" }                                      // canonical parent
  | { type: "ROOT" }
  | { type: "TELEPORT"; target: PortId; linkType: LinkTypeIR | null; focus?: FocusIR }
  | { type: "BACK" } | { type: "FORWARD" }
  | { type: "POPSTATE"; entryId: number }
  | { type: "DEEP_LINK"; port: PortId; focus: FocusIR | null; trail: TrailCursor | null }
  | { type: "TRAIL_START"; trailId: string; step?: number }
  | { type: "TRAIL_NEXT" } | { type: "TRAIL_PREV" } | { type: "TRAIL_RETURN" } | { type: "TRAIL_EXIT" }
  | { type: "MAP_UPDATED"; manifest: MapIR; removed: PortId[] }
  | { type: "TRANSITION_END" };

export interface NavEffect {
  transition: TransitionKind;
  pushHistory: boolean; replaceUrl: boolean;
  announce: string | null;
  load: PortId[];                                     // shards to ensure loaded before transition
}
export function reduce(s: NavState, e: NavEvent, m: MapIndex, prefs: MotionPrefs): [NavState, NavEffect];
```

**Transition table (normative):**

| Event | Precondition | New `current` | Transition | History | Trail cursor |
| --- | --- | --- | --- | --- | --- |
| `ZOOM_IN(t)` | `parent(t) == current` | `t` | zoom-in (levels 1) | push | `detoured = (t ≠ step.port)` |
| `ZOOM_IN(t)` | otherwise (stale card) | — | treated as `TELEPORT(t)` | push | as above |
| `UP` | `current ≠ root` | `parent(current)` | zoom-out (via = current) | push | recompute `detoured` |
| `UP` | at root | — | none (bump animation ≤ 120 ms, reduced: none) | — | — |
| `ROOT` | — | root | zoom-out (via = branch card) | push | recompute |
| `TELEPORT(t)` | — | `t` | **teleport** (always; MG-5) | push | recompute |
| `BACK` | `index > 0` | `entries[index-1].port` | **inverse** of `entries[index].via` | index-- (no push) | recompute |
| `FORWARD` | `index < len-1` | `entries[index+1].port` | `entries[index+1].via` | index++ | recompute |
| `TRAIL_NEXT/PREV` | trail active | `steps[k±1].port` | `classify(current, target)` (§12.4) | push | `step = k±1`, `detoured = false` |
| `TRAIL_RETURN` | `detoured` | `steps[k].port` | teleport | push | `detoured = false` |
| `TRAIL_START` | — | `steps[s].port` | classify | push | new cursor |
| `TRAIL_EXIT` | — | unchanged | none | replace URL | `null` |
| `MAP_UPDATED` | — | unchanged, or nearest surviving ancestor if `current` was removed (via old manifest's parent chain; aliases followed first) | none | replace | steps re-validated; invalid → exit trail + announce |
| any nav event | `phase = transitioning` | — | **finish current transition instantly**, then apply (MG-1) | — | — |

**Up vs Back (blueprint §9.3):** `UP` uses the manifest's `parent` and never inspects history. `BACK` uses history and never inspects the tree. After a teleport, `BACK` returns to the origin, while `UP` goes to the target's canonical parent.

### 12.4 Transition Classification (H-09, MG-4, MG-5)

```ts
// web/src/core/classify.ts
export function classify(from: PortId, to: PortId, m: MapIndex): TransitionKind {
  if (from === to) return { kind: "none" };
  if (m.isAncestor(from, to))  return { kind: "zoom-in",  via: m.childOnPath(from, to), levels: m.depth(to) - m.depth(from) };
  if (m.isAncestor(to, from))  return { kind: "zoom-out", via: m.childOnPath(to, from), levels: m.depth(from) - m.depth(to) };
  return { kind: "teleport", direction: m.preorder(to) > m.preorder(from) ? 1 : -1, linkType: null };
}
```

- `classify` is used **only** for relation-driven moves (Trail steps, Back/Forward fallbacks, deep links with history). **User link activation** (`{port}`, `{eq}` to another Port, teleport cards, Related panel) dispatches `TELEPORT` directly, so a cross-link never zooms even when the target is a descendant (MG-5).
- `MapIndex` precomputes `preorder`, `depth`, Euler-tour `in/out` indices for O(1) `isAncestor`, and `childOnPath` via the parent chain (O(depth)).

### 12.5 Computed Layout (D-08)

- A Port view is a **document column** (max-width 72ch for prose; code and plot blocks may extend to 100ch).
- `PortalGrid` renders cards in a responsive CSS grid: `primary` spans 2 columns, `normal` 1, `minor` is a compact row. `group` labels create sub-headings inside auto sections.
- Teleport cards: dashed border, `↗` glyph, link-type label, and a distinct `aria-describedby` text ("Related, opens elsewhere in the map").
- No author-controlled coordinates exist anywhere in the data model.

### 12.6 Motion Engine

#### 12.6.1 Technology Choice

**Web Animations API (WAAPI) FLIP on two layer elements**, not the View Transitions API: WAAPI gives explicit `finish()` / `cancel()` control for interruptibility (MG-1), per-frame timing for degradation (MG-7), and identical behaviour in all evergreen browsers. Only `transform` and `opacity` are animated (compositor-only).

#### 12.6.2 Zoom-In Mathematics

Let the viewport (stage) be `W × H`, and let the branch card's rect in the **current** layer (stage coordinates) be `c = (x, y, w, h)` with centre `(cx, cy)`.

```text
s  = max(W / w, H / h)                      # cover scale: card grows to fill the stage
k  = 1 / s                                  # child's initial scale: fits inside the card
Parent layer P (origin 0 0):
  from: transform = none                     opacity 1
  to:   transform = translate(tx, ty) scale(s),  tx = W/2 − s·cx,  ty = H/2 − s·cy
        opacity keyframes: 1 @0.00 → 1 @0.35 → 0 @1.00
Child layer C (origin 0 0, laid out at identity, filling the stage, scrollTop per focus or 0):
  from: transform = translate(cx − k·W/2, cy − k·H/2) scale(k)
        opacity keyframes: 0 @0.00 → 1 @0.60 → 1 @1.00
  to:   transform = none
```

**Continuity proof (why both layers stay locked):** with the same easing parameter `t`, the card centre on P is `cx + t·(W/2 − cx)`, and the centre of C is `(1−t)·cx + t·W/2`, so they are identical. The card's size on P is `w·(1 + t(s−1))` and the size of C is `W·((1−t)k + t)`. On the dominant axis (`s = W/w` or `s = H/h`) these coincide. The child therefore *emerges exactly from the card*.

#### 12.6.3 Zoom-Out Mathematics

1. Render the parent layer **hidden** (`visibility: hidden`), restore its `ScrollMemo`; if the branch card is not fully visible, adjust the parent's scroll so the card is centred (clamped to the scroll range); then measure `c`.
2. Play the exact reverse keyframes: C goes identity → `translate(cx − kW/2, cy − kH/2) scale(k)` with opacity 1 → 0; P goes `translate(tx,ty) scale(s)` → identity with opacity 0 → 1.
3. **Multi-level** (`levels > 1`, e.g. `ROOT`): a single motion using the branch card in the target (`via`). Intermediate levels are not animated, and the breadcrumb collapses in one step.

#### 12.6.2a Zoom From a Diagram Node (D-12, added in v1.2)

- The mathematics of §12.6.2–§12.6.3 are unchanged. Only the source rect changes: `c` is the **node's** bounding box in stage coordinates (`getBoundingClientRect` of the rendered node group), instead of the card's rect. Nodes are small, so `s` is larger; the ≤ 300 ms clamp (§12.6.4) still applies, and MG-7 degradation may fall back to a crossfade.
- **Zoom-out** needs the node rect in the parent. The parent's diagram is therefore hydrated **before** measuring (an exception to deferred hydration, §12.6.8, for this one block only). If hydration fails or takes longer than one frame budget, `c` falls back to the portal-list entry, then to the diagram block's rect; the motion always runs.
- The branch element recorded in navigation state (`via`) is `(block, node)` for diagram portals, so Back, Up and multi-level zoom-out return to the same node.
- Focus after zoom-out returns to the node (or its portal-list entry when the node is unmatched).

#### 12.6.4 Timing (MG-1, NFR-3)

| Transition | Duration | Easing |
| --- | --- | --- |
| Zoom in/out | `d = clamp(200 + 25·log2(s), 200, 300)` ms | `cubic-bezier(0.2, 0, 0, 1)` |
| Teleport | 180 ms | `cubic-bezier(0.3, 0, 0, 1)` |
| Crossfade (reduced/degraded) | 120 ms | linear |
| Root "bump" | 120 ms | ease-out |

#### 12.6.5 Teleport (MG-5)

- Outgoing layer: `translateX(0) → translateX(−32px·dir)`, opacity 1 → 0. Incoming: `translateX(32px·dir) → 0`, opacity 0 → 1. No scaling, ever.
- The breadcrumb animates the **changed segments** (old path segments fade out, new ones fade in) and briefly shows a "↗ via *link type*" chip, so the user sees that they jumped rather than descended.

#### 12.6.6 Interruptibility (MG-1)

```ts
// web/src/motion/engine.ts — contract
export interface MotionEngine {
  run(t: TransitionKind, out: HTMLElement | null, inn: HTMLElement, rect: DOMRectReadOnly | null): Promise<void>;
  /** Instantly jump all running animations to their end state and settle the DOM. */
  settle(): void;
  readonly busy: boolean;
}
```

- Any navigation event while `busy` calls `settle()` **synchronously** (`animation.finish()` on all, remove the outgoing layer, apply `TRANSITION_END`), then processes the new event. Rapid repeated keys therefore never queue up long animations, and every transition starts from a settled DOM.
- Wheel/pinch zoom-out gesture: a cumulative `deltaY < −120` within 250 ms (or `ctrlKey` pinch `deltaY < −40`) triggers `UP` once, with a 300 ms gesture cool-down.

> **v1.17 (2026-12-24):**
>
> | Assumed | Observed | Rule now |
> |---|---|---|
> | Every Web Animation resolves `finished` | On an iPhone (Chrome, i.e. WebKit) the live demo zoomed in once; after that, Up and further zoom-ins did nothing. Not reproduced in Chromium with phone emulation, nor in desktop WebKit (`@cross`) | `run()` arms a guard of the longest planned animation + 250 ms (`SETTLE_GRACE_MS`); if the transition is still pending then, it calls `settle()` and logs `ScOpic: transition did not report its end`. If `animate()` throws, the transition completes at once without animation. Either way the shell keeps answering input |

#### 12.6.7 Reduced Motion (MG-2)

- `matchMedia("(prefers-reduced-motion: reduce)")` is observed live. When true, **every** transition maps to `crossfade` (no transform), and focus pulses become static outlines.
- A shell setting "Motion: system / reduced / full" is persisted in `localStorage` inside `try/catch` (ephemeral if storage is unavailable).

#### 12.6.8 No Reading Delay (MG-6)

- Before the transition starts, the target shard is loaded and **text blocks are rendered**. Heavy blocks (plot, embed, mermaid diagram, KaTeX display blocks beyond the first viewport) render as **sized placeholders** (height from IR) and are hydrated after `TRANSITION_END` (and by IntersectionObserver).
- When the transition ends, the target text is fully laid out and readable; no extra fade or delay follows.
- If the shard is not yet loaded (cold single-file parse, or dev network latency), the transition waits **at most 150 ms**, then proceeds with a skeleton that is filled in place.

#### 12.6.9 Smoothness Budget & Degradation (MG-7)

| Signal | Threshold | Action |
| --- | --- | --- |
| DOM size of either layer | > 4,000 elements | That transition uses crossfade |
| Frame pacing (rAF deltas during the last 2 zooms) | > 3 frames over 32 ms in a single transition | Session switches to crossfade; `console.info` notice |
| `navigator.hardwareConcurrency ≤ 2` and `deviceMemory ≤ 2` | — | Start in crossfade mode |

- `will-change: transform, opacity` is set only for the duration of a transition. Layers use `contain: layout paint` and `content-visibility: auto` on off-screen blocks.

> **v1.18 (2026-12-24):**
>
> | Assumed | Observed | Rule now |
> |---|---|---|
> | A frame over 32 ms is jank; one janky zoom switches the session to crossfade | On an iPhone (Chrome, i.e. WebKit) only the first transition after a load animated; every later zoom-in and zoom-out changed Port with no visible motion until reload. (The v1.17 note described this as "did nothing"; the owner clarified that the Port did change.) iOS paces rAF at 30 Hz in Low Power Mode, so every frame is ~33 ms, and the first frame of a transition also carries the layout of the new layer. Both trip the v1.4 rule on the first zoom, and the 120 ms crossfade that follows reads as no animation | `slowFrames` skips the first delta and counts a frame as slow only when it is over 32 ms **and** over twice the transition's median frame. The session degrades after `JANKY_ZOOMS` = 2 janky zooms in a row (as the table above already said: "the last 2 zooms"); a smooth zoom resets the count. Device check: pending, after the Pages deploy |

### 12.7 Deep-Link Routing

```text
#/<port-id>[?trail=<trail-id>&step=<n>][&focus=<kind>:<value>]
examples:
  #/galerkin-assembly
  #/theory?focus=eq:eq-momentum
  #/index?trail=group-meeting&step=0
```

- **Hash routing** works identically on `file://`, static hosting and the dev server.
- Unknown id → alias lookup → `replaceState` to the canonical id; still unknown → root + toast "Port not found".
- Each navigation `pushState({ scop: entryId })`. `popstate` → `POPSTATE(entryId)` → reducer maps it to `BACK`/`FORWARD` by comparing with `history.index`; if the entry is not in the internal history (e.g. after a reload), it falls back to `classify` (from the current Port).
- Initial load: `DEEP_LINK` with transition `none`. The history is seeded with **ancestor entries** (root → … → target) via `replaceState` + `pushState`, so that the first `BACK` behaves intuitively.

### 12.8 Keyboard Map (MG-3)

| Key | Action |
| --- | --- |
| `Tab` / `Shift+Tab` | Move focus among cards, links, controls (visible focus ring) |
| `Enter` / `Space` on a card | Zoom in (child) / teleport (teleport card) |
| `Backspace` or `U` | Up (canonical parent) |
| `Alt+←` / `Alt+→` (and the browser's own back/forward) | Back / Forward (history) |
| `Home` | Root |
| `→` / `←` / `PageDown` / `PageUp` (Trail mode) | Trail next / previous |
| `T` | Return to Trail |
| `Esc` | Exit Trail mode / close popovers |
| `F` | Full-screen (presentation) |
| `/` | Search (v1.0) |
| `?` | Shortcut help dialog |

- Keys are ignored when focus is inside an input, `contenteditable` or an iframe.

**v1.7 — as built in M9a:**

| Assumed (v1.6) | Observed / decided (M9a) | Rule (v1.7) |
| --- | --- | --- |
| Full key table | Trails (`→`/`←`/`PageDown`/`PageUp`, `T`) and search (`/`) do not exist yet | Those keys arrive with their features. `?` opens a modal `<dialog>` (also from a `?` button in the top bar) listing only the keys that work; while it is open, shell keys are ignored; `Esc` closes it natively and focus returns to where it was. `F` toggles `requestFullscreen` (silently ignored where refused) |
| Motion setting in `localStorage` (§12.6.7) | — | The help dialog holds it (system / reduced / full), key `scopic.motion`, in `try/catch`. The shell sets `data-motion="reduced|full"` on its root from the effective value (system preference observed live), and every CSS motion rule keys off that attribute instead of the media query, so "full" also re-enables card motion |
| "Content updated." debounced (§12.9) | — | At most one per 5 s, after an in-place update |
| — | axe-core 4.14 on the showcase (5 Ports, `wcag2a`, `wcag2aa`, `best-practice`): Mermaid sets `role="img"` on its SVG without a name (svg-img-alt, serious) and, with diagram portals, around focusable nodes (nested-interactive, serious); code line numbers had 2.3:1 contrast (serious); the live region and teleport description sat outside landmarks (region, moderate) | The diagram host carries role and name; its SVG becomes `aria-hidden` (no portals) or `role="presentation"` (portals). Line numbers `#6b645e` (≥ 5.3:1 on code and emphasis backgrounds). Live region and description move into the banner landmark. Remaining: one *minor* `empty-table-header` from author content |
| Print stylesheet | — | `@media print`: no chrome, toasts or dialog; only the active layer, full length, no transforms; `break-inside: avoid` for code, figures, tables and cards; external URLs printed after links. Plots and diagrams not yet scrolled into view print their fallback (source and portal list) |

### 12.9 Screen-Reader Announcements (MG-8)

| Transition | Announcement (polite live region) |
| --- | --- |
| Zoom in | "Entered *{title}*, inside *{parent title}*. {n} sections." |
| Zoom out | "Went up to *{title}*." |
| Teleport | "Jumped to *{title}* — related ({link type}). Inside *{parent title}*." |
| Back | "Back to *{title}*." |
| Trail step | "Step {k} of {n}: *{title}*." |
| Live update (dev) | "Content updated." (debounced to one per 5 s) |

- After each transition, focus moves to the Port's `<h1 tabindex="-1">` (or to the focus target). The breadcrumb is a `<nav aria-label="Breadcrumb">` with `aria-current="page"`. Cards are real `<a href="#/id">` elements, so assistive tech and middle-click work.

### 12.10 Rendering Large Maps (NFR-5)

- The manifest is indexed once into `MapIndex` (O(n)). The breadcrumb, cards and Related panel use only manifest data, so no shard is loaded for card rendering.
- Shard memory: an LRU of 64 parsed `PortIR`s (the current Port and the trail are pinned).

### 12.11 In-Place Live Update (G-4) — no zoom or scroll reset

Algorithm on `MapUpdated` + `PortUpdated(current)`:

1. **Capture** the scroll anchor: the first block element whose bottom is below the viewport top; record `(BlockId, offsetWithinViewport)`.
2. **Reconcile** blocks by `BlockId`: keep DOM nodes for unchanged ids (including hydrated plots and iframes, which are **not** re-created); insert, remove and reorder the rest. Inline-level changes replace the whole block (blocks are small).
3. **Restore** the scroll: if the anchor block survives, set `scrollTop` so it sits at the same offset; otherwise use the nearest preceding surviving block; otherwise keep `scrollTop` clamped.
4. **Update chrome** (breadcrumb, titles, drift badges, Related panel) from the new manifest **without any transition**.
5. **Removed current Port** → reducer `MAP_UPDATED` moves to the nearest surviving ancestor with transition `none` and an announcement.
6. **Focus preservation:** if the focused element was inside a surviving block, focus stays; otherwise focus moves to the nearest surviving block heading.

### 12.12 Inline Diagnostics Display (G-5)

- In dev, `Error` blocks and `Unresolved` inlines render as red/amber callouts with message, code, `file:line`, and an "Open in editor" button.
- In bundles, errors only appear with `--keep-going`. Drift badges appear if `show_drift = true` (honest about staleness).
- The header shows a compact counter (❌ broken, ⚠ changed) that links to a diagnostics overlay listing everything, grouped by Port.

---

## 13. CLI Specification

### 13.1 Commands & Flags (v0.x)

```text
scopic [GLOBAL] <COMMAND>

GLOBAL
  --map <DIR>            Map dir (default: search upward from CWD for .scopic/scop.toml)
  --repo <DIR>           Target root override (external maps; R-M3)
  --color <auto|always|never>
  -q, --quiet / -v, --verbose (repeatable)

COMMANDS
  init                   Generate scaffold map (.scopic/ in the current repo)
    --external <DIR>     Create an external map in <DIR> for --repo (pins revision)
    --update             Add scaffold Ports for new module roots only (G-6)
    --force-root <ID>    Root id (default "index")
  serve                  Live preview
    --host <ADDR>        Default 127.0.0.1 (non-loopback prints a security warning)
    --port <N>           Default 4747 (0 = auto)
    --no-open
  build                  Export Bundle
    --single-file
    --out <DIR>          Default <map dir>/dist
    --keep-going         Render errors as placeholders
    --allow-errors       Exit 0 even with errors (implies --keep-going)
    --report <human|json>
    --rev <REV>          [experimental] build at a git revision (H-01)
  check                  Validate map; drift detection
    --format <human|json|github>   github = ::error/::warning workflow annotations
    --deny warnings
    --baseline           Add unbaselined anchors to scop.lock
    --ack <KEY|PORT>...  Acknowledge changed/moved anchors
    --ack-all
    --fix-moved          Rewrite moved anchor targets in Port files + lock
    --fix-ids            Write implicit ids into frontmatter
    --repin              Update [target].revision (external maps)
    --rev <REV>          [experimental]
  version                Print scopic version, git sha, IR version, embedded runtime versions
```

### 13.2 Output Formats

- **human:** `miette` graphical diagnostics with source snippets (map files and target files).
- **json:** a single JSON document `{ "scopic": "<ver>", "ir_version": "1.0.0", "diagnostics": [DiagnosticIR…], "drift": DriftSummaryIR, "ok": bool }`.
- **github:** `::error file=<path>,line=<l>,col=<c>,title=<code>::<message>` per diagnostic.

### 13.3 Exit Codes

| Code | Meaning |
| --- | --- |
| 0 | Success (warnings allowed unless `--deny warnings`) |
| 1 | Diagnostics of severity Error (or warnings with `--deny warnings`) |
| 2 | Usage or configuration error (fatal `SCOP-C*`) |
| 3 | Internal error (panic caught, `SCOP-X*`) |

---

## 14. Security Model — answers Blueprint Q14

### 14.1 Principles

| ID | Principle |
| --- | --- |
| **S-1** | **No network.** The engine never opens network connections. The dev server only listens. Bundles have `connect-src 'none'`. No telemetry (NFR-10). |
| **S-2** | **Read-only target** (AP-6, R-E1). |
| **S-3** | **Least capability for content.** Authored Markdown cannot execute script. Only `{embed}` can, and only inside an opaque-origin sandbox. |
| **S-4** | **Explicit writes only.** The only writes are `scop.lock` (serve auto-baseline; check flags), `scop.toml` (`--repin`), Port files (`--fix-ids`, `--fix-moved`), and build output. |

### 14.2 Dev Server Hardening

| Threat | Mitigation |
| --- | --- |
| Remote access | Bind `127.0.0.1` by default; `--host 0.0.0.0` requires the explicit flag and prints a warning |
| DNS rebinding | Reject requests whose `Host` is not `localhost`, `127.0.0.1`, `[::1]` or the explicitly bound host (HTTP 421) |
| Cross-site WS (CSWSH) | WS upgrade requires `Origin` = the server's own origin **and** the per-run session token embedded in the served page |
| Path traversal | No path-based file serving. All content is served by content hash or Port id lookup |
| Arbitrary file open | `OpenInEditor` accepts only `RelPath`s that resolve inside the map dir or target root, and only existing files |

> **v1.13 — §14.2 as built:**
>
> | Assumed (v1.12) | Observed (pre-release review) | Rule (v1.13) |
> | --- | --- | --- |
> | `Host` and `Origin` checks in place | The server checked only the session token, and the served page contains that token: a page that rebinds its own name to 127.0.0.1 could read the page, then open the `WebSocket` (read anchored code, send `Ack`, open the editor) | Every route answers 421 unless `Host` is `localhost`, `127.0.0.1` or `[::1]` (any port). A `WebSocket` upgrade with an `Origin` must come from `http://` one of those; an upgrade without `Origin` is not from a web page and is accepted with the session token. `--host` is not implemented, so there is no non-loopback bound host |

### 14.3 Process Execution

- The editor command and the opt-in diagram tools (`dot`, `d2`) are spawned with `std::process::Command` and an argument vector (template split by `shell-words`). **No shell interpretation** happens.
- Diagram tools receive input via stdin, with a 10 s timeout and a 10 MiB output cap.

### 14.4 Content Sanitisation & Isolation

| Content | Treatment |
| --- | --- |
| Raw HTML in Markdown | `ammonia` (default allowlist; or `allow_raw_html` → only script/handler/`javascript:` stripping) |
| SVG (figures, diagrams) | `ammonia` with SVG allowlist: no `<script>`, `<foreignObject>`, event handlers, or external `href`s |
| Links | Only `http`, `https`, `mailto` and internal `#/` routes. `rel="noopener noreferrer"` on external links |
| `{embed}` | `sandbox="allow-scripts …"`; **never** `allow-same-origin`, `allow-top-navigation`, `allow-forms`; inner CSP blocks network; postMessage validated by `source` |
| Mermaid | `securityLevel: "strict"` (no HTML labels, no click callbacks). Diagram Portals (D-12) do **not** relax this: the shell adds its own listeners to rendered nodes after render, and `click` lines are stripped at compile time (`SCOP-T312`) |
| Plot JSON | Data only; Vega in interpreter mode (no `Function`/`eval`) |
| Bibliography | Rendered to `InlineIR` (no raw HTML from `.bib`) |

### 14.5 Supply Chain

- `cargo-deny`: licence allowlist (MIT, Apache-2.0, BSD-2/3, ISC, Zlib, Unicode-3.0, MPL-2.0 for build-only tools), RustSec advisories, bans (`serde_yaml`, `serde_yml`, duplicate major versions flagged), and sources limited to crates.io.
- Vendored runtimes are pinned by SHA-256 in `runtimes.toml` and verified by `build.rs`.
- Release artifacts carry SHA256SUMS and GitHub build-provenance attestations. npm publishes with `--provenance`. PyPI uses Trusted Publishing.

---

## 15. Diagnostics Catalogue

| Code | Severity | Meaning |
| --- | --- | --- |
| **C001** | error | Invalid value in `scop.toml` |
| **C002** | fatal | Unsupported/missing `format_version` |
| **C003** | warning | Unknown key/table in `scop.toml` |
| **C004** | fatal | Target root not found |
| **C005** | fatal | Config path escapes its base |
| **C006** | hint | Reserved directory present (`overlays/`) |
| **P100** | error | Invalid UTF-8 in Port file |
| **P101** | error | Invalid frontmatter |
| **P102** | error | Unknown directive |
| **P103** | warning | Unknown directive option |
| **P104** | error | Missing required directive argument |
| **P105** | warning | Unsupported MyST construct (raw fallback) |
| **P106** | info | Raw HTML sanitised |
| **P107** | error | Disallowed/escaping path |
| **P108** | warning | Unknown frontmatter key |
| **P109** | warning | Duplicate directive option |
| **P110** | hint | Long portal teaser |
| **P111** | warning | Unexpected directive body |
| **P112** | hint | `\label{}` inside TeX stripped |
| **I201** | error | Duplicate Port id |
| **I202** | error | Invalid Port id |
| **I203** | hint | Implicit id (pin it) |
| **I204** | error | Alias collides with id/alias |
| **I205** | hint | Reference via alias |
| **T301** | fatal | Root Port missing |
| **T302** | warning | Root declares `parent:` (ignored) |
| **T303** | error | Containment cycle |
| **T304** | error | Orphan Port |
| **T305** | error | Ambiguous canonical parent |
| **T306** | hint | Portal to non-child → teleport card |
| **T307** | hint | Child without portal → auto card |
| **T308** | error | `parent:` references unknown Port |
| **T309** | error | Diagram portal: node not found in the diagram, or node listed twice (D-12) |
| **T310** | error | Diagram portal: unknown Port id (D-12) |
| **T311** | warning | Diagram portals on a Mermaid diagram kind without node mapping; only the portal list works (D-12) |
| **T312** | hint | Mermaid `click`/`href` line stripped; use `:portals:` (D-12) |
| **R401** | error | Unknown Port reference |
| **R402** | error | Unknown label |
| **R403** | error | Duplicate label |
| **R404** | error | Unknown citation key |
| **R405** | warning | Unresolved `{sym}` |
| **R406** | error | Bibliography parse error |
| **R407** | error | Trail step references unknown Port |
| **R408** | warning | Trail focus unresolved |
| **R409** | warning | Federated reference not supported yet |
| **R410** | hint | Self-link dropped |
| **A501** | error | Anchor Broken |
| **A502** | warning | Anchor Changed |
| **A503** | info | Anchor Moved |
| **A504** | warning* | Anchor unbaselined (*per `[drift].unbaselined`) |
| **A505** | error | Ambiguous symbol path |
| **A506** | error | Symbol anchor in unsupported language |
| **A507** | warning | File skipped (binary/too large) |
| **A508** | error | Multiple body-hash matches (Broken with candidates) |
| **A509** | error | Region out of bounds |
| **A510** | warning | Source parse errors near anchor (degraded) |
| **A511** | error | Duplicate anchor name in Port |
| **A512** | hint | Positional `~N` disambiguator |
| **A513** | info | Normaliser version upgrade |
| **A514** | warning | Parse timeout; region fallback |
| **A515** | warning | Path case mismatch |
| **B601** | warning | Single-file size over warn budget |
| **B602** | error | Single-file size over max budget |
| **B603** | warning | Port shard over budget |
| **B604** | warning | External diagram tool unavailable |
| **B605** | info | Third-party licence notice (external map) |
| **B606** | warning* | Target revision ≠ pin (*per `pin_policy`) |
| **B607** | error | Plot file too large/invalid |
| **B608** | warning | Embed references external resources |
| **B609** | warning | Target remote ≠ recorded remote |
| **B610** | warning | Embed uses inline event-handler attributes, which the Bundle CSP blocks (v1.4) |
| **B610** | info | Target not a git repository — *superseded in v1.6: the code was already taken by the embed warning above; see B611* |
| **B611** | info | Target not in a Git repository: no revision can be recorded or checked (v1.6) |
| **S701** | warning | Watcher fell back to polling |
| **S702** | warning | Non-UTF-8 path skipped |
| **X900** | error | Internal compile panic (server kept last good) |
| **X901** | error | Panic isolated to one Port/file |

`docs/diagnostics.md` is generated from the catalogue (`cargo xtask gen-diagnostics`). Every code has an explanation page, and tests assert that every code is emitted by at least one fixture.

---

## 16. Cross-Ecosystem Distribution (H-15) — answers Blueprint Q12

### 16.1 Build Targets

| Target triple | Channel artefacts |
| --- | --- |
| `x86_64-unknown-linux-musl` | Release tarball · PyPI musllinux wheel · npm `@scopic/cli-linux-x64-musl` |
| `aarch64-unknown-linux-musl` | Release tarball · PyPI musllinux wheel · npm `@scopic/cli-linux-arm64-musl` |
| `x86_64-unknown-linux-gnu` | PyPI `manylinux_2_17` wheel · npm `@scopic/cli-linux-x64-gnu` |
| `aarch64-unknown-linux-gnu` | PyPI `manylinux_2_17` wheel · npm `@scopic/cli-linux-arm64-gnu` |
| `x86_64-apple-darwin` | Release tarball · PyPI wheel · npm `@scopic/cli-darwin-x64` |
| `aarch64-apple-darwin` | Release tarball · PyPI wheel · npm `@scopic/cli-darwin-arm64` |
| `x86_64-pc-windows-msvc` | Release zip · PyPI wheel · npm `@scopic/cli-win32-x64` |
| `aarch64-pc-windows-msvc` | Release zip · PyPI wheel · npm `@scopic/cli-win32-arm64` |

- The Linux release tarballs are **static musl** (work on any distro and on HPC clusters).
- Binary size target: **≤ 30 MiB** (tree-sitter grammars + compressed runtimes). Tracked in CI.

### 16.2 GitHub Releases

- `release.yml` is triggered by tag `v<semver>`. Matrix: `cargo build --profile dist --locked -p scopic-cli --target <triple>` (musl/aarch64 via `cross` or native runners).
- Artefacts: `scopic-<ver>-<triple>.tar.gz|zip`, `SHA256SUMS`, build-provenance attestations.
- Installers: shell (`install.sh`) and PowerShell (`install.ps1`) scripts generated with **`dist` (cargo-dist)**, configured to upload to the same release. Homebrew tap formula generated in v1.x.

> **v1.9 — §16.1, §16.2 and §16.6 as built (M10a):**
>
> | Assumed (v1.8) | Observed / decided (M10a) | Rule (v1.9) |
> | --- | --- | --- |
> | Installers generated by `dist` (cargo-dist) | `dist` generates and owns its own release workflow; PyPI and npm (M10b) need our own anyway, and the installers are short | Hand-written `packaging/install/install.sh` (POSIX `sh`, shellcheck-clean) and `install.ps1`: pick the archive for the OS and CPU, verify it against `SHA256SUMS`, install to `~/.local/bin` or `%LOCALAPPDATA%\scopic\bin` (user PATH), no root. `SCOPIC_VERSION`, `SCOPIC_INSTALL_DIR`, `SCOPIC_DOWNLOAD_BASE` for pinning, location and tests. `install.sh` tested against a local release (latest-tag redirect, checksum mismatch refused) |
> | 8-target matrix in `release.yml` | The release archives are the 6 musl, macOS and Windows targets (§16.1); the two `-gnu` builds serve only PyPI and npm | `release.yml` builds the 6 archive targets on native runners (`ubuntu-latest`, `ubuntu-24.04-arm`, `macos-latest`, `windows-latest`, `windows-11-arm`; `x86_64-apple-darwin` cross-built on arm64 macOS and not run there). The `-gnu` builds move to M10b with maturin |
> | Tag → release | — | Tag `v<ver>` must equal the workspace version. Each archive holds the binary, `README.md`, `CHANGELOG.md`, both licences and `THIRD_PARTY_NOTICES.md`; then `SHA256SUMS` (archives and installers), build-provenance attestations, and a **draft** release (notes from the CHANGELOG section). Promotion waits for the §16.7 smoke tests (M10c). Pull requests touching the release files run the same builds as a dry run |
> | Binary ≤ 30 MiB with compressed runtimes | Uncompressed, the `dist` binary was 34.7 MiB (runtimes 11.0 MiB of it) | `scopic-shell`'s `build.rs` DEFLATE-compresses the script runtimes (Mermaid, three Plotly bundles, Vega) to 3.4 MiB; `JsRuntime::js()` inflates each once on first use (`miniz_oxide`, pure Rust). Release build 28.8 MiB. The release job fails above 30 MiB |
> | `scopic version` line | — | `scopic 0.1.0 (git <sha7>) · IR … · format 1 · katex … · plotly … · vega … · mermaid …`; the commit comes from `SCOPIC_GIT_SHA` (release builds only) |
> | `cargo xtask release-prep` | — | Sets `[workspace.package].version`, the internal `scopic-*` dependency versions, `Cargo.lock` (offline) and every `package.json` (text edit, formatting kept). `cargo xtask check-versions` and `cargo xtask notices --check` run in CI (`gen-sync`) |
> | `THIRD_PARTY_NOTICES.md` | — | Generated by `cargo xtask notices` from `cargo tree -p scopic-cli` (normal and build edges, all targets: 235 crates) and `runtimes.toml`: a table per group, then every distinct licence text once with the components that ship it |

> **v1.10 (2026-12-22):** in the first dry run (PR #45) and its rerun, both macOS jobs on `macos-latest` (arm64) were cancelled after 15 min with "The job was not acquired by Runner of type hosted" and GitHub's notice of macOS arm64 capacity constraints; the other four targets passed. Both macOS targets now build on `macos-15-intel` (supported until Aug 2027): `x86_64-apple-darwin` natively, with the smoke test; `aarch64-apple-darwin` cross-built, without it (it is smoke-tested on a user's machine before a release is published, §16.7). Artifact actions move to `upload-artifact@v6` / `download-artifact@v7` (Node 24).

> **v1.16 (2026-12-24):**
>
> | Assumed (v1.10) | Observed | Rule now |
> |---|---|---|
> | `macos-15-intel` has the capacity `macos-latest` lacked | In PR #54 `build (x86_64-apple-darwin)` got no runner three times in a row ("not acquired … even after multiple attempts", 15 min each, no step run); the other Intel jobs of the same run passed. Both hosted macOS pools have now failed this way | Pull-request dry runs leave out every macOS job (`build`, `smoke`, `wheels`); job `plan` emits the matrices. Tags and `workflow_dispatch` build every target. A macOS job that gets no runner on a tag is rerun (`gh run rerun --failed`) before the draft is published, since nothing is published before approval (§16.7). macOS code stays covered by `ci.yml` (`macos-latest` on pushes to `main`) |
> | `stage.sh` always has all six archives | Pull requests now build four | `SCOPIC_STAGE_ALLOW_MISSING=1` (pull requests only) skips a platform package without an archive; tags still fail on a missing one |
> | The e2e suite needs no retries | `live update keeps the reading position` failed once in PR #54 (scroll anchor not applied after the update; the rerun passed) | Playwright retries once on CI and reports such a test as flaky; the race stays open as a known issue |

### 16.3 PyPI (`pipx install scopic`)

```toml
# packaging/pypi/pyproject.toml — normative
[build-system]
requires = ["maturin>=1.9,<2"]
build-backend = "maturin"

[project]
name = "scopic"
description = "ScOpic — zoom into how your code is understood."
requires-python = ">=3.9"
license = "MIT OR Apache-2.0"
dynamic = ["version"]                      # taken from the Cargo workspace version
classifiers = ["Programming Language :: Rust", "Topic :: Documentation", "Topic :: Scientific/Engineering"]

[tool.maturin]
bindings = "bin"                           # wheel installs the `scopic` executable into scripts/
manifest-path = "../../crates/scopic-cli/Cargo.toml"
python-source = "python"
strip = true
```

- `python/scopic/__main__.py` provides `python -m scopic` by locating the installed binary (sysconfig scripts dir) and `os.execv`-ing it. **No other Python logic** (H-15).
- Wheels are built with `maturin-action` (manylinux 2014 container for gnu, `musllinux_1_2` for musl, native macOS/Windows). An **sdist** is published too (it builds from source with a Rust toolchain on exotic platforms).
- Publishing: PyPI **Trusted Publishing** (OIDC).

### 16.4 npm (`npx scopic`)

```json
// packaging/npm/scopic/package.json — normative excerpt
{
  "name": "scopic",
  "version": "0.1.0",
  "description": "ScOpic — zoom into how your code is understood.",
  "license": "MIT OR Apache-2.0",
  "bin": { "scopic": "bin/scopic.js" },
  "optionalDependencies": {
    "@scopic/cli-linux-x64-gnu": "0.1.0",  "@scopic/cli-linux-x64-musl": "0.1.0",
    "@scopic/cli-linux-arm64-gnu": "0.1.0","@scopic/cli-linux-arm64-musl": "0.1.0",
    "@scopic/cli-darwin-x64": "0.1.0",     "@scopic/cli-darwin-arm64": "0.1.0",
    "@scopic/cli-win32-x64": "0.1.0",      "@scopic/cli-win32-arm64": "0.1.0"
  },
  "engines": { "node": ">=18" }
}
// packaging/npm/platforms/linux-x64-gnu/package.json
{ "name": "@scopic/cli-linux-x64-gnu", "version": "0.1.0", "os": ["linux"], "cpu": ["x64"], "libc": ["glibc"],
  "files": ["bin/scopic"], "license": "MIT OR Apache-2.0" }
```

> **v1.8 (2026-12-22) — registry names:**
>
> | Assumed (v1.7) | Observed | Rule (v1.8) |
> | --- | --- | --- |
> | npm scope `@scopic` for the platform packages | npm refuses the organization name `scopic` (users and organizations share one namespace; it is taken) | Platform packages are unscoped: `@scopic/cli-<platform>` → **`scopic-cli-<platform>`** (e.g. `scopic-cli-linux-x64-gnu`, free on 2026-12-22). §16.1 and the excerpt above read with this substitution |
> | Names free at release time | crates.io `scopic` belongs to an unrelated TUI tool (Aug 2026) that also installs a `scopic` binary | We publish `scopic-cli` only (as planned); the binary-name clash under `cargo install` is noted for M10 |
> | — | — | Reserved on 2026-12-22 with `0.0.0` placeholders that point to the repository: crates.io `scopic-cli`, PyPI `scopic`, npm `scopic`. Their tokens were revoked afterwards; M10 publishes with Trusted Publishing |

- `bin/scopic.js` maps `process.platform`/`process.arch` (+ glibc/musl detection via `process.report`) to the platform package, resolves its binary with `require.resolve`, and runs it with `child_process.spawnSync(bin, argv, { stdio: "inherit" })`, forwarding the exit code and signals. **No `postinstall` downloads** (works with `--ignore-scripts`, offline caches and corporate proxies).
- Prerequisite: reserve the **`@scopic` npm org** before the first publish (unverified as of 2026-12-13; `@scopic/cli` returned 404).

> **v1.11 — §16.3 and §16.4 as built (M10b):**
>
> | Assumed (v1.10) | Observed / decided (M10b) | Rule (v1.11) |
> | --- | --- | --- |
> | `pyproject.toml` excerpt | Built and tried locally: a `manylinux` wheel (maturin 1.17) installs `scopic` and runs; the sdist (4.3 MB, the workspace without `xtask`) builds a working wheel | `packaging/pypi/pyproject.toml` as in the excerpt plus `profile = "dist"`, `readme`, `license-files` (copied in by CI) and project URLs. `python -m scopic` looks in the environment's and the user scheme's scripts directory; `os.execv` on POSIX, a subprocess on Windows (where `execv` does not keep the console) |
> | Wheels from `maturin-action` | — | `release.yml` job `wheels`: manylinux 2014 and musllinux 1.2 containers on x86_64 and aarch64 (native arm runner), macOS x86_64 and arm64 on `macos-15-intel` (arm64 cross-built), Windows x64 and arm64. Each runnable wheel is installed with `pip --no-index` and run (`scopic version`, `python -m scopic version`). Job `sdist` too. Built in every dry run; published in M10c |
> | npm: 8 platform packages with `-gnu`/`-musl` and `libc` | The Linux release binaries are static musl and run on glibc and musl alike | 6 platform packages, one per OS and CPU: **`scopic-cli-{linux,darwin,win32}-{x64,arm64}`**, without `libc`. The launcher needs no glibc/musl detection |
> | Launcher | Tried locally: runs the binary, forwards exit codes, explains a missing platform package | `packaging/npm/scopic/bin/scopic.js` as specified (`require.resolve` of the platform package, `spawnSync` with inherited stdio, exit code and signal forwarded, no postinstall) |
> | Platform packages built how | — | `packaging/npm/stage.sh <archives> <out>` fills each platform package from the release archive of its `scopic.target` and runs `npm pack`; job `npm` in `release.yml` does this and installs the launcher with the Linux x64 package to run it. Release assets stay the archives and installers; wheels, sdist and npm tarballs are workflow artifacts until M10c publishes them |
> | — | `just ship` merged PR #45 although two checks had been cancelled (`gh pr checks --watch` exits 0) | The ship recipe now refuses to merge when any check is cancelled |

> **v1.12 — §16.5–16.7 as built (M10c):**
>
> | Assumed (v1.11) | Observed / decided (M10c) | Rule (v1.12) |
> | --- | --- | --- |
> | Publishing with Trusted Publishing (§16.4 v1.8 row) | PyPI accepts a "pending" trusted publisher for a project; npm and crates.io configure one only on a package or crate that already exists. The 6 npm platform packages and 13 of the 14 crates do not exist yet | Publish jobs authenticate by OIDC; `publish-npm` and `publish-crates` fall back to the repository secrets `NPM_TOKEN` and `CARGO_REGISTRY_TOKEN`, meant only for the first release and deleted once trusted publishers exist |
> | Promote after the smoke tests | — | All publish jobs run only on a `v*` tag, in the GitHub Environment **`release`** with required reviewers, so nothing is uploaded without a manual approval. Order: `release` (draft GitHub Release) → `publish-pypi`, `publish-npm` (platform packages, then `scopic`), `publish-crates` → `promote` (the draft becomes the release; `--latest` unless a pre-release) → `verify`. Each publish step skips versions already present, so a failed run can be re-run |
> | `cargo xtask publish-crates` retries index delays | `cargo publish` waits for the index itself (Cargo ≥ 1.66); a workspace dry run is the only one that resolves unpublished siblings | `cargo xtask publish-crates [--dry-run]`: the order comes from `cargo metadata` (normal and build dependencies only; `publish = false` and `xtask` excluded); a real run skips crates whose version is in the sparse index; `--dry-run` runs `cargo publish --workspace --dry-run` and is job `crates` in every dry run |
> | Every crate includes `LICENSE-*` and the notices (§16.6) | Cargo packages only files inside the crate directory | Crates carry the SPDX `license` only; licence texts and notices ship in the archives, wheels and npm packages. `scopic-cli` has its own README, description, keywords and categories |
> | §16.7 smoke tests after publishing to staging indexes (TestPyPI, Verdaccio) | A second set of registry accounts, and a local registry, for little gain: the wheels and npm packages are already installed and run from the workflow artifacts (v1.11) | Job `smoke` (gate of `release`): from the Linux x64, macOS x64 and Windows x64 archives, `scopic init` on `fixtures/repos/golden-path`, `scopic build --single-file`, then `web/e2e/smoke.mjs` opens the file in Chromium and zooms into one child Port, failing on any console error. After publishing, job `verify` installs from PyPI, npm and the installers on the three OSes and checks `scopic version` |
> | Single-file CSP hash of the shell computed from the embedded bytes (§11.9) | The Windows smoke test found a blank page: a Windows checkout gave `crates/scopic-shell/dist/app.js` CRLF line endings, the HTML parser hashes the script after turning them into LF, and the CSP blocked the shell | The inline shell is written with newlines normalised (as the parser sees it) and hashed from that text; `.gitattributes` keeps `crates/scopic-shell/dist/**` LF |

> **v1.22 (2026-12-24) — registries set up:**
>
> | Assumed (v1.12) | Observed / decided | Rule now |
> |---|---|---|
> | `publish-npm` falls back to a repository secret `NPM_TOKEN` for the first release | A write token in GitHub, even for a short time, is the weakest link; npm only needs the packages to **exist** before a trusted publisher can be added | The six platform packages were reserved like the launcher: `0.0.0` placeholders (package.json, README, licences, no binary) published by the owner from a workstation with 2FA. `release.yml` no longer reads `NPM_TOKEN`; no registry token is stored in GitHub. npm's spam filter refused the two `win32` names after four new packages within a minute (403); they are retried later |
> | A trusted publisher, once added, stays valid | npm marks a new connection **Pending validation** until a publish uses it, with a deadline about 48 h later. The form also asks for allowed actions: `npm stage publish` is always allowed, `npm publish` only if ticked | npm connections (GitHub Actions, `144saeed/scopic`, `release.yml`, environment `release`, **Allow npm publish** ticked) are created on release day for all seven packages, just before the tag. Every package's publishing access: 2FA required, bypass tokens refused |
> | — | — | Done: GitHub Environment `release` (required reviewer: the owner; administrators cannot bypass; deployments only from tags `v*`), PyPI trusted publisher on `scopic` |

> **v1.23 (2026-12-24) — npm scope:**
>
> | Assumed | Observed | Rule now |
> |---|---|---|
> | v1.8: platform packages unscoped, `scopic-cli-<platform>` (the `@scopic` organization name is taken) | npm refused `scopic-cli-win32-x64` and `scopic-cli-win32-arm64` with 403 "Package name triggered spam detection", again on a single attempt an hour later, while the four other names were accepted: the filter judges the name, not the rate | Platform packages are **`@scopic-cli/<platform>`** (npm organization `scopic-cli`, free, owner only, 2FA enforced), the pattern of `@esbuild/*` and `@biomejs/cli-*`. The launcher stays `scopic`; users never name a platform package. `npm pack` still writes `scopic-cli-<platform>-<version>.tgz`, so `release.yml` maps file names back to package names. `xtask release-prep` and `check-versions` follow the scope. The unscoped placeholders `scopic-cli-{linux,darwin}-{x64,arm64}` (0.0.0) are deprecated with a pointer to the scope |

> **v1.24 (2026-12-25) — release day as built:**
>
> | Assumed | Observed | Rule now |
> |---|---|---|
> | v1.12: a dry run (pull request or `workflow_dispatch`) proves the release path | Tag `v0.1.0` (run 51682139575): every build, smoke test and `publish-pypi` passed; `publish-npm` failed at once with `EALLOWGIT`: `npm install -g npm@latest` gave npm 12, which reads `npm-packages/x.tgz` as the GitHub repository `npm-packages/x.tgz`. Dry runs never ran `npm publish`. A re-run uses the tagged `release.yml`, so it cannot pick up a fix | Publish tarballs by `./` paths (#68). Job `npm` in every dry run now runs `npm publish --dry-run` for every tarball with the same npm and paths as `publish-npm` (npm refuses even a dry run over a released version; that one refusal is accepted, since it comes after the path is read). A failed publish step is fixed on `main` and released as the next patch version; a pushed tag is never moved |
> | — | 0.1.0 exists on PyPI only; its draft GitHub Release was deleted, the tag kept | **0.1.1 is the first full release** (#69: versions, CHANGELOG, golden manifests). Run 51688487695: all six targets, PyPI, npm with provenance, all seven npm trusted publishers validated by their first publish |
> | v1.12: `verify` retries npm for 5 minutes | `@scopic-cli/linux-x64@0.1.1` was accepted by the registry at 00:21 UTC but served only at 00:33; the other six packages at once. `verify (ubuntu-latest)` failed; re-running it after the package appeared passed | `verify` retries the npm install for up to 20 minutes |
> | Release-day timings | Builds ~25 min (macOS ~20 min, runners found at once), approval to `promote` ~2 min | — |

### 16.5 crates.io (`cargo install scopic-cli`)

- `crates/scopic-cli/Cargo.toml`: `name = "scopic-cli"`, `[[bin]] name = "scopic"`, `path = "src/main.rs"`.
- Requirement documented in the README: a C compiler (tree-sitter grammars compile via `cc`). Node.js is **not** required (committed `dist/`).
- `cargo xtask publish-crates` publishes in topological layer order (L0 → L6) with `--locked`, retrying on index propagation delay.

> **v1.15 — §16.5 deferred:**
>
> | Assumed (v1.14) | Observed / decided (pre-release review) | Rule (v1.15) |
> | --- | --- | --- |
> | v0.1 publishes `scopic-cli` and its 13 internal crates to crates.io | `cargo install` needs every internal crate on crates.io: 13 permanent public pages for crates with no stable API, 14 uploads per release, and a token for each new crate, since a trusted publisher can only be added to a crate that exists | v0.1 is not published to crates.io; Rust users run `cargo install --git https://github.com/144saeed/scopic --locked scopic-cli`. The `scopic-cli` name stays reserved (0.0.0). `release.yml` loses `publish-crates`; job `crates` (the workspace dry run) and `cargo xtask publish-crates` stay, so publishing can be turned on later without new work |
> | — | The showcase is the best introduction | `pages.yml` builds the showcase single file at every push to `main` and deploys it to GitHub Pages (the README's live demo); each GitHub Release carries it as `scopic-showcase.html` |

> **v1.19 (2026-12-24):**
>
> | Assumed | Observed | Rule now |
> |---|---|---|
> | v1.15: the showcase is the best introduction | A map of ScOpic's own code shows what the tool is for on the tool itself, and its anchors are drift-checked by the `lint` job on every pull request | The repository's own map (`.scopic/`, 14 Ports: one vertical Mermaid flowchart of seven diagram portals, one Port per stage, one code Port per stage with 15 symbol anchors in Rust and TypeScript) is the live demo at the site root. `pages.yml` checks both maps with `--deny warnings` and builds the showcase into `heat/`; pull requests touching `.scopic/` also run it. Release assets are unchanged (`scopic-showcase.html`) |
> | The top bar shows the map title and the breadcrumb (§12.2) | When the root Port's title equals the map title (the showcase), the title appeared twice on every Port | The map title is hidden when the root Port has the same title; the first breadcrumb carries it, and the compile indicator moves onto that breadcrumb |
> | `scopic check --baseline` keeps `scop.lock` in step with the Ports | Entries of removed anchors stay in the lock (two after the map was rewritten); nothing reports them | Removed by hand for this change. Open: `--baseline` could drop entries whose Port or anchor no longer exists |

> **v1.21 (2026-12-24):** the open point above is closed. `CompileOutput.anchor_keys` lists the key of every `{anchor}` in the map, broken ones included. `scopic check --baseline` removes lock entries whose key is not in it, **only when the compile has no errors** (a Port that failed to compile must not lose its baselines); otherwise it keeps them and says how many. The summary line ends with `N removed`. CLI test `baseline_drops_entries_of_removed_anchors`.

> **v1.20 (2026-12-24):**
>
> | Assumed | Observed | Rule now |
> |---|---|---|
> | The top bar wraps when it must | On a phone (390 px) three breadcrumb levels, the map title and Up took three to four lines (~125 px) | Below 640 px the top bar is one row: the breadcrumb shows only the current Port (Up reaches the parent), plus the root when it stands in for a hidden map title; names are cut with an ellipsis, the root first. `@mobile` e2e: three levels down, the bar is no taller than Up plus padding |

### 16.6 Version & Licence Synchronisation

- **Single source of truth:** `[workspace.package].version`. `cargo xtask release-prep <ver>` updates the npm `package.json` files (main + 8 platforms + `optionalDependencies`). maturin reads the Cargo version dynamically. CI asserts that all versions are equal.
- Every artefact (tarball, wheel, npm package, crate) includes `LICENSE-MIT`, `LICENSE-APACHE` and `THIRD_PARTY_NOTICES.md`.
- `scopic version` prints: `scopic 0.1.0 (git <sha>) · IR 1.0.0 · format 1 · katex 0.19.1 · plotly 4.3.1 · vega 6.4.2/vega-lite 6.5.0 · mermaid 12.4.1`.

### 16.7 Channel Smoke Tests (release gate)

For each channel and OS in CI, after publishing to a **staging** index (TestPyPI, a local Verdaccio registry for npm, `cargo package` + local install): `scopic version` → `scopic init` on a fixture → `scopic build --single-file` → Playwright opens the file and performs one zoom. The release is promoted only if all pass.

---

## 17. Testing, CI & Quality Gates

### 17.1 Rust Test Layers

| Layer | Tooling | Scope |
| --- | --- | --- |
| Unit | `cargo test` | Per crate (path normalisation, id derivation, option parsing, normaliser, topology algorithm cases) |
| Snapshot | `insta` | `PortAst`, `PortIR`, `MapIR` per fixture; diagnostics output |
| MyST conformance | `scopic-testkit` | §6.9 |
| Extractor goldens | per-language fixtures | Symbols, qualified paths, kinds, signature lines, body hashes |
| Grammar ABI | test | Every grammar's ABI version is supported by the linked `tree-sitter` core |
| Drift scenarios | scripted git histories via `gix` in `scopic-testkit` | rename fn, move file, move into impl/class, reformat (→ Fresh), comment-only (→ Fresh), body edit (→ Changed), delete (→ Broken), duplicate body (→ A508), region shift (→ Moved), normaliser bump |
| Topology | property tests (`proptest`) | Random portal/parent graphs → invariants T-1…T-6 hold; deterministic outputs |
| Incremental ≡ cold | `scopic-testkit` | Random edit sequences over fixtures → byte-identical output (§10.4) |
| Fuzz | `cargo-fuzz` (nightly CI) | MyST parser, frontmatter, directive options, lockfile |

### 17.2 Determinism Suite (NFR-8)

See DT-8 (§11.8). It runs on every PR on Linux, and nightly on macOS and Windows. It compares bytes for: static folder (all files) and single file.

### 17.3 CI Matrix (`ci.yml`)

| Job | OS | Steps |
| --- | --- | --- |
| `lint` | ubuntu | `cargo fmt --check`, `cargo clippy -D warnings`, `cargo deny check`, `cargo xtask check-layers`, `biome ci web/` |
| `test` | ubuntu, macos, windows | `cargo test --workspace --locked` |
| `gen-sync` | ubuntu | `cargo xtask gen-ir` (TS + JSON Schema) → `git diff --exit-code` |
| `dist-sync` | ubuntu | Rebuild the shell → `git diff --exit-code crates/scopic-shell/dist` |
| `shell-unit` | ubuntu | `vitest run` (reducer, classify, FLIP math, reconcile, router) |
| `e2e` | ubuntu (chromium, firefox, webkit) | Playwright on fixture bundles (static + single-file via `file://`) and dev server |
| `determinism` | ubuntu (PR), macos/windows (nightly) | §17.2 |
| `size` | ubuntu | Shell ≤ 60 KiB, `scopic-shell` crate < 9 MiB, binary ≤ 30 MiB, fixture bundle sizes vs baseline |
| `perf` | ubuntu (dedicated runner) | §17.5 |

### 17.4 E2E & Accessibility (G-7, MG-*, NFR-12)

| Test | Assertion |
| --- | --- |
| Zoom in/out | URL, breadcrumb, focus target, layer count = 1 at rest, transition ≤ 300 ms (performance marks) |
| Up vs Back | After teleport: Back → origin; Up → target's parent |
| Interrupt | Press Backspace mid zoom-in → settles within one frame, then zooms out |
| Reduced motion | `emulateMedia({ reducedMotion: "reduce" })` → no `transform` animations recorded |
| Keyboard-only | Complete the golden path using only the keyboard |
| Screen reader | Live region text matches §12.9 |
| `file://` single file | Opens and navigates in Chromium, Firefox, WebKit (Edge = Chromium) |
| Embed isolation | Script inside an embed cannot read `parent.document` (throws) or `localStorage` of the shell |
| axe-core | No serious/critical violations on fixture maps |
| Live update | Edit a paragraph while scrolled mid-Port → scroll anchor block keeps its offset ±2 px; zoom stack unchanged |

> **As built (v1.8, M9b):** `web/e2e/` with Playwright (`npm run e2e`), the `e2e` CI job on Ubuntu. Global setup builds the showcase and the golden-path fixture as folder and single file with the `scopic` binary (`SCOPIC_BIN`, else the debug build). Chromium runs every row; Firefox and WebKit run the `@cross` row (`file://` single file). Decisions:
>
> | Row | Assumed | Decided |
> | --- | --- | --- |
> | Zoom in/out, ≤ 300 ms | One performance mark | Two checks: every planned Web Animation is ≤ 300 ms (`getComputedTiming`, exact), and the `scopic:transition` measure (layer swap → settled, emitted by the shell) is ≤ 300 + 150 ms; the slack is the first frame and the settle callback on slow runners (observed 334 ms locally) |
> | Keyboard-only | Blueprint golden path | Root → child card (Tab, Enter) → diagram-portal node → `U` → `Home`, keyboard only |
> | Screen reader | — | Exact live-region strings for zoom-in, zoom-out, teleport and back |
> | `file://` folder | Not in §17.4 | Added (Chromium): the static folder opens from `file://` with no `fetch`/XHR (§11.2) |
> | axe-core | Fixture maps | Every Port of the showcase and golden-path, after scrolling lazy blocks into view, WCAG 2 A/AA, serious and critical fail. Injected with `bypassCSP`, which changes nothing else on the page |
> | Live update | — | `scopic serve --port 0` on a copy of the showcase; a paragraph above the reader grows by ~30 sentences |
>
> **v1.17 (2026-12-24):** project `iphone` (Playwright `iPhone 13`: WebKit, touch, phone viewport) runs the `@mobile` row: tap two cards in turn, each followed by a tap on Up, then a diagram-portal box and Up. `ScOpic:` console lines are kept as test annotations, so a guard-settled transition shows in the report. Chromium leaves `@mobile` out.

### 17.5 Performance Gates (NFR-1, NFR-2, NFR-5)

| Benchmark | Corpus | Gate |
| --- | --- | --- |
| `init` | Synthetic 50k-LOC mixed corpus (Rust/C++/Python/Fortran, generated deterministically by `xtask gen-corpus` — no licence issues) | < 3.0 s (p95 of 5 runs) |
| Single-Port edit → `PortUpdated` sent | Golden-path fixture (40 Ports) | < 200 ms p95 |
| Source edit affecting 1 anchor | Same | < 200 ms p95 |
| Cold `build --single-file` | 300-Port synthetic map + 1M-LOC synthetic repo (anchors in 500 files) | < 10 s; peak RSS < 1 GiB |
| Shell boot (single-file, 300 Ports) | Playwright | Manifest parsed and first Port interactive < 500 ms |

---

## 18. Implementation Plan: Milestone 0 → v0.1

> Each milestone ends with a **demoable state**, **green CI**, and an updated `CHANGELOG.md`. Milestones are ordered by dependency and risk; risky unknowns (motion feel, `file://` loading, symbol resolution) come first.

### M0 — Walking Skeleton (end-to-end, thinnest possible)

**Goal:** 2 Ports (Root + child) + 1 Rust symbol anchor + 1 Python symbol anchor + 1 parent→child zoom, from `.md` to a single HTML file opened by double-click.

| Step | Deliverable | Exit check |
| --- | --- | --- |
| M0.1 | Workspace skeleton per §2.1 (crates as empty libs with layering), licences, `rust-toolchain.toml`, `deny.toml`, CI `lint` + `test` jobs | CI green |
| M0.2 | `scopic-ir`: `MapIR`, `PortSummaryIR`, `PortIR`, `BlockIR` with **only** `Heading`, `Paragraph`, `PortalGrid`, `Anchor`, `Error`; `InlineIR::{Text,Code,Emph,Strong}`; `ts-rs` generation via `xtask gen-ir` | Generated TS committed |
| M0.3 | `scopic-config`: minimal `scop.toml` (`format_version`, `[map].title/root`, `[target].path`) and frontmatter (`id`, `title`, `summary`) | Unit tests |
| M0.4 | `scopic-myst`: pulldown-cmark + YAML frontmatter + `{portal}` and `{anchor}` directives (argument only) | Snapshot tests |
| M0.5 | `scopic-plugin-api` + `scopic-symbols`: `Extractor` trait; generic `TreeSitterExtractor` with **Rust and Python** configs; S1 resolution only; plain-text slices | Golden tests |
| M0.6 | `scopic-engine`: phases 1–6, 9, 11 with portal-inferred parents; no drift, no caching | `MapIR` snapshot + validator |
| M0.7 | `web/` shell: single-file loader, manifest index, render of the 4 block types, portal cards, **zoom-in/zoom-out FLIP (§12.6.2–3)**, `Backspace` = Up, hash routing, announcer | Vitest: reducer + FLIP math |
| M0.8 | `scopic-shell` embedding (build.rs, committed `dist/`); `scopic-bundle` single-file writer (no runtimes) | File opens on `file://` |
| M0.9 | `scopic-cli`: `build --single-file` + Playwright e2e (click card → zoom → URL `#/child` → Backspace → root) | **Demo GIF recorded** |

### M1 — Authoring Core

MyST subset (§6.3) incl. colon fences, targets, admonitions, figures, tables, lists, footnotes; math (`$`, `$$ (label)`, `{math}`), lazy **KaTeX** runtime, `{eq}`/`{ref}` roles, numbering (§5.7), equation↔anchor `:implements:` binding; `{port}`/`{sym}` roles; frontmatter `links:`; **teleport transition**, Back vs Up, breadcrumb, Related panel; diagnostics plumbing + inline error rendering; `ammonia`; full topology rules T-1…T-7 with diagnostics. **Exit:** golden-path fixture authorable by hand; conformance harness running.

### M2 — Languages & Highlighting

C, C++, TS/TSX, JS, **Fortran** configs + ScOpic queries; qualification rules (§7.3); suffix matching, ambiguity (`A505`, `~N`); `tree-sitter-highlight` → IR classes; `:collapse: signature`, `:emphasize-lines:`, region and file anchors. **Exit:** extractor goldens for 7 languages; ABI test green.

### M3 — Drift Core (D-10)

Normaliser v1 (§7.5), lockfile read/write (§3.5), S1–S4 chain, Fresh/Moved/Changed/Broken in the IR and the shell (badges), lazy body-hash index, `scopic check` (human/json/github, exit codes, `--baseline`, `--ack`, `--ack-all`, `--fix-moved`, `--fix-ids`) — shipped as **preview** (stabilised in v1.0 per blueprint). **Exit:** the full drift scenario suite (§17.1) passes.

### M4 — Live Dev Server

`scopic-server`: axum routes, WS protocol (§4.7), watcher + debouncer + polling fallback, scheduler (latest-wins), `CompileCache` + fingerprints (§10.4), auto-baseline, "Mark reviewed" ack from the UI, open-in-editor, panic isolation; shell **in-place reconciliation & scroll anchoring** (§12.11). **Exit:** NFR-2 gate green; incremental ≡ cold property test green.

### M5 — Scaffold (`init`)

Detection (§5.8.1), generation, README seeding, `.gitignore`, scaffold tracking in the lock, `--update`, idempotency, budgets. **Exit:** NFR-1 gate green; golden path minutes 1:00–3:00 reproducible. *(v1.3: the "Results" scaffold Port moves to M6.)*

### M6 — Content Runtimes

`{plot}` (Plotly auto partial bundle selection, Vega-Lite/Vega), `{embed}` sandbox + resize protocol, `{diagram}` (SVG sanitisation, Mermaid lazy, opt-in `dot`/`d2`), runtime lazy activation in all three transports, deferred hydration (MG-6), size report and budgets (§11.7); *(v1.3)* the `init` "Results" scaffold Port with suggested `{plot}` blocks (§5.8.1). **Exit:** golden path minute 7:30 reproducible; embed isolation e2e green.

### M6.5 — Diagram Portals (D-12, added in v1.2)

`:portals:` parsing and validation (§6.5.5a, `SCOP-T309…T312`); diagram portals as topology edges (§5.3); IR 1.1 `DiagramPortalIR` + `IR_CHANGELOG.md`; shell node binding per renderer, portal list, node-origin zoom in/out (§12.6.2a), keyboard and announcements; showcase: a root overview diagram whose nodes zoom into Ports that hold their own diagrams (≥ 2 levels). **Exit:** e2e "click node → zoom → `#/child` → node in child diagram → zoom → Backspace twice → back at the same node"; property test: diagram portals obey T-1…T-6; reduced-motion and keyboard paths green.

> **Delivered (2026-12-22):** as specified, with two recorded deviations: (1) instead of hydrating the parent diagram before measuring, the shell caches each rendered diagram and re-inserts it synchronously, so the zoom-out still measures the node; (2) an unrendered `dot`/`d2` diagram (`SCOP-B604`) becomes a note with its source and portal cards. Mermaid 13 nodes are bound by `g.node[data-id]` (checked in Chrome for flowchart, class and state diagrams).

### M7 — Static Folder Bundle & Determinism

JSONP shards, CAS layout (§11.2), CSP with build-time script hashes, `THIRD_PARTY_LICENSES.txt`, determinism suite on 3 OSes (§17.2). **Exit:** DT-8 green.

> **Delivered (2026-12-22):** as specified (§11.2 as built, §11.8 DT-8 as built, §11.9 v1.5). CSP script hashes were already build-time since M6c (v1.4). Not in M7: the Playwright `e2e` job on Firefox/WebKit (§17.3); M7 was checked in Chrome only.

### M8 — External Maps

`--map`/`--repo` across all commands, `init --external`, `gix` identity, revision pin and mismatch policy, remote check, licence detection + notice, `--repin`. **Exit:** Workflow D (blueprint §7.4) e2e passes on a fixture.

> **Delivered (2026-12-22):** §9.3 v1.6 table. Workflow D e2e: `crates/scopic-cli/tests/external.rs` (a generated repository with hand-written Git metadata, so no `git` binary is needed; snapshots prove the target is never written). Licence detection: `scopic_source::license` (§9.4 order).

### M9 — Accessibility & Motion Hardening

Complete keyboard map, reduced-motion path, MG-7 degradation heuristics, announcements, focus management, axe-core gate, interrupt e2e tests, print stylesheet. **Exit:** all MG-* e2e tests green.

> **M9a delivered (2026-12-22):** keyboard map, motion setting, announcements, focus return, axe fixes and print stylesheet (§12.8 v1.7 table). MG-7 heuristics were already in place (DOM budget, jank switch, low-end start). Checked in Chrome: reduced-motion emulation and the setting give crossfade only (no transform animations), "full" under a system "reduce" zooms; axe shows no serious or critical violation. **M9b (next):** the Playwright `e2e` job (§17.3) with the axe-core gate and the MG-* e2e tests of §17.4.

> **M9b delivered (2026-12-22):** §17.4 "As built". All rows green in Chromium locally; Firefox and WebKit run in CI only (their browser downloads are not reachable from the development sandbox).

### M10 — Distribution

`release.yml` (8 targets), `dist` installers, maturin wheels + sdist, npm platform packages + launcher, crates publishing script, version sync, staging smoke tests (§16.7). **Exit:** a dry-run release to staging indexes passes all smoke tests.

> **M10a delivered (2026-12-22):** release workflow, installers, version sync, notices, compressed runtimes (§16 v1.9 table). **Next:** M10b (PyPI wheels with the `-gnu` builds, npm packages), M10c (crates publishing, staging smoke tests, first release).

> **M10b delivered (2026-12-23):** PyPI wheels and sdist, npm packages (§16.3–16.4 v1.11 table). **Next:** M10c (Trusted Publishing to PyPI, npm and crates.io, smoke tests, first release).

> **M10c delivered (2026-12-24):** approval-gated publishing to PyPI, npm and crates.io, smoke and post-publish checks, install section of the README (§16.5–16.7 v1.12 table). **Next:** registry trusted publishers, then the v0.1.0 tag.

### v0.1 Release Criteria

| # | Criterion |
| --- | --- |
| 1 | Golden path (blueprint §11) reproducible end-to-end on Linux, macOS, Windows |
| 2 | G-1…G-7 verified by automated tests |
| 3 | NFR-1, NFR-2, NFR-3, NFR-8 gates green |
| 4 | 7 languages, all ScOpic directives, declared MyST subset documented |
| 5 | In-repo and external maps both functional |
| 6 | Published to GitHub Releases, PyPI (`scopic`), npm (`scopic` + `@scopic/*`), crates.io (`scopic-cli`) — v1.15: GitHub Releases, PyPI `scopic`, npm `scopic` + `scopic-cli-<platform>`; crates.io deferred |
| 7 | Blueprint v0.x exit criterion begins: the maintainer uses ScOpic weekly on their own solvers and analysis pipelines |

**Post-v0.1 (remaining v0.x → v1.0):** BibTeX citations (`hayagriva`), Trails + presentation mode, search index, `check` stabilisation + GitHub Action, Homebrew/Scoop/conda-forge.

---

## 19. Answers to Blueprint §19 Handoff Questions

| # | Question | Answer (summary) | Detail |
| --- | --- | --- | --- |
| **Q1** | Engine/shell boundary & IR spec | The engine emits `MapIR` (manifest) + `PortIR` shards + a CAS `AssetTable`; the shell consumes them through a transport-agnostic `ShardSource`. Rust structs are the source of truth; TS via `ts-rs` and JSON Schema via `schemars` are generated and CI-checked; semver policy in §4.9 | §4 |
| **Q2** | Port identity | Explicit frontmatter `id` (path-independent) or the deterministic implicit path-derived id; `aliases` for renames and deep-link redirects; `--fix-ids` to pin; global `ns:id` reserved | §5.2, §3.3 |
| **Q3** | Canonical parent & T-6 | Explicit `parent:` > unique portal source > error (ambiguous) / orphan; the directory layout has no meaning; a portal to a non-child compiles to a teleport card + `SeeAlso` cross-link; a child without a portal gets an auto card | §5.3 |
| **Q4** | Anchor resolution & acknowledgement | S1 symbol path → S2 same-file AST span → S3 repo-wide normalised body hash → S4 file region; token-level normalisation (format-insensitive); baselines in committed, sorted `scop.lock`; ack via CLI flags or dev UI; CI never writes | §7.4–§7.7 |
| **Q5** | Symbol extraction & performance | One generic data-driven tree-sitter extractor + ScOpic-owned queries per language; extraction on demand for referenced files only; lazy repo-wide indices; rayon parallelism; init budgets | §7, §5.8.3 |
| **Q6** | MyST pipeline | Colon-fence prepass → pulldown-cmark (math, YAML, tables, footnotes) → MyST event layer (directives, roles, targets, labels, citations) → recursive directive bodies → `PortAst`; declared subset; spec-case conformance + fuzzing | §6 |
| **Q7** | Live serve | notify + full debouncer → latest-wins scheduler → pure compile with Port-granular fingerprint cache → WS `map_updated`/`port_updated` → keyed reconciliation with block-anchored scroll restore | §10, §12.11 |
| **Q8** | Bundle production | CAS assets; JSONP shards (static, `file://`-safe) or inert inline JSON/base64 (single file); runtimes included only when used, Plotly partial bundles auto-selected; CSP with build-time hashes; size report & budgets; DT-1…DT-8 determinism | §11 |
| **Q9** | Navigation state | Pure reducer over `{ current (containment), history stack, trail cursor }` + scroll memos; hash routing with alias redirects and ancestor-seeded history | §12.3, §12.7 |
| **Q10** | Motion implementation | WAAPI FLIP on two layers (zoom: cover-scale math with locked continuity; teleport: lateral slide), ≤ 300 ms clamp, settle-on-input interruptibility, reduced-motion crossfade, degradation heuristics, ARIA live announcements | §12.6, §12.9 |
| **Q11** | External map model | `SourceProvider` abstraction; map dir and target root as separate inputs; target-root-relative anchors; pinned `remote` + `revision` with policy; read-only guarantee by API design; licence notice | §9 |
| **Q12** | Distribution mechanics | One Rust binary; GitHub Releases (musl static Linux) + `dist` installers; maturin `bindings = "bin"` wheels; npm optional per-platform packages with a launcher (no postinstall); crates `scopic-cli`; single version source | §16 |
| **Q13** | Plugin seams | `Extractor`, `Renderer`, `RoleRenderer` traits in `scopic-plugin-api`; `Registry` built at the composition root; IR `Custom` block + shell view registry reserved; dynamic loading deferred | §8 |
| **Q14** | Security model | No network/telemetry; loopback server with Host/Origin/token checks; CAS-only serving; read-only target; sanitisation; opaque-origin sandboxed embeds with inner CSP; shell-free process spawning; supply-chain controls | §14 |
| **Q15** | Configuration schema | `scop.toml` `format_version = 1` with typed sections (§3.2); frontmatter, Trail and lockfile schemas; unknown-key warnings; explicit migrations via future `scopic migrate` | §3, §20 |

---

## 20. Architecture Decision Records (Index) & Deferred Items

### 20.1 ADR Index (to be written in `docs/adr/` during M0)

| ADR | Decision | Status |
| --- | --- | --- |
| 0001 | The IR is the API; Rust is the source of truth with generated TS and schema | Accepted |
| 0002 | Hand-rolled Port-granular incremental cache instead of `salsa` (revisit at > 2,000 Ports) | Accepted |
| 0003 | pulldown-cmark + MyST semantic layer instead of embedding `mystmd` (Node) | Accepted |
| 0004 | WAAPI FLIP instead of the View Transitions API | Accepted |
| 0005 | JSONP shards for the static folder (`file://` compatibility) | Accepted |
| 0006 | Client-side KaTeX (pinned runtime) instead of build-time math rendering | Accepted (revisit: server-side MathML for zero-JS bundles) |
| 0007 | Committed built shell `dist/` so `cargo install` needs no Node.js | Accepted |
| 0008 | `serde-saphyr` for YAML (`serde_yaml`/`serde_yml` banned) | Accepted |
| 0009 | Token-level normalisation for drift hashes | Accepted |
| 0010 | Canonical parent: explicit > portal inference; directory layout carries no meaning | Accepted |
| 0011 | npm optional per-platform packages (no postinstall downloads) | Accepted |
| 0012 | Static musl Linux binaries for release tarballs | Accepted |
| 0013 | Diagram nodes as portals: shell-attached navigation + always-present link list; no Mermaid click callbacks (D-12) | Accepted (2026-12-21) |

### 20.2 Deferred (explicitly out of v0.x scope, hooks in place)

| Item | Hook already present |
| --- | --- |
| On-disk compile cache (`.scopic/.cache/`) | `CompileCache` keys are content hashes (serialisable) |
| `scopic migrate` (format/lock migrations) | `format_version`, `lock_version`, `normalizer` fields |
| Diff zoom-maps, time travel UI | `GitRevisionSource`, `--rev` (experimental), `MapDiffIR` spec |
| Review Overlays | `overlays/` reserved, `MapIR.overlays` |
| Executable Ports | `Code.outputs`, `OutputIR` |
| Term-level highlighting | `Math.terms`, `TermLinkIR` |
| Federation | `namespace`, `GlobalPortId`, `MapIR.federation` |
| Dynamic plugins (WASM components) | Trait seams + `Custom` IR block + shell view registry |
| LSP resolver | `Extractor` trait admits non-tree-sitter implementations |
| `scopic draft` (LLM) | None needed in core; external plugin producing Port files |

---

### 20.3 Amendment Log

| Version | Date | Change | Before (assumed) | Why | Sections |
| --- | --- | --- | --- | --- | --- |
| v1.1 | 2026-12-14 | Map directory `.scopic/` (D-02a) | `.scop/` | Confusion with `.scope/` | §3.1, §3.2 |
| v1.2 | 2026-12-21 | Diagram Portals (D-12), additive; IR 1.0 → 1.1 (new optional field) | `{diagram}` read-only; zoom only from portal cards (§6.5.5 v1.1, M6) | Semantic zoom from overview diagrams, nesting to any depth; requested by the owner after M4 (live tour) | §0.2, §4.4, §5.3, §6.5.5a, §12.6.2a, §14.4, §15, §18 (M6.5), §20.1 |
| v1.3 | 2026-12-21 | `[[scaffold]].module` (optional lock field); `init --update` known-root rule; `init` baselines anchors; "Results" scaffold Port moved from M5 to M6 | Lock entries named only `port`/`file`; §5.8.4 did not say how a root is recognised as known; results plots in M5 | `--update` must recognise modules even after a Port is renamed or deleted; a `{plot}` block before M6 would make a fresh scaffold fail `check` (`SCOP-P102`) | §3.5, §5.8.1, §5.8.4, §18 (M5) |
| v1.4 | 2026-12-21 | Bundle CSP: embed script hashes, inert JSON payload, base64 `blob:` runtimes, folder `connect-src 'self'`, dev CSP; `SCOP-B610` | §11.9 as written (embed CSP alone; executable payload; `text/plain` runtimes) | Measured in Chrome during M6c: `srcdoc` iframes inherit the page policy, so the v1.3 design blocked every embed script | §11.5, §11.9, §15 |
| v1.5 | 2026-12-22 | Static folder: CAS `scop/` layout, JSONP manifest/Port/asset shards, `connect-src 'none'`; JSONP twins for HTML/SVG too; DT-8 suite as an in-process test; engine sorts the map-file listing | §11.2 (JSONP for plot JSON only); §11.9 v1.4 folder `connect-src 'self'`; DT-8 via env var and a nightly job | Built in M7. The shuffling shim made `SCOP-I201` depend on enumeration order (fixed, DT-1). Chrome on `file://` loads the folder with no request | §11.2, §11.8, §11.9, §17.3 |
| v1.6 | 2026-12-22 | External maps: identity reader without `gix`, `dirty` not computed, mode by directory containment, `SCOP-B611`, no-pin `B606`, abbreviated pins, remote normalisation, `init --external` path rules, `--repin` line edit, `serve --repo` fix | §9.1/§9.3 (`gix` identity; "not a git repo" = `B610`) | Built in M8. B610 was double-booked in §15; `serve` lost `--repo` on recompile | §9.3, §15 |
| v1.7 | 2026-12-22 | M9a: help dialog and implemented keys only, `data-motion` attribute drives CSS, live-update announcement, axe fixes (diagram roles, line-number contrast, landmarks), print rules | §12.8 full key table; §12.6.7 CSS by media query | Built in M9a; axe-core run on the showcase | §12.6.7, §12.8, §12.9 |
| v1.8 | 2026-12-22 | M9b e2e suite and CI job; MG-1 checked as planned ≤ 300 ms plus measured ≤ 450 ms; npm platform packages unscoped; names reserved on crates.io, PyPI, npm | §16.4 `@scopic/*`; §17.4 one timing mark | npm org `scopic` unavailable; crates.io `scopic` taken by another tool; measured transition 334 ms in Chrome | §16.4, §17.4 |
| v1.9 | 2026-12-22 | M10a: hand-written installers instead of `dist`; 6 archive targets in `release.yml`, `-gnu` with M10b; draft release, tag/version check, PR dry run; runtimes DEFLATE-compressed; version line; `release-prep`, `check-versions`, `notices` | §16.2 `dist` installers, 8-target matrix; §16.1 size target | `dist` binary 34.7 MiB uncompressed, 28.8 MiB with compressed runtimes | §16.1, §16.2, §16.6 |
| v1.10 | 2026-12-22 | macOS release builds on `macos-15-intel`; arm64 cross-built and not smoke-tested in CI; artifact actions on Node 24 | v1.9: `macos-latest` (arm64) for both macOS targets | Both macOS jobs never got a runner (two attempts, 15 min each) | §16.2 |
| v1.11 | 2026-12-23 | M10b: PyPI packaging (wheels for 8 platforms, sdist, `python -m scopic`); npm launcher and 6 platform packages without a glibc/musl split; `stage.sh`; ship refuses cancelled checks | §16.3 excerpt; §16.4 8 platform packages with `libc` | Wheel and sdist built and run locally; npm packages packed, installed and run locally | §16.3, §16.4 |
| v1.12 | 2026-12-24 | M10c: publish jobs behind the `release` environment (PyPI by OIDC; npm and crates.io by OIDC with a first-release secret fallback), `promote`, `verify`; `cargo xtask publish-crates`; smoke tests from the archives; `scopic-cli` crate README and metadata | §16.5 retrying script; §16.6 licence files in crates; §16.7 staging indexes | Smoke script run locally against a single-file build; crate dry run of all 14 crates | §16.5, §16.6, §16.7 |
| v1.13 | 2026-12-24 | Dev server: `Host` allowlist (421) and `WebSocket` `Origin` check, found in the pre-release review | §14.2 checks assumed in place | Unit tests for the allowlist; live test: foreign `Host` gets 421 without the session token, foreign `Origin` cannot open the socket | §14.2 |
| v1.14 | 2026-12-24 | Editorial: neutral examples instead of private project names; `[build].output`, `strict`, `single_file_name` applied (default `index.html`); hidden `--root` flag removed | §3.2 keys in effect; §11.1 `<map_slug>.scopic.html` | CLI test of the three keys | §3.2, §11.1, §18 |
| v1.15 | 2026-12-24 | crates.io publishing deferred (install from Git); GitHub Pages live demo; showcase as a release asset; CHANGELOG curated, development history in `docs/DEVELOPMENT_LOG.md` | §16.5 publish in v0.1; §18 criterion 6 | actionlint; Pages build runs on its pull request | §16.5, §18 |
| v1.16 | 2026-12-24 | Pull-request dry runs without macOS jobs (matrices from job `plan`); `stage.sh` skips missing archives on pull requests; one e2e retry on CI | v1.10: Intel macOS runners have capacity; every dry run builds all targets | `x86_64-apple-darwin` never got a runner, three attempts in PR #54; live-update e2e flaked once | §16.2, §16.4, §17.4 |
| v1.17 | 2026-12-24 | Transition guard (longest animation + 250 ms) and settle on `animate()` errors; `@mobile` e2e on WebKit iPhone | §12.6.6: `finished` always resolves | Zoom stopped responding after the first zoom-in on an iPhone; unit tests for both paths; `@mobile` row passes in Chromium phone emulation (WebKit runs in CI) | §12.6.6, §17.4 |
| v1.18 | 2026-12-24 | MG-7: first frame skipped, slow = over 32 ms and over 2× the median frame; degrade after 2 janky zooms in a row | v1.4: any frame over 32 ms is slow; one janky zoom degrades | iPhone: only the first transition after a load animated (30 Hz rAF in Low Power Mode, layout in the first frame); unit tests for both rules | §12.6.9 |
| v1.19 | 2026-12-24 | Live demo = ScOpic's own map (root), showcase under `heat/`; top bar shows the map title once; v1.18 fix confirmed on the owner's iPhone (every transition animates) | v1.15: the showcase is the live demo; the top bar always shows the map title | The map of the tool explains the tool; title duplicated on the showcase; stale lock entries seen | §12.2, §12.6.9, §16.5 |
| v1.20 | 2026-12-24 | Phone top bar: one row, current Port only (plus the root when it replaces the map title) | v1.19: the top bar wraps | Owner's review of the live demo on a phone | §12.2 |
| v1.21 | 2026-12-24 | `check --baseline` drops entries of removed anchors (only without errors); `CompileOutput.anchor_keys` | v1.19: stale entries stay | Rewriting the self-map left two entries behind | §7.7, §16.5 |
| v1.22 | 2026-12-24 | npm without `NPM_TOKEN`: platform names reserved with placeholders; npm connections made on release day (48 h validation); Environment `release` and PyPI publisher in place | v1.12: first npm release with a temporary repository secret | Keep every registry token out of GitHub | §16.7 |
| v1.23 | 2026-12-24 | npm platform packages `@scopic-cli/<platform>`; launcher error names the Git install | v1.8: `scopic-cli-<platform>` | npm spam filter refuses the unscoped win32 names | §16.4 |
| v1.24 | 2026-12-25 | Release day: npm tarballs by `./` path, `npm publish --dry-run` in dry runs, failed publishes fixed by the next patch version, `verify` waits 20 min for npm; 0.1.1 first full release | v1.12: dry runs cover the release path; 5-min npm wait | v0.1.0 `publish-npm` failed (npm 12 `EALLOWGIT`); npm served one package 12 min late | §16.7 |
| v1.25 | 2026-12-25 | `init` picks anchors the resolver finds uniquely, once per module; README seeding handles wrapped and reference links; `SCOP-A511` implemented | v1.3: `init` output passes `check`; A511 specified only | 4 of 15 public repositories failed `check --deny warnings` right after `init` | §5.8, §7.1 |

---

*End of `CORE_ARCHITECTURE.md` — v1.4, LOCKED 2026-12-13, amended 2026-12-14 (D-02a), 2026-12-21 (D-12; v1.3 scaffold tracking).*
