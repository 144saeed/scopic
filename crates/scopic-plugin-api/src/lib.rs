//! `scopic-plugin-api` — Extractor and Renderer plugin seams (§8, H-04, H-05).

pub mod extractor;
pub mod ids;
pub mod registry;
pub mod renderer;

pub use extractor::{
    ExtractError, Extractor, FileSymbols, LanguageSpec, NormalizeOpts, SourceFile, SymbolRecord,
};
pub use ids::make_block_id;
pub use registry::{Registry, RegistryBuilder};
pub use renderer::{
    PathBase, PendingEdge, RenderCtx, RenderError, Renderer, ResolvedPath, RoleRenderer,
};
