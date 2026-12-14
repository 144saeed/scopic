# Showcase: the heat equation, end to end

A small, complete ScOpic map. The "repository" is `src/heat.rs` (Rust) and
`py/run.py` (Python); the map lives in `.scopic/` next to it, exactly as
`scopic init` would lay it out.

```sh
just demo          # build a single HTML file and open it
```

or by hand:

```sh
cargo run -p scopic-cli -- check --map examples/showcase
cargo run -p scopic-cli -- build --map examples/showcase --single-file -o /tmp/showcase
# open /tmp/showcase/index.html (double-click works, no server needed)
```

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

## Workflow

1. `scopic init` scaffolds `.scopic/` (this example was written by hand).
2. Write Ports in MyST Markdown; anchor them to code with `{anchor} path#Symbol`.
3. `scopic check` reports problems with `file:line:col` and a code; try breaking
   an anchor (`src/heat.rs#ftcs_stepp`) to see `SCOP-A50x`, or a label to see `SCOP-R402`.
4. `scopic build --single-file` produces one HTML file you can mail or open offline.

Not yet in M1: live reload while editing (M4) and drift detection when the code
under an anchor changes (M3).
