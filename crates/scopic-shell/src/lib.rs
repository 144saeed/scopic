//! `scopic-shell` — Embedded compiled Web Shell assets (L0, AP-3).

/// Minified JavaScript bundle compiled from `web/src/main.ts`.
pub const SHELL_JS: &str = include_str!("../dist/app.js");

/// Minified CSS stylesheet compiled from `web/src/styles/main.css`.
pub const SHELL_CSS: &str = include_str!("../dist/app.css");

/// Vendored minified `KaTeX` JavaScript runtime for offline math rendering.
pub const KATEX_JS: &str = include_str!("../runtimes/katex/katex.min.js");

/// Vendored minified `KaTeX` CSS stylesheet for offline math rendering.
pub const KATEX_CSS: &str = include_str!("../runtimes/katex/katex.min.css");
