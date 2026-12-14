/// Current IR contract semantic version.
pub const IR_VERSION: &str = "1.0.0";

/// Canonical Port identifier (`^[a-z0-9]+(-[a-z0-9]+)*$`, 1..=64 chars).
pub type PortId = String;
/// Namespaced global Port identifier (`<namespace>:<port-id>`).
pub type GlobalPortId = String;
/// `MyST` target/equation label identifier.
pub type LabelId = String;
/// Anchor key (`<port-id>/<anchor-name>`).
pub type AnchorKey = String;
/// Content-derived block identifier (`b-<8 hex>` or `b-<8 hex>~<n>`).
pub type BlockId = String;
/// 32-character lowercase hex string (`blake3` first 128 bits).
pub type Hash128 = String;
/// Forward-slash-separated, NFC-normalised relative path.
pub type RelPath = String;
