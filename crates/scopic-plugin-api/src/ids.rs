//! Content-derived identifiers shared by the engine and renderers (§5.4).

/// Build a stable `BlockId` (`b-<8 hex>` or `b-<8 hex>~<n>`) from a kind tag and a
/// span-free content seed. `occurrence` is the 1-based index among identical blocks.
#[must_use]
pub fn make_block_id(tag: &str, seed: &str, occurrence: usize) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(tag.as_bytes());
    hasher.update(b":");
    hasher.update(seed.as_bytes());
    let hex = hasher.finalize().to_hex();
    let short = &hex.as_str()[..8];
    if occurrence <= 1 {
        format!("b-{short}")
    } else {
        format!("b-{short}~{occurrence}")
    }
}
