ScOpic: Rust workspace (crates/, layers L0–L7, `cargo xtask check-layers`) plus a
TypeScript web shell (web/, built into crates/scopic-shell/dist and embedded in the
binary). Spec: docs/CORE_ARCHITECTURE.md (amendment log §20.3); product: docs/PRODUCT_BLUEPRINT.md.

State: M0–M10 merged on main; v0.1.0 not yet tagged or published. Registry names
are reserved with 0.0.0 placeholders (crates.io scopic-cli, PyPI scopic, npm scopic).

Bundles: release (CI, packaging, xtask, metadata), arch (docs), core-ir, plugins,
engine, app, web, examples (fixtures, showcase, the repo's own map). Excluded
everywhere: THIRD_PARTY_NOTICES.md, build output (dist/), binaries, vendored runtimes,
generated IR types, the MyST conformance JSON and golden IR snapshots.
