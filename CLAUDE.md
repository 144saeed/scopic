# CLAUDE.md

Working notes for Claude Code sessions on ScOpic. Read this file first, then the
documents it points to. Keep it current: when a step below is done, update it in
the same PR.

## Who and how

- Owner: Saeed Oveisi (github.com/144saeed). Repository: `144saeed/scopic` (public).
- **Language:** answer in Persian, keep technical terms in English.
- **Formatting:** strict Markdown, short, no padding. **Never put code, commands,
  paths or identifiers inline in Persian sentences** (they render badly in RTL):
  every command or code fragment goes in its own fenced code block. In Persian
  prose, file names appear as plain text.
- Work **one step at a time**. Steps only the owner can do (GitHub settings,
  registries, approvals) are walked through together, one screen at a time; ask
  for a screenshot when it helps.
- **Never ask for, print or store tokens or secrets.** Registries use Trusted
  Publishing (OIDC); `gh` is already signed in on this machine.

## Shipping changes

Every change reaches `main` through the `ship` recipe (`devutils/just/project.just`):

```
just ship <patch-file> <branch> "<commit message>"
```

It syncs `main`, creates the branch, applies the patch with
`git apply --index --whitespace=error-all`, runs `just check-all` (and
`just check-web` when `web/` or `crates/scopic-shell/` changed), commits, pushes,
opens a PR, waits for CI, refuses to merge if any check failed or was cancelled,
then merges with `--delete-branch`.

How to use it from a session:

1. Make the change in the working tree and run the relevant checks yourself
   (`just check-all`, `just check-web`, targeted tests).
2. Write the patch **outside the repository**, including new files, then return
   the tree to a clean `main`:

   ```
   git add -A && git diff --cached > /tmp/<name>.patch && git reset -q --hard
   ```

3. Show the owner what the patch does and **ask before running `ship`**.
4. If CI fails, read the logs with `gh` (for example `gh run view <id> --log-failed`),
   fix on the PR branch, push, then `gh pr checks <n> --watch` and
   `gh pr merge <n> --merge --delete-branch`.

Rules:

- Never merge from the GitHub website. Never push to `main` directly.
- Never rerun or merge past a cancelled or failing check without saying why.
- After `npm run build` in `web/`, commit `crates/scopic-shell/dist/` (CI checks it).

## Documents

- `docs/PRODUCT_BLUEPRINT.md`: what ScOpic is for (v2.2).
- `docs/CORE_ARCHITECTURE.md`: the Spec (currently v1.17). **Changes are
  additive**: never rewrite earlier text; add an as-built note (Assumed / Observed /
  Rule now tables, with PR numbers and measurements) and a row in the §20.3
  amendment log, and bump the version line at the top.
- `docs/USER_GUIDE.md`, `README.md`, `SECURITY.md`, `CONTRIBUTING.md`: user facing.
- `CHANGELOG.md`: curated for users (`## [Unreleased]`: Added, Known limitations).
  Development history lives in `docs/DEVELOPMENT_LOG.md`.

## Architecture in one screen

Rust workspace (`crates/`) with enforced layers (`cargo xtask check-layers`):
L0 `ir`, `shell` · L1 `config`, `source` · L2 `myst` · L3 `plugin-api` ·
L4 `symbols`, `drift`, `render` · L5 `engine` · L6 `scaffold`, `bundle`, `server` ·
L7 `cli`. Plus `testkit` (not published) and `xtask`. The TypeScript shell lives in
`web/` and is built into `crates/scopic-shell/dist/`. MSRV 1.98, toolchain pinned.

## CI and release facts worth knowing

- `ci.yml`: lint, test (Ubuntu, Windows; macOS only on pushes to `main`), web,
  gen-sync, e2e (Playwright: Chromium all rows, Firefox/WebKit `@cross`, project
  `iphone` = WebKit iPhone 13 for `@mobile`; one retry on CI).
- `release.yml`: on pull requests a dry run **without macOS jobs** (hosted macOS
  runners often get no runner: "not acquired … after multiple attempts"). Tags and
  `workflow_dispatch` build all 6 targets; a macOS job without a runner is rerun
  with `gh run rerun <id> --failed`. Nothing is published before approval in the
  `release` environment. crates.io is deferred past v0.1 (install from Git).
- `pages.yml`: builds `examples/showcase` into one file and deploys GitHub Pages on
  every push to `main`. Live demo: https://144saeed.github.io/scopic/

## Status (2026-12-24, main at PR #55)

Done: security fix for the dev server (Host/Origin), public cleanup, user docs,
Pages demo live, curated CHANGELOG, release dry run fixed for PRs, transition
guard for iOS (PR #55).

## Next steps, in order

1. **iPhone zoom bug: confirm or find the root cause.** Symptom (Chrome on iPhone,
   i.e. WebKit): the first zoom-in works; afterwards Up does nothing and further
   zoom-ins do not happen. Not reproduced in Chromium phone emulation; the `@mobile`
   e2e passed in CI. PR #55 added a guard in `web/src/motion/engine.ts` that settles
   a transition whose `finished` never resolves, and logs
   `ScOpic: transition did not report its end`. First ask the owner to retest the
   live demo on the phone. If it still fails, reproduce locally:

   ```
   cd web && npx playwright install webkit && npx playwright test --project=iphone
   ```

   then widen the `@mobile` test until it fails (zoom-out plays the zoom-in
   keyframes with `direction: "reverse"`; suspect that first).
2. **Showcase: a map of ScOpic itself as the main demo.** Agreed design:
   - First Port: one welcoming line ("a live map of ScOpic's own code; tap a box to
     go inside"), then a large **vertical** Mermaid flowchart (top to bottom,
     5–7 large boxes, readable on a phone) whose boxes are diagram portals; a line
     saying the map is drift-checked against the code in CI.
   - Second level: each layer or crate, what it does, its main types. Third level:
     code, anchored to real symbols.
   - The Heat Equation map stays as the second example ("from equation to code"),
     linked from the first Port; Pages builds and serves both.
   - About 10–15 Ports. Draft everything, the owner reviews.
   - Minor shell fix: the top bar shows the map title twice on the root Port
     (map title plus the root breadcrumb).
3. **Registries**, step by step with the owner:
   - GitHub Environment `release` with required reviewers.
   - PyPI: pending trusted publisher (project `scopic`, workflow `release.yml`,
     environment `release`).
   - npm: trusted publishers need existing packages; the 6 platform packages do not
     exist yet, so the first publish uses a temporary `NPM_TOKEN` repository secret,
     deleted right after. Agree the handling with the owner first.
4. **Release v0.1.0:** `cargo xtask release-prep 0.1.0` (already 0.1.0: check),
   rename `## [Unreleased]` in CHANGELOG to `## [0.1.0] - <date>`, remove the README
   pre-release banner, tag `v0.1.0`, approve publishing, check `verify`.

Later (optional): MSRV job in CI, a `cargo-deny` job, `external_links`, the
live-update e2e race (scroll anchor not applied once, PR #54).
