use scopic_ir::PortId;
use scopic_source::SourceError;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum CompileError {
    #[error("map source error: {0}")]
    Source(#[from] SourceError),

    #[error("duplicate PortId `{0}`")]
    DuplicatePortId(PortId),

    #[error("root Port `{0}` not found in map directory")]
    MissingRootPort(PortId),

    #[error("JSON serialization failed: {0}")]
    Json(#[from] serde_json::Error),
}
