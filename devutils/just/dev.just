# Clean all generated reports
clean:
    @rm -f devutils/reports/*.txt devutils/reports/*.xml devutils/reports/*.md
    @echo "Reports cleaned."

# Check Python (ruff) and Rust (clippy) code quality
lint:
    @if command -v ruff >/dev/null 2>&1 && { [ -f pyproject.toml ] || find . -maxdepth 4 -not -path '*/.venv/*' -not -path '*/node_modules/*' -name '*.py' -print -quit | grep -q .; }; then \
        ruff check .; \
    fi
    @if [ -f Cargo.toml ] && command -v cargo >/dev/null 2>&1; then \
        cargo clippy --all-targets -- -D warnings; \
    fi

# Auto-fix and format Python (ruff) and Rust (rustfmt/clippy) code
fix:
    @if command -v ruff >/dev/null 2>&1 && { [ -f pyproject.toml ] || find . -maxdepth 4 -not -path '*/.venv/*' -not -path '*/node_modules/*' -name '*.py' -print -quit | grep -q .; }; then \
        ruff check --fix . && ruff format .; \
    fi
    @if [ -f Cargo.toml ] && command -v cargo >/dev/null 2>&1; then \
        cargo fmt && cargo clippy --fix --allow-dirty; \
    fi

# Run pytest and/or cargo test if applicable
test:
    @if { [ -d tests ] || find . -maxdepth 4 -not -path '*/.venv/*' -not -path '*/node_modules/*' -name 'test_*.py' -print -quit | grep -q .; }; then \
        if [ -x .venv/bin/pytest ]; then \
            .venv/bin/pytest; \
        elif command -v pytest >/dev/null 2>&1; then \
            pytest; \
        else \
            echo "[SKIP] pytest not installed."; \
        fi; \
    fi
    @if [ -f Cargo.toml ] && command -v cargo >/dev/null 2>&1; then \
        cargo test; \
    fi

# Scan all .venv directories and save installed packages to devutils/reports/env-status.txt
env-check:
    @python3 devutils/scripts/run_mix.py --env-check

# Update requirements.lock.txt for isolated .venv environments that use requirements.txt
freeze:
    @find . -maxdepth 3 -name 'requirements.txt' -not -path '*/.venv/*' -not -path '*/node_modules/*' -print0 | while IFS= read -r -d '' req; do \
        dir=$(dirname "$req"); \
        if [ -x "$dir/.venv/bin/pip" ]; then \
            "$dir/.venv/bin/pip" freeze > "$dir/requirements.lock.txt"; \
            echo "[OK] Froze $dir/.venv -> $dir/requirements.lock.txt"; \
        fi; \
    done

# Format/fix code first, then rebuild all AI context bundles
prep: fix mix-all

# Clean and build all project trees and repomix bundles
mix-all: clean tree-all bundle-all status

# Generate all configured directory trees
tree-all:
    @python3 devutils/scripts/make_tree.py all

# Generate a specific directory tree (e.g., just tree full)
tree target:
    @python3 devutils/scripts/make_tree.py '{{target}}'

# Bundle all project repomix profiles defined in bundles.json
bundle-all:
    @python3 devutils/scripts/run_mix.py all

# Bundle a specific profile (or pick interactively with fzf if no target is given)
mix target="":
    @python3 devutils/scripts/run_mix.py '{{target}}'

# Enable devutils repomix bundling in mix-all
devutils-on:
    @python3 devutils/scripts/run_mix.py --toggle-devutils on

# Disable devutils repomix bundling in mix-all
devutils-off:
    @python3 devutils/scripts/run_mix.py --toggle-devutils off

# Force-build the devutils repomix bundle regardless of toggle state
mix-devutils:
    @python3 devutils/scripts/run_mix.py --devutils --force

# Copy a generated report file directly to system clipboard
clip target:
    @python3 devutils/scripts/run_mix.py --clip '{{target}}'

# Auto-import any extra *.just files in devutils/just/ into project.just
sync:
    @python3 devutils/scripts/run_mix.py --sync

# Show configured trees, bundles, and current report token estimates
info:
    @python3 devutils/scripts/run_mix.py --info

# Show size and estimated tokens of generated files in reports/
status:
    @python3 devutils/scripts/run_mix.py --status
