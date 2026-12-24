# ScOpic — Product Blueprint

| Field | Value |
| --- | --- |
| **Document** | `PRODUCT_BLUEPRINT.md` |
| **Status** | 🔒 **LOCKED** — v2.2 |
| **Date locked** | 2026-12-13 |
| **Last amended** | 2026-12-24 — v2.2: editorial, before the first public release (owner, neutral examples; no decision changed; §0.4). Earlier: 2026-12-21 — v2.1: D-12 Diagram Portals (§0.3: additive). Earlier: 2026-12-14 — v2.0: D-02 superseded by D-02a (§0.3: reversal of a locked decision) |
| **Phase** | Phase 1 — Product Definition (complete) |
| **Next document** | `CORE_ARCHITECTURE.md` (Phase 2 — Core System Architecture & Rust/TS Engineering) |
| **Owner** | Saeed Oveisi |
| **License of the product** | MIT OR Apache-2.0 (dual) |

---

## Table of Contents

0. [How to Use This Document](#0-how-to-use-this-document)
1. [Decision Log (Locked)](#1-decision-log-locked)
2. [Identity, Naming & User-Visible Conventions](#2-identity-naming--user-visible-conventions)
3. [Problem Statement & Vision](#3-problem-statement--vision)
4. [Positioning & Core Pillars](#4-positioning--core-pillars)
5. [The 10x Moments](#5-the-10x-moments)
6. [Competitive Stance](#6-competitive-stance)
7. [Personas & Core Workflows](#7-personas--core-workflows)
8. [Authoring Model: MyST-Compatible Markdown](#8-authoring-model-myst-compatible-markdown)
9. [Graph Topology & Motion Semantics](#9-graph-topology--motion-semantics)
10. [Map Storage Modes: In-Repo & External](#10-map-storage-modes-in-repo--external)
11. [The Golden Path: First 10 Minutes](#11-the-golden-path-first-10-minutes)
12. [Explicit Anti-Goals & Motion Guardrails](#12-explicit-anti-goals--motion-guardrails)
13. [Domain Vocabulary (Canonical)](#13-domain-vocabulary-canonical)
14. [Non-Functional Product Requirements](#14-non-functional-product-requirements)
15. [Phased Roadmap: v0.x → v1.0 → v2 → Ecosystem](#15-phased-roadmap-v0x--v10--v2--ecosystem)
16. [Future Architectural Hooks (Binding Inputs to Phase 2)](#16-future-architectural-hooks-binding-inputs-to-phase-2)
17. [Risks & Mitigations](#17-risks--mitigations)
18. [Success Metrics](#18-success-metrics)
19. [Handoff to Phase 2: Questions `CORE_ARCHITECTURE.md` Must Answer](#19-handoff-to-phase-2-questions-core_architecturemd-must-answer)
20. [Appendix A — External References](#appendix-a--external-references)

---

## 0. How to Use This Document

### 0.1 Authority

- This document is the **single source of truth** for *what* ScOpic is, *who* it serves, and *what it refuses to be*.
- `CORE_ARCHITECTURE.md` and every later design document **MUST** comply with it. If an architectural decision conflicts with this blueprint, the conflict is escalated and resolved by amending the blueprint through the Decision Log (§1). Silent deviation is not allowed.
- This document deliberately contains **no system architecture, crate layouts or code**. Syntax examples in §8 describe the **user-facing authoring surface**, not implementation.

### 0.2 Normative Language

| Keyword | Meaning |
| --- | --- |
| **MUST / MUST NOT** | Absolute requirement or prohibition |
| **SHOULD / SHOULD NOT** | Strong default; deviation requires a recorded justification |
| **MAY** | Optional; left to design discretion |

### 0.3 Change Control

1. Propose the change as a new Decision Log entry with status `PROPOSED`.
2. State which sections are affected and why.
3. On acceptance, mark it `LOCKED`, update the affected sections, and bump the document version (`v1.0 → v1.1` for additive changes; `v2.0` for anything that reverses a locked decision).

### 0.4 Status of This Document (added v2.2)

- This is a **design document**: it states where ScOpic is going, not what a given release does. Features of later stages (§15: Trails, citations, search, the GitHub Action, …) are not in v0.1. What a release supports is in the README, the user guide and `CHANGELOG.md`.
- **v2.2 (2026-12-24), editorial only:** before the first public release the Owner field was set to the project's copyright holder, and the persona and authoring examples were made generic (they had named private research projects). No decision, requirement or rule changed.

---

## 1. Decision Log (Locked)

| ID | Decision | Status | Rationale |
| --- | --- | --- | --- |
| **D-01** | **Name & distribution.** Brand **ScOpic** (stylized CamelCase). CLI binary **`scopic`**. Packages: `scopic` on GitHub, PyPI (`pipx install scopic`), npm (`npx scopic`); **`scopic-cli`** on crates.io (fallback: `scopic-map`), both delivering the `scopic` binary. | 🔒 LOCKED | The crates.io name `scopic` is already taken by an unrelated tool (a terminal Git/Jujutsu diff viewer, checked 2026-12-13). `scopic` was free on npm and PyPI on that date. GitHub org availability still needs checking. |
| **D-02** | ~~**Configuration directory** is `.scop/` with the project config at `.scop/scop.toml`.~~ | ⛔ SUPERSEDED by D-02a (2026-12-14) | Short, hidden, unambiguous, and branded. |
| **D-02a** | **Configuration directory** is `.scopic/`, holding the project config `.scopic/scop.toml` and lockfile `.scopic/scop.lock`. The file names keep the short `scop` stem, matching the `SCOP-*` diagnostic prefix. **Affects:** D-04, §2.1, §2.3, §2.4, §10.1, §11, §13, §14 (NFR-13), §16 (H-13), §19. | 🔒 LOCKED (2026-12-14) | `.scop/` is one letter away from `.scope/`, which existing Rust developer tools already use as their per-repo config directory (`dev-scope`, `scope-cli`), so typos and visual confusion are likely. `.scopic/` matches the binary name `scopic` (as `.cargo/` matches `cargo`), so it explains itself. There are no published maps yet, so no migration is needed. |
| **D-03** | **Markdown dialect** is **MyST-compatible Markdown**: `$…$` / `$$…$$` math, equation labels and cross-references, BibTeX citations, and the MyST directive/role syntax for ScOpic-specific constructs (portals, code anchors, plots). | 🔒 LOCKED | Zero-friction adoption for the scientific and Jupyter Book / MyST community; avoids inventing a private dialect. |
| **D-04** | **Map storage flexibility.** Both **in-repo maps** (default: `.scopic/` inside the project) and **external maps** (`scopic serve --map ./my-map --repo ./target-repo`) are first-class. | 🔒 LOCKED | Lets users map third-party repositories they do not own (study, review, teaching). |
| **D-05** | **Graph topology & motion semantics.** A strict **containment tree** (every non-root Port has exactly one canonical parent) + **typed cross-links** (lateral *teleport* transition, visually distinct from zoom) + **Trails** (ordered presentation paths). | 🔒 LOCKED | Zoom-out always has an unambiguous target; zoom always means "into a part of"; relations never masquerade as containment. |
| **D-06** | **License:** dual **MIT OR Apache-2.0**. | 🔒 LOCKED | Standard Rust-ecosystem convention; maximally permissive for academic and industrial adoption. |
| **D-07** | **Authored over generated.** The auto-generated map is a **scaffold** only. The product's value lies in the **human-authored abstraction hierarchy**. | 🔒 LOCKED | Auto-generation is being commoditised by AI wiki tools; a file-tree-derived map reproduces the problem ScOpic exists to solve. |
| **D-08** | **No free-form canvas.** Layout is computed. Authors give *hints* (order, grouping, emphasis), never coordinates. | 🔒 LOCKED | Free placement causes canvas entropy and layout maintenance burden. |
| **D-09** | **Local-first, zero-server.** v1 requires no account, no server, no network, and no LLM. Exported bundles run fully offline. | 🔒 LOCKED | Zero-friction adoption; trust; longevity of research artifacts. |
| **D-10** | **Drift detection is core, not optional.** `scopic check` is a v1.0 must-have. | 🔒 LOCKED | Without it, maps rot like every other kind of documentation and the product's central promise fails. |
| **D-11** | **Tech direction:** Rust core CLI/engine + lightweight embedded TypeScript web shell. | 🔒 LOCKED (direction only) | Single static binary, speed, portability. Details are deferred to `CORE_ARCHITECTURE.md`. |
| **D-12** | **Diagram Portals.** A node of a `{diagram}` MAY be declared a **portal** to a Port. Clicking the node **zooms into** that Port, emerging from the node's box; zooming out shrinks the Port back into the same box. A diagram portal is a containment edge exactly like a `{portal}` card (D-05): it takes part in canonical-parent inference, and a node pointing at a non-child is a **teleport**. The child Port may hold its own diagram with its own portals, so diagrams nest to any depth. The diagram itself stays **authored** diagram-as-code (D-07, D-08); ScOpic does **not** generate diagrams from code (no call-graph extraction, §9.4 Rejected). Every diagram portal is also listed as an ordinary link below the diagram, so keyboard, screen-reader, reduced-motion and not-yet-rendered paths keep working. **Affects:** §5 (`{diagram}` row), D-05 (one more containment-edge source), `CORE_ARCHITECTURE.md` §0.2, §4.4, §5.3, §6.5.5, §12.6, §14.4, §15, §18, §20. | 🔒 LOCKED (2026-12-21) | **Before:** diagrams were read-only pictures (v2.0, §5 `{diagram}` row "rendered read-only"); zoom started only from portal cards. **Why changed:** a system overview is naturally a diagram, and "click a box → zoom into that part → see its own diagram" is the core ScOpic promise (semantic zoom) applied to the most common overview form. **Assumed:** authors already write Mermaid/Graphviz/D2/SVG overviews; node ids are stable enough to be referenced (the same assumption as symbol paths for anchors). **Kept:** no diagram editor (§9.4), no free-form canvas (D-08), Mermaid still runs with `securityLevel: "strict"` (no click callbacks: the shell attaches navigation itself). |

---

## 2. Identity, Naming & User-Visible Conventions

### 2.1 Identity

| Item | Value |
| --- | --- |
| **Brand name** | **ScOpic** — always written with a capital S and a capital O in prose, titles, and logos |
| **Meaning** | *-scopic* as in micro**scopic** / tele**scopic**: one instrument for every scale of understanding, from the system overview down to a single line of code |
| **Tagline (working)** | *Zoom into how your code is understood.* |
| **CLI binary** | `scopic` (always lowercase) |
| **Node unit** | **Port** |
| **Config directory** | `.scopic/` |
| **Config file** | `.scopic/scop.toml` |
| **Exported artifact** | **Bundle** (a static folder) or **Single-file Bundle** (`*.scopic.html`) |

### 2.2 Distribution Channels

| Channel | Package name | Install command | Audience |
| --- | --- | --- | --- |
| PyPI | `scopic` | `pipx install scopic` (or `pip install scopic`) | Researchers, Python/Jupyter users. **Primary for Persona A.** |
| npm | `scopic` | `npx scopic init` | JS/TS developers, docs engineers |
| crates.io | `scopic-cli` (fallback `scopic-map`) | `cargo install scopic-cli` | Rust developers |
| GitHub Releases | `scopic` | Prebuilt static binaries + install script | Everyone; CI pipelines |
| Homebrew / Scoop / AUR / conda-forge | `scopic` | *Planned (v1.x)* | Platform-native users; conda-forge matters for HPC/scientific users |

**Rules**

- Every channel **MUST** deliver the **same `scopic` binary** with identical behaviour and version number.
- The PyPI and npm packages are thin wrappers that ship or fetch the native binary; they **MUST NOT** require a Rust toolchain on the user's machine.

### 2.3 CLI Command Surface (user-facing, v1 scope)

| Command | Purpose |
| --- | --- |
| `scopic init` | Detect the project and generate a scaffold map in `.scopic/` |
| `scopic serve` | Local live-preview server with hot reload that keeps the zoom position |
| `scopic build` | Export a static Bundle (`--single-file` for one self-contained HTML file) |
| `scopic check` | Validate the map: drift detection, broken portals/links/anchors, topology rules |
| `scopic serve --map <dir> --repo <dir>` | External map mode (see §10) |

Commands added later (e.g. `scopic draft`, `scopic diff`, `scopic trail`) are introduced through the roadmap (§15) and **MUST** follow the same verb-first, no-config-required style.

### 2.4 User-Visible File Conventions (illustrative — exact layout finalised in Phase 2)

```text
my-project/
├── src/ …                    # the user's real code (never modified by ScOpic)
├── paper/ …                  # LaTeX, .bib
├── results/ …                # plots, data
└── .scopic/
    ├── scop.toml             # project configuration (format_version, sources, options)
    ├── index.md              # the Root Port
    ├── theory.md             # a Port with no directory behind it
    ├── solver/
    │   ├── index.md
    │   └── assembly.md
    └── trails/
        └── group-meeting.md  # a Trail
```

**Invariants**

- Every Port is a **plain MyST Markdown file** with YAML frontmatter that is readable and editable in any text editor.
- `.scopic/` **MUST** be fully Git-diffable and merge-friendly (text only, stable ordering, no binary state).
- ScOpic **MUST NOT** write outside `.scopic/` (or outside the external map directory) except when explicitly building to a user-specified output path.

---

## 3. Problem Statement & Vision

### 3.1 The Recurring Friction

Researchers and developers working on complex computational codebases (numerical solvers, scientific pipelines, multi-language repositories) have no good medium for explaining **how a system is understood**:

| Existing medium | Failure mode |
| --- | --- |
| **File trees** | Organise code for the compiler and build system, not for human mental models |
| **Linear slides** (PowerPoint, Slidev, Gamma) | Flatten hierarchical systems into disconnected pages and destroy spatial context |
| **Infinite canvases** (Prezi, Excalidraw, Obsidian Canvas) | Become flat and messy as projects grow, and drift out of sync with real source code |
| **IDE code-graph tools** | Understand syntax only; cannot weave mathematical theory (LaTeX), research narrative, and results alongside the code |
| **Docs generators** (Sphinx, MkDocs, rustdoc) | Page-oriented with no spatial context; code is usually copied rather than live |
| **AI-generated wikis** | Unverified, flat pages, hosted, with no theory layer and no authorial voice |

### 3.2 Vision Statement
>
> **ScOpic turns any codebase into a zoomable map of how it is understood**, a hierarchy of focused views where theory, narrative, live source code and results live together. You can explore it at every scale without ever losing the big picture, verify it against the real code, and share it anywhere as a single file.

### 3.3 Strategic Horizon

- **Pragmatic start:** v1 must feel effortless, lightweight and indispensable for a **solo researcher or developer**.
- **Long horizon:** the same core must naturally grow into a standard tool for **technical documentation, interactive papers, team onboarding, and open-source showcase portals**, without becoming bloated enterprise software.

### 3.4 The Core Bet
>
> A **hierarchy of human-authored explanations**, **bound to live source code**, that **detects when the code has changed underneath it**, delivered with **motion that encodes containment**.

---

## 4. Positioning & Core Pillars

### 4.1 Positioning Statement
>
> For **researchers and engineers who maintain complex computational code**, **ScOpic** is a **file-based, language-agnostic explorer** that turns a repository into a **zoomable map of understanding**, where theory, narrative, code and results are nested in one navigable hierarchy.
> **Unlike** docs generators, it keeps spatial context. **Unlike** canvases, it stays tied to the real source. **Unlike** AI wikis, it is authored, verified and portable.

### 4.2 The Three Pillars

| # | Pillar | Promise to the user | Product mechanism |
| --- | --- | --- | --- |
| **P1** | **Context is never lost** | "I always know where I am relative to the whole." | Semantic zoom transitions that show containment (the parent visibly shrinks into its card); breadcrumb and zoom stack; history-aware back navigation; reload that never resets position |
| **P2** | **The map cannot silently lie** | "If the code changed, the map tells me." | Symbol-anchored live code slices; drift detection; `scopic check` locally and in CI; visible drift badges in the preview |
| **P3** | **Theory ⇄ code are first-class neighbours** | "An equation and its implementation are one click apart, both ways." | Equation labels bound to code anchors (`Eq. (12) ⇄ assemble_galerkin()`); bidirectional navigation; term-level highlighting (v1.x) |

### 4.3 Supporting Principles

| Principle | Implication |
| --- | --- |
| **Plain files over databases** | Every piece of authored state is a text file in Git |
| **Interoperate, don't replace** | Link to API docs, accept MyST, embed diagram-as-code, ingest notebooks and plots |
| **Portable artifacts outlive tools** | A Bundle opened in 10 years in a browser with no network must still work |
| **Scaffold, then author** | Generation gives a starting point; humans give meaning |
| **Motion has meaning** | Every transition communicates a relationship; none is decorative |

---

## 5. The 10x Moments

### 5.1 The Reader's 10x Moment (P1 + P3)
>
> A reader opens a single HTML file attached to a paper. They click on the discretised momentum equation. The view zooms into the 14 lines of Rust that assemble that operator, with each term highlighted next to its matching LaTeX term. They zoom out twice and are back at the solver overview, still oriented.

**Why no alternative delivers this:** READMEs are flat; Sphinx/MkDocs copy code and lose spatial context; Jupyter Book is a linear narrative; Obsidian has no code binding; AI wikis have no theory layer and no verified link.

### 5.2 The Author's 10x Moment (P2)
>
> Six months later the function gets refactored. `scopic check` reports:
> *"Port `galerkin-assembly`: anchor `assemble_galerkin` moved and changed (body hash differs). Explanation may be stale."*

**Why it matters:** this is what makes a map **worth maintaining**. Without it, every map decays like Prezi decks and Excalidraw boards do.

### 5.3 The Presenter's 10x Moment (Mode C)
>
> During a group meeting, a supervisor asks: *"How is the wall boundary condition applied?"* The presenter leaves the Trail, zooms into the boundary-condition Port, shows the equation next to its code, and presses one key to return to the exact Trail step where they left off.

**Why slides fail here:** slides cannot leave the linear path without losing the thread.

### 5.4 The Explorer's 10x Moment (External Maps, D-04)
>
> A student studying a large third-party CFD library builds a personal external map with `scopic serve --map ./notes --repo ../the-library` and shares it as a single file with their lab. The library's repository is never touched.

---

## 6. Competitive Stance

### 6.1 Landscape

| Tool | What it does well | Where it falls short for this job | ScOpic's stance |
| --- | --- | --- | --- |
| **README** | Zero friction; always present | Linear and flat; no hierarchy; no live code | **Seed:** README content seeds the Root Port at `init` |
| **Sphinx / MkDocs / rustdoc / Doxygen** | API reference; versioned docs sites | Page-oriented; no spatial context; code copied, not live | **Complement:** link out to API reference; never replace it |
| **Jupyter Book 2 / MyST** | Computational narratives; publication-quality output; strong scientific community; Jupyter Book 2 (released Nov 2025) is built on the MyST Document Engine | Linear narrative (a book); code lives in cells, not in the real repository structure | **Interoperate:** MyST-compatible dialect (D-03) so the community adopts ScOpic with near-zero friction |
| **Obsidian (+ Canvas)** | Personal knowledge linking; file-based | No code awareness; canvas drifts and becomes messy | **Inherit** the file-based ethos; **reject** the free canvas (D-08) |
| **DeepWiki-style AI wikis** (DeepWiki, DeepWiki-Open, Litho/deepwiki-rs, CodeWiki) | Instant generation; auto-generated Mermaid diagrams; Q&A | Unverified; hosted; flat pages; no theory layer; no authorial voice | **Contain:** an LLM may *draft* Ports via an optional plugin (v2); never the core (D-07, D-09) |
| **CodeSee / CodeTour** | Codebase maps; guided tours | CodeSee was team SaaS; it was acquired by GitKraken (2024) and shut down its standalone commercial operations | **Lesson:** the team-SaaS code-map market is hard. ScOpic wins first as an **open, local-first tool** |
| **Prezi / impress.js / reveal.js** | Zoom-based or slide-based presentation | Not bound to code; zoom is decorative, not semantic | **Absorb** the presentation use case through Trails (Mode C), with motion that has meaning |
| **IDE code graphs (call graphs, dependency viewers)** | Precise syntax relationships | Syntax only; no narrative, math or results; tied to one IDE | **Complement:** editor integrations reveal code in the map (v2), not the other way around |

### 6.2 Strategic Lessons

1. **Do not compete on auto-generation.** It is being commoditised. Compete on *authored + verified + theory-linked + portable*.
2. **Do not start as team SaaS.** Build adoption as an indispensable solo tool; team value emerges through Git (overlays, diff maps) later.
3. **Ride the MyST ecosystem.** A scientific author's existing Markdown, equations and citations should "just work".
4. **The portable single-file Bundle is the growth engine.** Every shared map is an advertisement ("Made with ScOpic").

---

## 7. Personas & Core Workflows

### 7.1 Persona A — **The Computational Researcher** (PRIMARY — design for this one first)

| Attribute | Description |
| --- | --- |
| **Profile** | PhD student or postdoc with a numerical solver (e.g. a spectral flow solver, or a simulation → post-processing → analysis pipeline), a paper draft in LaTeX with a `.bib`, and plots scattered across `results/` |
| **Environment** | Linux/macOS laptop; Python-centric tooling; possibly Rust/C++/Fortran kernels; Git; occasionally an HPC cluster |
| **Pain** | Cannot show *how equation (N) is implemented* without a screen-share of an IDE; supplementary material nobody reads; losing their own mental model after months away |

**Jobs to Be Done**

1. Explain to a supervisor or reviewer how equation (N) is implemented.
2. Produce reproducibility or supplementary material that people actually read.
3. Re-enter their own code after four months away, reading a map left by their past self.

**Workflow A1 — "Paper → Map"**

1. `scopic init` in the solver repository.
2. Root Port: problem statement and governing equations (math with labels; citations from the paper's `.bib`).
3. Child Ports: `Discretisation`, `Turbulence closure`, `Solver loop`, `Validation`.
4. Leaf Ports: equation blocks anchored to functions (`:implements:` bindings); interactive plots from `results/*.json`.
5. `scopic check` passes → `scopic build --single-file` → attach to the paper, thesis appendix, or Zenodo record.

**Success metric:** the supervisor understands the implementation **without opening an IDE**.

### 7.2 Persona B — **The Onboarding Maintainer** (SECONDARY)

| Attribute | Description |
| --- | --- |
| **Profile** | Lead of a research group's codebase or a mid-sized OSS project; multi-language (Python front-end, C++/Rust kernels, CUDA, build scripts) |
| **Pain** | Every new student or contributor needs weeks of hand-holding; tribal knowledge leaves with graduating students |

**Jobs to Be Done**

- Take a newcomer from *"cloned the repo"* to *"can make a correct change"* in days, not weeks.
- Preserve architectural knowledge across generations of contributors.

**Workflow B1 — "Repo → Guided Map"**

1. Architecture Root Port → subsystem Ports → *"where to change X"* leaf Ports.
2. **Trails** as guided tours (e.g. *"Follow one timestep through the code"*).
3. `scopic check` in CI keeps the onboarding map honest on every pull request.
4. The Bundle is published alongside the project's docs (static hosting such as GitHub Pages) and linked from the README badge.

**Success metric:** a newcomer's first pull request touches the right files.

### 7.3 Mode C — **Live Presentation** (a mode of Personas A and B, not a separate persona)

- The zoom stack doubles as a presentation path; a **Trail** is an ordered walk through Ports, played with arrow keys.
- **Use cases:** group meetings, thesis defence backup material, conference talks, architecture reviews.
- **Key differentiator over slides:** audience questions are answered by **zooming off-Trail and returning**, without losing the thread (§5.3).
- **Presentation affordances (v1.0):** full-screen mode, keyboard-only control, Trail progress indicator, "return to Trail" key; speaker view (v1.x).

### 7.4 Workflow D — **Map a Codebase You Do Not Own** (enabled by D-04)

- **Who:** Persona A or B studying, reviewing or teaching a third-party repository (a dependency, a reference implementation, a competitor's open-source solver).
- **Flow:** `scopic serve --map ./my-map --repo ../third-party-repo` → author Ports in `./my-map` → `scopic check --map ./my-map --repo ../third-party-repo` → `scopic build --single-file`.
- **Guarantees:** the target repository is **read-only** to ScOpic; the map records which repository and revision it was authored against (§10).

### 7.5 Anti-Persona

- Enterprise documentation teams, technical writers managing 500-page product manuals, and product managers drawing roadmaps.
- They are welcome as users, but they **MUST NOT steer v1 priorities**.

---

## 8. Authoring Model: MyST-Compatible Markdown

### 8.1 Principles

- Authored content **MUST** be **MyST-compatible Markdown** (D-03): a MyST user's existing knowledge (math, labels, cross-references, citations, directives, roles) transfers directly.
- ScOpic-specific constructs **MUST** use **standard MyST directive and role syntax**, never a private syntax.
- A Port file **SHOULD** degrade gracefully: viewed on GitHub or in a plain MyST renderer, it remains readable (ScOpic directives appear as fenced blocks, not as broken markup).
- ScOpic supports a **documented subset** of MyST. Unsupported MyST features **MUST** produce a clear warning, never silent corruption.

### 8.2 Supported MyST Features (v1 target)

| Feature | Syntax (MyST) | Notes |
| --- | --- | --- |
| Inline math | `$ a^2 + b^2 $` | KaTeX rendering |
| Display math | `$$ … $$` | KaTeX rendering |
| Labelled equations | `$$ … $$ (eq-momentum)` or the `{math}` directive with `:label:` | Labels are map-global identifiers |
| Equation references | `` {eq}`eq-momentum` `` | Clickable; jumps (teleports or zooms) to the Port holding the equation |
| Citations | `` {cite}`smith2020` `` and `[@smith2020]` | Resolved from BibTeX files declared in `scop.toml` |
| Admonitions | `` ```{note} `` / `` ```{warning} `` | Standard MyST |
| Figures & images | `` ```{figure} `` | Local assets are bundled |
| Cross-references | `` {ref}`label` `` | Within the map |
| Frontmatter | YAML at the top of the file | Port metadata (title, summary, ordering hints, canonical parent identity) |

### 8.3 ScOpic Directives & Roles (names LOCKED; options provisional until Phase 2)

| Construct | Kind | Purpose |
| --- | --- | --- |
| `{portal}` | Directive | A card that **zooms into a child Port** (containment) |
| `{anchor}` | Directive | A **live code slice** bound to a code symbol or region; MAY declare which equation it implements |
| `{plot}` | Directive | An interactive plot from a data/spec file (Plotly JSON, Vega-Lite) |
| `{embed}` | Directive | A sandboxed HTML embed (custom visualisations, exported notebook outputs) |
| `{diagram}` | Directive | Diagram-as-code (Mermaid, D2, Graphviz, SVG, `.excalidraw` files) rendered read-only; since v2.1 its nodes MAY be **portals** that zoom into child Ports (D-12) |
| `{port}` | Role | An inline **cross-link** to another Port (teleport) |
| `{sym}` | Role | An inline reference to a code symbol (hover preview, click to reveal its anchor) |

**Illustrative authoring example (user-facing surface only):**

````markdown
---
title: Galerkin Assembly
summary: How the weak form becomes a banded matrix.
---

The discretised momentum equation reads

$$
\mathbf{M}\,\dot{\mathbf{u}} + \mathbf{K}(\nu_t)\,\mathbf{u} = \mathbf{f}
$$ (eq-momentum)

Following {cite}`boyd2001`, the stiffness operator is assembled below.

```{anchor} src/solver/assembly.rs#assemble_galerkin
:implements: eq-momentum
:caption: Stiffness assembly
```

```{plot} results/convergence.json
:caption: Spectral convergence vs. number of modes
```

See also {port}`turbulence-closure` for how $\nu_t$ is computed.

```{portal} boundary-conditions
:summary: Wall and top-of-domain conditions
```
````

### 8.4 Code Anchor Semantics (product-level)

| Anchor target kind | Example | Robustness |
| --- | --- | --- |
| **Symbol** (preferred) | `src/solver/assembly.rs#assemble_galerkin` | Survives moves within a file and line shifts |
| **Qualified symbol** | `src/model.py#Solver.step` | Survives reordering of methods |
| **File region** (fallback) | `src/kernel.f90:L120-L158` | Fragile; `scopic check` warns when the content changes |
| **Whole file** | `scripts/run_case.sh` | For short files |

**Drift states reported by `scopic check` and shown in the preview:**

| State | Meaning | Default severity |
| --- | --- | --- |
| ✅ **Fresh** | Anchor resolves; content unchanged since last acknowledgement | — |
| 🔀 **Moved** | Symbol found at a new location; content unchanged | Info |
| ⚠ **Changed** | Symbol found; content differs from the acknowledged version | Warning |
| ❌ **Broken** | Symbol or file not found | Error |

The author **acknowledges** a changed anchor (marking the explanation as reviewed) through a deliberate action. The exact mechanism is defined in Phase 2.

### 8.5 Language Coverage (v0.x target)

Rust, C, C++, Python, TypeScript/JavaScript, **Fortran** (critical for scientific users). Additional languages arrive through the extractor plugin system (§15).

---

## 9. Graph Topology & Motion Semantics

### 9.1 Topology Rules (D-05)

| Rule | Statement |
| --- | --- |
| **T-1 Single root** | Every Map has exactly one **Root Port**. |
| **T-2 Canonical parent** | Every non-root Port has **exactly one canonical parent**. |
| **T-3 Acyclic containment** | The containment relation forms a **tree**. Cycles are invalid and **MUST** be reported by `scopic check`. |
| **T-4 Reachability** | Every Port **MUST** be reachable from the Root via containment. Orphans are reported by `scopic check`. |
| **T-5 Free cross-links** | **Typed cross-links** MAY point from any Port to any Port (including ancestors, descendants, and other subtrees). |
| **T-6 Portal integrity** | A `{portal}` pointing to a Port whose canonical parent is a *different* Port **MUST NOT** create a second containment edge. It renders as a **teleport card** (visually distinct) and `scopic check` reports it as a hint. |
| **T-7 Trails are paths, not structure** | Trails reference existing Ports in order; they never change topology. |

### 9.2 Cross-Link Types (v1 set; extensible)

| Type | Meaning | Example |
| --- | --- | --- |
| `see-also` | General relation | Closure model ↔ calibration data |
| `implements` | Code realises theory | Anchor Port → equation Port |
| `derives-from` | Theoretical derivation chain | Discrete form → continuous form |
| `uses` | Functional dependency | Time integrator → linear solver |
| `validates` | Evidence link | Validation plot → model Port |

Every cross-link type **MUST** be visually identifiable (icon/colour) and **MUST** use the teleport transition.

### 9.3 Navigation Operations & Motion Language

| Operation | Trigger (default) | Motion | Semantics |
| --- | --- | --- | --- |
| **Zoom in** | Click a portal card; `Enter` on a focused card | The card expands into the full Port; the parent recedes | Go **into a part of** the current Port |
| **Zoom out (Up)** | Scroll/pinch out; `Backspace`/`U`; breadcrumb click | The current Port shrinks back into its card inside the **canonical parent** | Go to the **canonical parent**, always unambiguous (T-2) |
| **Teleport** | Click a cross-link / `{port}` role / `{eq}` reference | **Lateral** transition (slide/crossfade with a directional cue), never zoom | Go to a **related** Port elsewhere in the tree |
| **Back (History)** | Browser back; `Alt+←`; swipe back | Replays the inverse of the last transition | Return to the **previously viewed** Port, whatever the relation |
| **Trail step** | `→` / `←` in Trail mode | The transition matching the relation between consecutive Ports (zoom if containment, teleport otherwise) | Advance along the ordered path |
| **Return to Trail** | Dedicated key (e.g. `T`) | Teleport back to the last Trail step | Resume the presentation after a detour |
| **Jump to Root** | `Home` | Fast zoom-out through ancestors | Re-establish the big picture |

**Critical distinction:** **Up** (go to the canonical parent) and **Back** (go to the previously viewed Port) are **different operations** and **MUST** both exist. After a teleport, *Back* returns to the origin while *Up* goes to the target's own parent.

### 9.4 Breadcrumb & Orientation

- A breadcrumb showing the **containment path** (Root → … → current) **MUST** always be visible.
- After a teleport, the breadcrumb **MUST** update to the target's containment path, so the user always knows where they actually are.
- A **minimap** of the containment tree is an optional v1.x orientation aid.

### 9.5 Trails

- A Trail is an **ordered list of Ports** (optionally with per-step notes and focus targets such as a specific anchor or equation).
- Trails are stored as plain files (§2.4) and are Git-diffable.
- Multiple Trails per Map are supported (e.g. `onboarding`, `group-meeting`, `defence`).
- Trail mode **MUST** allow detours and **MUST** offer *Return to Trail*.

---

## 10. Map Storage Modes: In-Repo & External

### 10.1 Modes (D-04)

| Aspect | **In-Repo Map** (default) | **External Map** |
| --- | --- | --- |
| Location | `<repo>/.scopic/` | Any directory, e.g. `./my-map/` containing `scop.toml` |
| Invocation | `scopic serve` (inside the repo) | `scopic serve --map ./my-map --repo ./target-repo` |
| Ownership | The map ships with the code | The map is owned by the reader; the target repo is someone else's |
| Versioning | Same Git history as the code | Its own Git history, independent of the target |
| Typical persona | A (own solver), B (own project) | Workflow D (study, review, teaching) |

### 10.2 Requirements Common to Both Modes

- **R-M1** The same Port format, directives, topology rules and commands apply in both modes.
- **R-M2** Anchors are expressed **relative to the target repository root**, so a map can move between modes without rewriting anchors.
- **R-M3** `build`, `check` and `serve` accept `--map` and `--repo` uniformly.

### 10.3 Requirements Specific to External Maps

- **R-E1 Read-only target:** ScOpic **MUST NEVER** write to the target repository.
- **R-E2 Target identity & pin:** the external map **MUST** record the target repository's identity (e.g. remote URL) and the **revision** it was authored against, so drift is meaningful and reproducible.
- **R-E3 Revision mismatch warning:** if the provided `--repo` is at a different revision than the pinned one, ScOpic **MUST** warn and **SHOULD** show the drift that results.
- **R-E4 Licence awareness:** when a Bundle embeds code slices from a repository the author does not own, `scopic build` **SHOULD** detect the target's licence and display a notice that redistribution of excerpts is subject to it. ScOpic never blocks the build; the responsibility stays with the author.

---

## 11. The Golden Path: First 10 Minutes

| Minute | User action | What ScOpic does | Emotional target |
| --- | --- | --- | --- |
| **0:00** | Opens a `*.scopic.html` attached to a paper, or clicks a **"🔭 Explore as map"** badge in a README | Renders instantly, no server; zooms into a Port | *"Wait — what is this?"* |
| **0:30** | Clicks **"Made with ScOpic → map your repo"** | Shows one install line per ecosystem: `pipx install scopic` · `npx scopic` · `cargo install scopic-cli` · prebuilt binary | *"One binary, nothing to configure."* |
| **1:00** | `cd my-solver && scopic init` | Detects languages and extracts symbols; finds `README.md`, `docs/`, `*.tex`, `*.bib`, `*.ipynb`, `results/`; writes `.scopic/scop.toml`, a Root Port seeded from the README, and one scaffold Port per top-level module | *"It already knows my project."* |
| **1:30** | `scopic serve` | Opens the browser with live reload; Root Port shows README-derived prose and portal cards | First zoom: *"Oh — that's smooth."* |
| **3:00** | Zooms into `solver/` | Shows auto-listed key symbols as live code slices; a banner reads *"Your map skeleton — now make it yours."* | *"Useful — but it's still the file tree."* (expected; this is the scaffold) |
| **4:00** | Creates `.scopic/theory.md`, a Port **with no directory behind it** | A new portal card appears on the Root | *"I can organise this the way I think."* |
| **5:30** | Writes a labelled `$$ … $$ (eq-momentum)` and an `{anchor}` with `:implements: eq-momentum` | Saving hot-reloads **without losing the zoom position**; equation and code appear side by side, bidirectionally linked | ⭐ **The aha moment** |
| **7:30** | Adds `{plot} results/profiles.json` to the Validation Port | Interactive plot renders inline | *"My results live next to the code that made them."* |
| **8:30** | Renames a function in their editor | The preview shows a ⚠ / ❌ drift badge on the affected Port | *"It's watching my back."* |
| **9:30** | `scopic build --single-file` | Writes `my-solver.scopic.html` (self-contained, offline) | *"I can email this to my supervisor right now."* |

### 11.1 Golden Path Rules

| ID | Rule |
| --- | --- |
| **G-1** | Every step works **offline**. |
| **G-2** | No step requires an **account**, a **hand-written config file**, or an **LLM key**. |
| **G-3** | `scopic init` completes in **< 3 s** on a 50k-LOC repository. |
| **G-4** | Live reload **MUST NEVER reset the zoom stack or scroll position**. |
| **G-5** | Errors (broken anchor, bad directive) render **inline in the Port** with a precise file/line reference; the server never crashes on bad content. |
| **G-6** | `init` is **idempotent and non-destructive**: re-running it never overwrites authored Ports. |
| **G-7** | The first exported single-file Bundle **MUST** open correctly by double-click in current Chrome, Firefox, Safari and Edge. |

---

## 12. Explicit Anti-Goals & Motion Guardrails

### 12.1 Rejected Features

| ❌ Rejected | Reason | ✅ What ScOpic does instead |
| --- | --- | --- |
| **Free-form canvas / drag-to-position** | Prezi/Excalidraw entropy; layout becomes a maintenance burden | Computed layout; authors give only ordering, grouping and emphasis hints (D-08) |
| **In-app code editing** | Turns the product into an IDE | "Open in `$EDITOR`" links; VS Code / Neovim "reveal in map" (v2) |
| **Rich-text block editor (WYSIWYG)** | Turns the product into Notion | Plain MyST Markdown in any editor, with live preview |
| **Built-in diagram editor** | Turns the product into draw.io | *Embed* diagram-as-code: Mermaid, D2, Graphviz, SVG, `.excalidraw` files |
| **Hosted SaaS, accounts, cloud sync (v1)** | Breaks zero-friction adoption; repeats CodeSee's business risk | Static Bundles; **Git is the sync and collaboration layer** (D-09) |
| **Mandatory LLM** | Cost, nondeterminism, trust | Optional `scopic draft` plugin (v2); output is always marked as a draft |
| **Real-time multiplayer** | Heavy infrastructure for a solo-first tool | Git-based review Overlays (v2) |
| **Deep semantic analysis (call graphs, type inference)** | Per-language rabbit hole | Syntax-level symbol extraction in v1; optional LSP resolver later |
| **Per-element slide animations, theme marketplace** | Turns the product into PowerPoint | One motion language: zoom = containment, teleport = relation |
| **Replacing API reference docs** | rustdoc / Sphinx / Doxygen already do it well | Link out; MAY ingest their indices later |
| **Proprietary storage format** | Lock-in destroys trust in OSS and academia | MyST Markdown + YAML frontmatter + a versioned, documented interchange format |
| **Telemetry by default** | Erodes trust; often forbidden in research and industry settings | No telemetry. Any future telemetry is strictly opt-in |
| **Modifying the user's source code** | Violates trust and the read-only principle | ScOpic writes only inside the map directory and user-chosen output paths |

### 12.2 Motion Guardrails (protecting the signature feature)

| ID | Guardrail |
| --- | --- |
| **MG-1** | Every transition completes in **≤ 300 ms** and is **interruptible** (new input cancels it immediately). |
| **MG-2** | `prefers-reduced-motion` **MUST** switch all transitions to a short crossfade with no scaling. |
| **MG-3** | **Full keyboard navigation** for every operation in §9.3; visible focus indicators. |
| **MG-4** | Zoom **MUST encode containment only**. It is never used as decoration. |
| **MG-5** | Cross-links **MUST** use the lateral **teleport** transition so users never confuse *inside* with *related*. |
| **MG-6** | Transitions **MUST NOT** block reading: the target content is readable at the end of the transition with no extra delay. |
| **MG-7** | Motion **MUST** remain smooth on a mid-range laptop's integrated GPU with large Ports (long code slices, plots). If it cannot, ScOpic degrades to crossfade rather than stutter. |
| **MG-8** | Screen readers announce navigation events in words (e.g. "Entered *Galerkin Assembly*, inside *Solver*"). |

---

## 13. Domain Vocabulary (Canonical)

These terms are **binding** across all documents, code, CLI output and UI text.

| Term | Definition |
| --- | --- |
| **ScOpic** | The product (brand). |
| **`scopic`** | The CLI binary. |
| **Map** | One complete, self-consistent graph of Ports describing one target repository (or one body of knowledge). |
| **Port** | A focused node of the Map: one MyST Markdown file with frontmatter, rendered as an isolated view. |
| **Root Port** | The single top-level Port of a Map. |
| **Canonical Parent** | The one Port that contains a given Port in the containment tree; the target of *Zoom out*. |
| **Containment Tree** | The tree formed by canonical parent relations. |
| **Portal** | A card inside a Port that **zooms into** a child Port (containment edge). |
| **Teleport Card** | A portal-like card whose target is *not* a child; navigates via teleport (§9.1 T-6). |
| **Cross-link** | A typed, non-containment relation between two Ports; navigated via teleport. |
| **Teleport** | The lateral transition used for cross-links and references. |
| **Anchor** | A binding from Port content to a code symbol, file region, equation label or data file. |
| **Live Slice** | The rendered, current content of a code anchor. |
| **Drift** | A difference between an anchor's current target and its acknowledged state (Moved / Changed / Broken). |
| **Acknowledge** | The author's deliberate action confirming that a Port's explanation is still valid after its anchor changed. |
| **Trail** | An ordered path through Ports, used for presentations and guided tours. |
| **Overlay** | A separate annotation layer (review comments, diff markers) that never mutates Ports. *(v2)* |
| **Scaffold** | The auto-generated initial Map produced by `scopic init`. |
| **In-Repo Map** | A Map stored in `.scopic/` inside the target repository. |
| **External Map** | A Map stored outside the target repository and pointed at it via `--repo`. |
| **Target Repository** | The codebase a Map's anchors resolve against. |
| **Bundle** | The static, server-free export of a Map (a folder). |
| **Single-file Bundle** | A Bundle inlined into one self-contained `*.scopic.html` file. |
| **Extractor** *(plugin kind)* | A component that understands a language or file format (symbols, metadata). |
| **Renderer** *(plugin kind)* | A component that renders a content type inside a Port. |

---

## 14. Non-Functional Product Requirements

| ID | Category | Requirement |
| --- | --- | --- |
| **NFR-1** | Performance | `scopic init` < 3 s on a 50k-LOC repository (G-3). |
| **NFR-2** | Performance | Save-to-preview update in `scopic serve` **SHOULD** feel instant (target < 200 ms for a single-Port edit). |
| **NFR-3** | Performance | Transitions ≤ 300 ms (MG-1). |
| **NFR-4** | Size | A typical single-file Bundle (≈ 50 Ports, KaTeX, a few plots) **SHOULD** stay within a few MB; ScOpic reports Bundle size and its largest contributors at build time. |
| **NFR-5** | Scale | Maps with **hundreds of Ports** and repositories of **≥ 1M LOC** **MUST** remain usable (lazy loading in the viewer; incremental work in the engine). |
| **NFR-6** | Offline | Every command and every Bundle works with **no network access** (D-09). |
| **NFR-7** | Portability | Linux, macOS and Windows are first-class for the CLI; Bundles run in all evergreen browsers. |
| **NFR-8** | Determinism | Identical inputs (map + target revision + ScOpic version) **SHOULD** produce byte-identical Bundles (important for reproducible research artifacts and CI caching). |
| **NFR-9** | Longevity | A Bundle **MUST** have no runtime dependency on external URLs or CDNs (unless the user explicitly opts into a CDN-backed build). |
| **NFR-10** | Privacy | No telemetry by default; nothing leaves the machine unless the user publishes it. |
| **NFR-11** | Security | Embedded HTML (`{embed}`) runs **sandboxed**; Bundles never execute arbitrary code with access to the viewer's origin beyond the sandbox. |
| **NFR-12** | Accessibility | Keyboard navigation, screen-reader announcements, reduced motion, sufficient colour contrast (MG-2, MG-3, MG-8). |
| **NFR-13** | Compatibility | `format_version` declared in `.scopic/scop.toml` from the first release; older maps are migrated explicitly, never silently. |
| **NFR-14** | Robustness | Bad content never crashes `serve`; errors surface inline (G-5). `check` exits non-zero on errors for CI use. |

---

## 15. Phased Roadmap: v0.x → v1.0 → v2 → Ecosystem

> Stages are defined by **exit criteria**, not calendar dates.

### 15.1 v0.x — **Core Loop** (the solo researcher)

| Area | Scope |
| --- | --- |
| Commands | `scopic init`, `scopic serve` (live reload, preserved zoom), `scopic build` (static folder + `--single-file`) |
| Authoring | MyST-compatible subset (§8.2): math, labels, `{eq}` refs, admonitions, figures, frontmatter |
| ScOpic directives | `{portal}`, `{anchor}`, `{plot}`, `{embed}`, `{diagram}`; roles `{port}`, `{sym}` |
| Content types | Markdown, KaTeX, live code slices, images, Plotly/Vega-Lite JSON, sandboxed HTML |
| Anchors | Symbol anchors for Rust, C/C++, Python, TS/JS, **Fortran**; file-region fallback |
| Topology | Containment tree + cross-links + teleport transition; Up vs Back; breadcrumb |
| Storage | In-repo maps **and** external maps (`--map` / `--repo`) |
| Distribution | Prebuilt binaries; PyPI `scopic`; npm `scopic`; crates.io `scopic-cli` |
| **Exit criterion** | The maintainer uses ScOpic **weekly** on their own solvers and analysis pipelines without friction. |

### 15.2 v1.0 — **Trust & Sharing**

| Area | Scope |
| --- | --- |
| Verification | `scopic check`: drift states (Fresh/Moved/Changed/Broken), acknowledge workflow, topology validation (T-1…T-6), broken refs; non-zero exit for CI |
| CI | Official GitHub Action (and documented GitLab CI recipe) |
| Presentation | **Trails** + presentation mode (full-screen, keyboard, progress, Return to Trail) |
| Scholarship | BibTeX citations (`{cite}`, `[@key]`), equation labels and cross-references fully MyST-compatible; `:implements:` equation ⇄ code bindings with bidirectional navigation |
| Discovery | Search across Ports; deep links (`#/solver/assembly`); "Explore as map" README badge |
| External maps | Target identity + revision pin (R-E2), mismatch warning (R-E3), licence notice (R-E4) |
| Packaging | Homebrew, Scoop, conda-forge (as capacity allows) |
| **Exit criterion** | **3–5 external research groups** ship a Map alongside a paper or repository. |

### 15.3 v1.x — **Polish & Depth** (incremental releases)

- Speaker view for Trails (notes, next-step preview, timer).
- Term-level highlighting: individual LaTeX terms ⇄ code expressions.
- Minimap of the containment tree.
- Notebook ingestion: render selected `.ipynb` outputs as Port content.
- Richer `init` heuristics (detect `paper/` structure, map sections to Ports as suggestions).
- Bundle size report and optimisation hints.

### 15.4 v2 — **Git-Native & Interactive**

| Capability | Description |
| --- | --- |
| **Diff zoom-maps** (`scopic diff`) | For a branch or PR, Ports whose anchors changed light up; zooming leads directly to the changed hunks. Reviewers see which part of the *understanding* a change touches, not just which files. |
| **Time travel** | Render the Map at any commit or tag (`scopic build --rev v1.2`). |
| **Review Overlays** | File-based comments attached to Ports/anchors; optional sync with GitHub/GitLab PR comments. Overlays never mutate Ports. |
| **Executable Ports** | Light in-browser computation (Pyodide / WASM); precomputed outputs for heavy solvers. |
| **Optional LSP resolver** | Precise cross-file references where a language server is available. |
| **`scopic draft`** | Optional LLM plugin that proposes Port prose from code and paper; output always marked as a draft; bring-your-own-key; never required. |
| **Editor integrations** | VS Code / Neovim: "reveal in map", "show Ports anchored here", drift diagnostics inline. |
| **Exit criterion** | At least one OSS project with external contributors uses diff zoom-maps or `scopic check` in its regular PR review. |

### 15.5 Ecosystem — **1–2 Year Horizon**

| Capability | Description |
| --- | --- |
| **Plugin API** | Two plugin kinds: **Extractors** (Julia, CUDA, OpenFOAM dictionaries, HDF5/NetCDF metadata, CMake, …) and **Renderers** (new Port content types). |
| **Federated Maps** | Zoom from your solver's Port into the published Map of a dependency (e.g. PETSc, Eigen, FFTW) via namespaced global Port IDs. The **map of maps** is the long-term network effect. |
| **Interactive Papers** | Maps archived with a DOI (e.g. Zenodo); a "ScOpic-ready" supplementary-material format; MyST/Jupyter Book cross-embedding. |
| **Public Gallery** | Curated Maps of well-known scientific and OSS codebases; the main acquisition channel. |
| **Team onboarding portals** | Organisation-level collections of Maps, still static and Git-backed. |

---

## 16. Future Architectural Hooks (Binding Inputs to Phase 2)

Each hook is a **product requirement** that `CORE_ARCHITECTURE.md` **MUST** satisfy, even if the feature it enables ships later.

| ID | Future capability enabled | Requirement on the architecture |
| --- | --- | --- |
| **H-01** | Diff zoom-maps, time travel, determinism | The rendered Map **MUST** be a **pure function of (target repository state at a revision, map directory, ScOpic version)**, with no hidden mutable state. |
| **H-02** | Federation, deep links, refactor-safe references | **Stable Port IDs** independent of file paths, with a path to **namespaced global IDs** (`org/project:port-id`). |
| **H-03** | Drift detection, LSP later, new languages | A **pluggable anchor resolver** with an explicit fallback chain (symbol path → syntax-tree span → content hash → file region). |
| **H-04** | Plugins, new content types | A **renderer registry** from day one, even if only built-in renderers are registered in v0.x. |
| **H-05** | New languages and formats | An **extractor registry** from day one (same reasoning as H-04). |
| **H-06** | Static export, live server, IDE extensions, diff view, federation | A **versioned, documented interchange format (IR)** between the Rust engine and the TS shell. *The IR is the product's real API.* |
| **H-07** | Review overlays, collaboration | An **Overlay layer** stored separately from Port content, with defined merge semantics. |
| **H-08** | Large maps, single-file export | **Lazy-loading** of Ports, **content-addressed assets**, and a **size budget** with reporting (NFR-4, NFR-5). |
| **H-09** | Motion semantics (D-05) | The graph model **MUST** distinguish **containment edges** (tree, one canonical parent) from **typed cross-link edges**; the shell's transition choice is a function of **edge type**. |
| **H-10** | Up vs Back, Trails, Return-to-Trail | Navigation state **MUST** model three things separately: **containment position**, **history stack**, and **Trail cursor**. |
| **H-11** | External maps (D-04) | **Map and target repository are decoupled inputs.** Anchors are target-root-relative; the map records the target's identity and pinned revision; the target is strictly read-only. |
| **H-12** | MyST compatibility (D-03) | The authoring pipeline **MUST** be conformance-tested against a declared MyST subset, with explicit warnings for unsupported constructs; it **SHOULD** be able to exchange content with the MyST ecosystem in future. |
| **H-13** | Forward compatibility | `format_version` in `.scopic/scop.toml` and in the IR from the first commit; explicit migration path. |
| **H-14** | Executable Ports (v2) | The content model **MUST** allow a Port block to carry **precomputed outputs** alongside its source, so execution can be added without a format break. |
| **H-15** | Multi-channel distribution (D-01) | One binary, identical behaviour across PyPI / npm / crates.io / GitHub Releases; wrappers contain no logic beyond launching the binary. |
| **H-16** | Security (NFR-11) | The viewer's trust boundary **MUST** isolate embedded HTML and plugin-rendered content from the shell. |

---

## 17. Risks & Mitigations

| ID | Risk | Severity | Mitigation |
| --- | --- | --- | --- |
| **R-01** | **Maps rot** like all documentation | 🔴 High | Drift detection as a v1.0 must-have (D-10); CI integration; visible drift badges; acknowledge workflow |
| **R-02** | **Zoom perceived as a gimmick** | 🟠 Medium | Containment-only zoom semantics (MG-4); speed and interruptibility (MG-1); reduced-motion support (MG-2); teleport distinct from zoom (MG-5) |
| **R-03** | **AI wikis make "understanding a repo" feel solved** | 🟠 Medium | Position on *authored, verified, theory-linked, portable*; optional `scopic draft` absorbs generation without depending on it |
| **R-04** | **Auto-generated scaffold disappoints** | 🟠 Medium | Frame it explicitly as a scaffold in the UX; get users to the aha moment (minute 5:30) quickly |
| **R-05** | **Scope creep** toward Notion / IDE / canvas / PowerPoint | 🟠 Medium | Anti-goals (§12) written into `CONTRIBUTING.md`; every feature proposal checked against §12 |
| **R-06** | **Single-file Bundle bloat** | 🟡 Low | Asset budget and reporting (NFR-4); optional CDN-backed build mode |
| **R-07** | **MyST compatibility drift** as MyST evolves | 🟠 Medium | Declared supported subset; conformance test suite; clear warnings for unsupported constructs (H-12) |
| **R-08** | **External maps against moving third-party targets** | 🟡 Low | Revision pin (R-E2); mismatch warning (R-E3); drift report shows what changed |
| **R-09** | **Name collision / confusion.** `scopic` on crates.io is an unrelated tool (a terminal Git/Jujutsu diff viewer), and ScOpic's planned diff zoom-maps (v2) are semantically adjacent | 🟡 Low | Publish the crate as `scopic-cli` (D-01); always present the brand as "ScOpic"; secure the PyPI and npm names, the GitHub org and a domain before the first public announcement; verify GitHub availability |
| **R-10** | **Licence exposure when bundling third-party code slices** | 🟡 Low | Licence detection and notice at build (R-E4); documentation on fair excerpting |
| **R-11** | **Solo-maintainer bandwidth** | 🟠 Medium | A ruthless v0.x scope; plugin registries (H-04, H-05) let the community add languages instead of the core team |
| **R-12** | **Multi-language symbol extraction quality varies** | 🟠 Medium | File-region fallback; clear drift states; prioritise the languages of Persona A (Python, C/C++, Fortran, Rust) |
| **R-13** | **Performance on very large repositories** | 🟡 Low | Incremental processing and lazy loading (H-08, NFR-5); scale benchmarks in CI |

---

## 18. Success Metrics

| Stage | Metric | Target signal |
| --- | --- | --- |
| Golden Path | Time from install to first rendered map | < 2 minutes |
| Golden Path | Time to the aha moment (first equation ⇄ code binding) | < 10 minutes |
| v0.x | Owner's own weekly use | Sustained for ≥ 2 months |
| v1.0 | External groups shipping a Map with a paper or repo | 3–5 |
| v1.0 | Repositories running `scopic check` in CI | Growing month over month |
| v2 | OSS projects using diff zoom-maps in PR review | ≥ 1 with external contributors |
| Ecosystem | Third-party Extractor/Renderer plugins | ≥ 5 maintained outside the core repo |
| Ecosystem | Federated links between published Maps | First cross-project zoom in the wild |

**Explicit non-metrics:** raw download counts and GitHub stars are tracked but **never** used as decision drivers.

---

## 19. Handoff to Phase 2: Questions `CORE_ARCHITECTURE.md` Must Answer

1. **Engine/shell boundary:** what exactly the Rust engine produces and the TS shell consumes, and how the IR (H-06) is versioned and specified.
2. **Port identity:** how stable Port IDs (H-02) are assigned, stored and preserved across file renames.
3. **Canonical parent mechanism:** how the single canonical parent (T-2) is declared or derived, and how T-6 (portal to a non-child) is resolved.
4. **Anchor resolution & acknowledgement:** the resolver fallback chain (H-03), where acknowledged anchor states are stored, and how acknowledgement interacts with Git.
5. **Symbol extraction strategy:** the multi-language extraction approach and its performance against NFR-1 / NFR-5.
6. **MyST pipeline:** the parsing approach for the declared MyST subset, ScOpic directive grammar and options, and the conformance test strategy (H-12).
7. **Live serve:** the file-watching and incremental update model satisfying G-4 and NFR-2.
8. **Bundle production:** static and single-file assembly, asset inlining, size budgets, determinism (NFR-8, H-08).
9. **Navigation state model:** containment position, history stack and Trail cursor (H-10) in the shell; deep-link format.
10. **Motion implementation:** meeting MG-1…MG-8 (including reduced motion and accessibility) in a lightweight shell.
11. **External map model:** the decoupling of map and target, pinning, and read-only guarantees (H-11, R-E1…R-E4).
12. **Distribution mechanics:** one binary across PyPI / npm / crates.io / GitHub Releases (H-15).
13. **Plugin seams:** Extractor and Renderer registries (H-04, H-05) present from day one without a public plugin API yet.
14. **Security model:** the sandboxing boundary for `{embed}` and future plugins (H-16, NFR-11).
15. **Configuration schema:** the contents and versioning of `.scopic/scop.toml` (H-13).

---

## Appendix A — External References

| Topic | Reference |
| --- | --- |
| Jupyter Book 2 / MyST Document Engine | <https://jupyterbook.org/blog/posts/2025-11-04-why-make-a-major-release> |
| Jupyter Book 2 and the MyST Document Stack (SciPy 2025 paper) | <https://proceedings.scipy.org/articles/hwcj9957> |
| DeepWiki (Devin) | <https://docs.devin.ai/work-with-devin/deepwiki.md> |
| DeepWiki-Open | <https://github.com/asyncfuncai/deepwiki-open> |
| Litho (deepwiki-rs) | <https://github.com/sopaco/deepwiki-rs> |
| CodeWiki (arXiv) | <https://arxiv.org/abs/2510.24428> |
| GitKraken acquires CodeSee (May 2024) | <https://gitkraken.com/press/gitkraken-acquires-codesee-launches-devex-platform> |
| Registry name checks (2026-12-13) | npm `scopic`: free · PyPI `scopic`: free · crates.io `scopic`: taken (Git/Jujutsu diff viewer) · crates.io `scopic-cli` / `scopic-map`: free · GitHub org: unverified |

---

*End of `PRODUCT_BLUEPRINT.md` — v2.2, LOCKED 2026-12-13, amended 2026-12-14 (D-02a), 2026-12-21 (D-12), 2026-12-24 (editorial).*
