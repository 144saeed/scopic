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

# Generate TypeScript interfaces and JSON Schema from scopic-ir
gen-ir:
    @cargo xtask gen-ir
