use scopic_config::MapConfig;
use scopic_ir::{
    AnchorIR, AnchorTargetIR, BlockIR, BlockKindIR, DiagnosticIR, InlineIR, PortId, RelPath,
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
}

/// Capability surface handed to directive renderers by the compiler (§8.3).
pub trait RenderCtx {
    fn port_id(&self) -> &PortId;
    fn config(&self) -> &MapConfig;
    fn resolve_port(&self, id_or_alias: &str) -> Option<PortId>;
    fn port_title(&self, id: &PortId) -> Option<String>;
    fn port_summary(&self, id: &PortId) -> Option<Vec<InlineIR>>;
    fn is_canonical_child(&self, child: &PortId) -> bool;
    fn resolve_anchor(&mut self, target: &AnchorTargetIR, name: &str, span: Span) -> AnchorIR;
    fn compile_blocks(&mut self, blocks: &[Node<Block>]) -> Vec<BlockIR>;
    fn compile_inlines(&mut self, inlines: &[Node<Inline>]) -> Vec<InlineIR>;
    fn diag(&mut self, diagnostic: DiagnosticIR);
    fn source_path(&self) -> &RelPath;
}

/// Directive renderer seam (§8.3, H-04).
pub trait Renderer: Send + Sync + 'static {
    fn name(&self) -> &'static str;
    fn version(&self) -> u32;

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

/// Helper to read raw bytes through an object-safe source handle if needed.
pub type SharedBytes = Arc<[u8]>;
