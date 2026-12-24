# Showcase: the heat equation, end to end

A small, complete ScOpic map. The "repository" is `src/heat.rs` (Rust) and
`py/run.py` (Python); the map lives in `.scopic/` next to it, exactly as
`scopic init` would lay it out.

With ScOpic installed, from the repository root:

```sh
scopic serve --map examples/showcase           # live preview
scopic build --map examples/showcase --single-file -o /tmp/showcase
# open /tmp/showcase/index.html (double-click works, no server needed)
```

From a source checkout, `cargo run -p scopic-cli --` replaces `scopic`; `just demo`
builds and opens the single file, and `just demo-live` serves a scratch copy and edits
it step by step to show live updates and drift.

This map is also in the [live demo](https://144saeed.github.io/scopic/heat/).

## What to try

| Feature | Where |
| --- | --- |
| Zoom in / out (cards, `U`, `Backspace`, pinch, overscroll) | any card on the overview |
| Teleport vs. zoom — `Back` returns to the origin, `Up` to the parent | `{eq}` links, the "Back to the scheme" card in *Implementation* |
| Equations, numbering in containment order, `{eq}` / `{ref}` | *Physics*, *Numerics*, *Why r ≤ 1/2?* |
| Live code anchors with `:implements:` (both directions) | *Implementation* ↔ the "Implemented by" chips in *Numerics* |
| Figure (sanitised SVG), admonitions, table, footnote, raw HTML | *Physics*, *Numerics*, overview, *Notes* |
| Auto cards (`parent:` without a portal) with `group` / `order` | *Boundary conditions*, *Notes* |
| Related panel from frontmatter `links:` and inline `{port}` | bottom of most Ports |
| Deep links | e.g. `index.html#/numerics?focus=eq:eq-cfl` |
| A loop that is not a symbol: region anchor with `:context:`, emphasised lines | *Inside the Time Loop* |
| Drift: Changed / Moved badges, “Mark reviewed”, live in-place updates | `just demo-live` |

## Workflow

1. `scopic init` scaffolds `.scopic/` (this example was written by hand).
2. Write Ports in MyST Markdown; anchor them to code with `{anchor} path#Symbol`.
3. `scopic check` reports problems with `file:line:col` and a code; try breaking
   an anchor (`src/heat.rs#ftcs_stepp`) to see `SCOP-A50x`, or a label to see `SCOP-R402`.
4. `scopic build --single-file` produces one HTML file you can mail or open offline.
5. `scopic serve` recompiles on every save and updates the open page in place;
   `scop.lock` records the reviewed code, and drift shows up as badges.
