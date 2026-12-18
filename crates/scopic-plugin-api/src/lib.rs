//! `scopic-plugin-api` — Extractor and Renderer plugin seams (§8, H-04, H-05).

pub mod extractor;
pub mod ids;
pub mod matching;
pub mod registry;
pub mod renderer;

pub use extractor::{
    ExtractError, Extractor, FileSymbols, LanguageSpec, NormalizeOpts, SourceFile, SymbolRecord,
    plain_lines,
};
pub use ids::make_block_id;
pub use matching::{SymbolMatch, match_symbol, split_ordinal};
pub use registry::{Registry, RegistryBuilder};
pub use renderer::{
    AnchorOpts, PathBase, PendingEdge, RenderCtx, RenderError, Renderer, ResolvedPath, RoleRenderer,
};
