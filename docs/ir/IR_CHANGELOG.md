# IR changelog

The IR (`scopic-ir`) is the engine ↔ shell contract (ADR-0001). Versioning follows
`CORE_ARCHITECTURE.md` §4.9: a new optional field or a new enum variant in a reserved
slot is a **minor** change; anything a 1.x reader could misread is **major**.

## 1.1.0 — 2026-12-22

- `BlockKindIR::Diagram` gains `portals: Vec<DiagramPortalIR>` (D-12, Diagram
  Portals). Omitted on the wire when empty, so 1.0 shards are valid 1.1 shards and
  1.0 readers ignore the field (they show the diagram without node links).
- New `DiagramPortalIR { node, card: PortalIR }`.

## 1.0.0 — 2026-12-13

- First stable IR: `MapIR` manifest, `PortIR` shards, content-addressed assets, dev
  protocol (`ServerMsg` / `ClientMsg`).
