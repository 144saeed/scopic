# Changelog

All notable changes to ScOpic will be documented in this file.

## [Unreleased]

### Added

- **Milestone 0 (Walking Skeleton):**
  - Cargo workspace architecture and strict layer boundaries (`cargo xtask check-layers`).
  - Core IR types (`scopic-ir`) with automated TypeScript (`ts-rs`) and JSON Schema (`schemars`) generation.
  - Configuration and frontmatter parsing (`scopic-config`).
  - MyST subset parser supporting YAML frontmatter, headings, paragraphs, and `{portal}` / `{anchor}` directives (`scopic-myst`).
  - Tree-sitter symbol extraction for Rust and Python with comment/docstring-insensitive body hashing (`scopic-symbols`).
  - Pure compilation pipeline (`scopic-engine`), project scaffolding (`scopic-scaffold`), static & single-file HTML bundle emitter (`scopic-bundle`), local preview server (`scopic-server`), and CLI (`scopic-cli`).
  - Zero-framework TypeScript web shell with FLIP zoom transitions and hash routing (`web/`).
