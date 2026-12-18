use scopic_config::MapConfig;
use scopic_ir::{
    AnchorIR, AnchorKey, AnchorRefIR, AnchorTargetIR, AssetRefIR, BlockIR, BlockKindIR,
    DiagnosticIR, HlLineIR, InlineIR, LabelId, LabelRefIR, LinkTypeIR, PortId, RelPath,
    RuntimeKindIR, SymbolLocIR,
};
use scopic_myst::{Block, DirectiveNode, Inline, Node, Span};
use std::sync::Arc;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum RenderError {
    #[error("missing required argument for directive `{{{directive}}}`")]
    MissingArgument { directive: &'static str },

    #[error("invalid argument `{arg}` for directive `{{{directive}}}`: {reason}")]
    InvalidArgument {
        directive: &'static str,
        arg: String,
        reason: String,
    },

    #[error("invalid option `{option}` for directive `{{{directive}}}`: {reason}")]
    InvalidOption {
        directive: &'static str,
        option: String,
        reason: String,
    },

    #[error("unknown Port `{target}` in `{{{directive}}}`")]
    UnknownPort {
        directive: &'static str,
        target: String,
    },

    #[error("disallowed or unreadable path `{path}` in `{{{directive}}}`: {reason}")]
    InvalidPath {
        directive: &'static str,
        path: String,
        reason: String,
    },
}

impl RenderError {
    /// Diagnostic code from the catalogue (§15) for this failure.
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self {
            Self::MissingArgument { .. }
            | Self::InvalidArgument { .. }
            | Self::InvalidOption { .. } => "SCOP-P104",
            Self::UnknownPort { .. } => "SCOP-R401",
            Self::InvalidPath { .. } => "SCOP-P107",
        }
    }
}

/// Base directory for relative path resolution (§3.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathBase {
    MapDir,
    TargetRoot,
}

/// Resolved relative path tagged with its origin root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedPath {
    pub base: PathBase,
    pub path: RelPath,
}

/// Cross-link or bidirectional binding edge emitted during block/role rendering.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingEdge {
    CrossLink {
        to: PortId,
        link_type: LinkTypeIR,
        label: Option<String>,
        is_inline_role: bool,
    },
    Implements {
        anchor_key: AnchorKey,
        label: LabelId,
        /// Source span of the `:implements:` option, for diagnostics.
        span: Span,
    },
}

/// `{anchor}` options that affect resolution (§6.5.2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AnchorOpts {
    /// `:context:` — extra lines around a region anchor (clamped to 0..=10).
    pub context: u32,
    /// `:lang:` — language override for extraction and highlighting.
    pub lang: Option<String>,
}

/// Capability surface handed to directive and role renderers by the compiler (§8.3).
pub trait RenderCtx {
    fn port_id(&self) -> &PortId;
    fn config(&self) -> &MapConfig;
    /// Resolve an authored path against the map dir (`./`, `../`) or target root (§3.7).
    ///
    /// # Errors
    /// Returns a reason string if the path is absolute, escapes its base, or is empty.
    fn resolve_path(&self, raw: &str) -> Result<ResolvedPath, String>;
    /// Read a resolved file through the read-only map or source provider.
    ///
    /// # Errors
    /// Returns a reason string if the file cannot be read.
    fn read_file(&self, path: &ResolvedPath) -> Result<Arc<[u8]>, String>;
    fn add_asset(&mut self, bytes: Arc<[u8]>, mime: &str, ext: &str) -> AssetRefIR;
    fn require_runtime(&mut self, kind: RuntimeKindIR);
    fn resolve_port(&self, id_or_alias: &str) -> Option<PortId>;
    fn port_title(&self, id: &PortId) -> Option<String>;
    fn port_summary(&self, id: &PortId) -> Option<Vec<InlineIR>>;
    fn is_canonical_child(&self, child: &PortId) -> bool;
    fn resolve_label(&self, label: &str) -> Option<LabelRefIR>;
    /// Default `{ref}` text for a label (MyST/Sphinx): heading text, figure caption,
    /// `(n)` for equations, else `None`.
    fn label_display_text(&self, _label: &str) -> Option<String> {
        None
    }
    fn claim_label_number(&mut self, label: Option<&str>) -> Option<String>;
    fn implementations_for(&self, label: &str) -> Vec<AnchorRefIR>;
    fn resolve_symbol(&self, raw_target: &str) -> (Option<SymbolLocIR>, Option<AnchorRefIR>);
    fn resolve_anchor(
        &mut self,
        target: &AnchorTargetIR,
        name: &str,
        opts: &AnchorOpts,
        span: Span,
    ) -> AnchorIR;
    /// Highlight a code block's text for a language name (§7.8); unknown → class 0.
    fn highlight_code(&self, _lang: Option<&str>, code: &str) -> Vec<HlLineIR> {
        crate::extractor::plain_lines(code)
    }
    fn register_edge(&mut self, edge: PendingEdge);
    fn compile_blocks(&mut self, blocks: &[Node<Block>]) -> Vec<BlockIR>;
    fn compile_inlines(&mut self, inlines: &[Node<Inline>]) -> Vec<InlineIR>;
    fn sanitize_html(&mut self, raw: &str, span: Span) -> String;
    /// Record a diagnostic on the current Port and return its index in `PortIR.diagnostics`,
    /// for use in `BlockKindIR::Error` / `InlineIR::Unresolved` placeholders.
    fn diag(&mut self, diagnostic: DiagnosticIR) -> u32;
    fn source_path(&self) -> &RelPath;
}

/// Directive renderer seam (§8.3, H-04).
pub trait Renderer: Send + Sync + 'static {
    fn name(&self) -> &'static str;
    fn version(&self) -> u32;

    /// Option names this directive accepts. The engine reports any other option as
    /// `SCOP-P103` and the renderer never sees it (§6.4). `None` disables the check.
    fn known_options(&self) -> Option<&'static [&'static str]> {
        None
    }

    /// Compile a single directive occurrence into an IR block kind.
    ///
    /// # Errors
    /// Returns [`RenderError`] if arguments or options are invalid.
    fn compile(
        &self,
        ctx: &mut dyn RenderCtx,
        node: &DirectiveNode,
        span: Span,
    ) -> Result<BlockKindIR, RenderError>;
}

/// Inline role renderer seam (§8.3, H-04).
pub trait RoleRenderer: Send + Sync + 'static {
    fn name(&self) -> &'static str;

    /// Compile an inline role `{name}`\`content\` into an [`InlineIR`] node.
    ///
    /// # Errors
    /// Returns [`RenderError`] if the role content is malformed.
    fn compile(
        &self,
        ctx: &mut dyn RenderCtx,
        content: &str,
        span: Span,
    ) -> Result<InlineIR, RenderError>;
}

/// Helper to read raw bytes through an object-safe source handle if needed.
pub type SharedBytes = Arc<[u8]>;
