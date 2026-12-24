# Contributing to ScOpic

Thank you for considering a contribution. Bug reports, documentation fixes and pull
requests are all welcome.

## Before you start

- For anything larger than a fix, open an issue first so we can agree on the approach.
- ScOpic deliberately does *not* become an editor, a canvas, a slide tool or a hosted
  service: see the anti-goals in [the blueprint](docs/PRODUCT_BLUEPRINT.md#12-explicit-anti-goals--motion-guardrails).
  Proposals are checked against them.
- Behaviour is specified in [the architecture document](docs/CORE_ARCHITECTURE.md).
  A change of behaviour updates it additively: what was assumed, what was observed,
  what the rule is now (see its §20.3 amendment log).

## Development setup

- Rust: the toolchain in `rust-toolchain.toml` (rustup installs it on first use).
- Node.js 22 or later, only if you change the web viewer in `web/`.
- A C compiler (tree-sitter grammars).

```sh
cargo build
cargo run -p scopic-cli -- --map examples/showcase serve
```

## Checks

Pull requests run these in CI; run them locally first:

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo xtask check-layers          # crate layering rules
cargo test --workspace
cargo run -p scopic-cli -- check --deny warnings   # the repository's own map
```

Web viewer changes:

```sh
cd web && npm ci && npm run typecheck && npm test && npm run build
```

`npm run build` writes `crates/scopic-shell/dist/`, which is committed (so that Rust
builds never need Node.js); commit it with your change. End-to-end tests:
`npm run e2e` (Playwright).

When an intended change alters compiler output, regenerate the golden snapshots and
review the diff:

```sh
SCOPIC_BLESS=1 cargo test -p scopic-testkit --test fixtures
```

If you change code that a map anchors (the showcase or the repository's own map),
`check --deny warnings` reports it as changed: review the explanation, then
`cargo run -p scopic-cli -- check --map <map> --ack <port>`.

## Pull requests

- One topic per pull request, with a test for every behaviour change or fix.
- Add a line to `CHANGELOG.md` under *Unreleased*.
- By submitting a contribution you agree that it is dual-licensed under MIT or
  Apache-2.0, like the rest of ScOpic.
