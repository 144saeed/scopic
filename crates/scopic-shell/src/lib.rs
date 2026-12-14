//! `scopic-shell` — Embedded compiled Web Shell assets (L0, AP-3).

/// Minified JavaScript bundle compiled from `web/src/main.ts`.
pub const SHELL_JS: &str = include_str!("../../../web/dist/app.js");

/// Minified CSS stylesheet compiled from `web/src/styles/main.css`.
pub const SHELL_CSS: &str = include_str!("../../../web/dist/app.css");
