# Project-specific recipes for ScOpic

# Check workspace architectural layer boundaries (B-1..B-6)
layers:
    @cargo xtask check-layers

# Run formatting, clippy, layer checks, and workspace tests
check-all:
    @cargo fmt --check
    @cargo clippy --workspace --all-targets -- -D warnings
    @cargo xtask check-layers
    @cargo test --workspace
    @cargo run -q -p scopic-cli -- check --deny warnings

# Run web shell checks: typecheck, unit tests, build, and committed dist/ sync
check-web:
    @cd web && npm ci && npm run typecheck && npm test && npm run build
    @git diff --quiet -- crates/scopic-shell/dist || { echo "✗ committed shell dist/ differs from a fresh build"; exit 1; }

# Build the showcase example (examples/showcase) into one HTML file and open it
demo:
    @cargo run -q -p scopic-cli -- check --map examples/showcase
    @cargo run -q -p scopic-cli -- build --map examples/showcase --single-file -o examples/showcase/.scopic/dist
    @echo "→ examples/showcase/.scopic/dist/index.html"
    @(xdg-open examples/showcase/.scopic/dist/index.html || open examples/showcase/.scopic/dist/index.html) >/dev/null 2>&1 || true

# Live tour: serve a scratch copy of the showcase and edit it step by step (drift, in-place updates)
demo-live:
    @bash devutils/scripts/demo-tour.sh

# Regenerate golden IR snapshots and the MyST conformance subset (review the diff before committing)
bless:
    @SCOPIC_BLESS=1 cargo test -q -p scopic-testkit --test fixtures
    @SCOPIC_BLESS=1 cargo test -q -p scopic-myst --test conformance
    @git status --short -- fixtures/golden crates/scopic-myst/tests/conformance

# Generate TypeScript interfaces and JSON Schema from scopic-ir
gen-ir:
    @cargo xtask gen-ir

# Apply a step patch end-to-end: sync main → branch → apply → checks → commit → push → PR → wait for CI → merge → clean up. Stops at the first failure.
ship patch branch message:
    #!/usr/bin/env bash
    set -euo pipefail
    die()  { printf '\n\033[31m✗ %s\033[0m\n' "$*" >&2; exit 1; }
    step() { printf '\n\033[36m▶ %s\033[0m\n' "$*"; }
    PATCH="$(realpath {{ quote(patch) }})"
    BRANCH={{ quote(branch) }}
    MSG={{ quote(message) }}
    [[ -f "$PATCH" ]] || die "patch not found: $PATCH"
    for cmd in git gh npm cargo; do command -v "$cmd" >/dev/null || die "missing tool: $cmd"; done
    trap 'printf "\n\033[31m✗ Stopped; nothing after this point ran.\033[0m\n  Branch: %s\n  Abandon with: git switch main && git branch -D %s\n" "$(git branch --show-current)" "$BRANCH" >&2' ERR

    step "1/8 Sync main"
    [[ -z "$(git status --porcelain)" ]] || die "working tree is not clean; commit or stash first"
    git switch main
    git pull --ff-only
    git fetch --prune

    step "2/8 Create branch $BRANCH"
    if git show-ref --verify --quiet "refs/heads/$BRANCH"; then die "branch $BRANCH already exists locally"; fi
    git switch -c "$BRANCH"

    step "3/8 Apply patch"
    git apply --check --whitespace=error-all "$PATCH"
    git apply --index --whitespace=error-all "$PATCH"

    step "4/8 Rust checks"
    just check-all
    if git diff --cached --name-only | grep -qE '^(web/|crates/scopic-shell/)'; then
      step "4b/8 Web checks"
      just check-web
    fi

    step "5/8 Commit and push"
    git commit -m "$MSG"
    git push -u origin HEAD

    step "6/8 Open PR"
    gh pr create --base main --fill

    step "7/8 Wait for CI"
    for _ in $(seq 1 30); do
      n="$(gh pr checks --json name --jq 'length' 2>/dev/null || echo 0)"
      if [[ "$n" -gt 0 ]]; then break; fi
      sleep 5
    done
    if ! gh pr checks --watch --fail-fast; then
      trap - ERR
      die "CI failed; PR left open, nothing merged. Fix on branch $BRANCH and push, then: gh pr checks --watch && gh pr merge --merge --delete-branch && git switch main && git pull"
    fi
    # `--watch` succeeds when checks end "cancelled" (e.g. a runner that never came);
    # those did not pass, so nothing is merged.
    cancelled="$(gh pr checks --json name,bucket --jq '[.[] | select(.bucket == "cancel") | .name] | join(", ")')"
    if [[ -n "$cancelled" ]]; then
      trap - ERR
      die "CI checks were cancelled ($cancelled); PR left open, nothing merged. Rerun them: gh run rerun --failed <run-id>, then: gh pr checks --watch && gh pr merge --merge --delete-branch && git switch main && git pull"
    fi

    step "8/8 Merge and clean up"
    gh pr merge --merge --delete-branch
    git switch main
    git pull --ff-only
    git fetch --prune
    git branch -D "$BRANCH" 2>/dev/null || true
    trap - ERR
    printf '\n\033[32m✓ Merged; main is up to date; branch %s removed.\033[0m\n' "$BRANCH"
    git log --oneline -3
