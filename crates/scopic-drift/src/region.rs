//! Region hash (§7.5): CRLF→LF, trailing whitespace trimmed, runs of blank lines
//! collapsed to one, then `blake3-128` of the joined lines (32 hex chars).

/// Normalised hash of a text region (any language, any file).
#[must_use]
pub fn region_hash(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev_blank = false;
    for line in text.lines() {
        let line = line.trim_end();
        let blank = line.is_empty();
        if blank && prev_blank {
            continue;
        }
        if !out.is_empty() || !blank {
            out.push_str(line);
            out.push('\n');
        }
        prev_blank = blank;
    }
    let hex = blake3::hash(out.trim_end_matches('\n').as_bytes()).to_hex();
    hex.as_str()[..32].to_owned()
}

#[cfg(test)]
mod tests {
    use super::region_hash;

    #[test]
    fn whitespace_insensitive_but_content_sensitive() {
        let base = region_hash("a = 1\n\nb = 2\n");
        assert_eq!(base.len(), 32);
        assert_eq!(base, region_hash("a = 1  \r\n\r\n\r\n\nb = 2"));
        assert_eq!(base, region_hash("\n\na = 1\n\nb = 2\n\n\n"));
        assert_ne!(base, region_hash("a = 1\nb = 2\n"));
        assert_ne!(base, region_hash("a = 1\n\nb = 3\n"));
        assert_ne!(
            base,
            region_hash("  a = 1\n\nb = 2\n"),
            "indentation counts"
        );
    }
}
