//! Anchor path → symbol record matching (§7.3): exact or unique segment-suffix match,
//! definitions preferred over declarations, `~N` positional disambiguation.

use crate::extractor::SymbolRecord;

/// Outcome of matching an anchor path against a file's symbols.
#[derive(Debug, PartialEq, Eq)]
pub enum SymbolMatch<'a> {
    /// Exactly one candidate.
    Unique(&'a SymbolRecord),
    /// Chosen by `~N` among several candidates (`SCOP-A512`: positional, fragile).
    Positional(&'a SymbolRecord),
    /// Several candidates and no `~N` (`SCOP-A505`), in source order.
    Ambiguous(Vec<&'a SymbolRecord>),
    /// `~N` larger than the number of candidates.
    OrdinalOutOfRange {
        ordinal: usize,
        candidates: usize,
    },
    NotFound,
}

/// Split a trailing `~N` (1-based) off an anchor path: `Foo.bar~2` → (`Foo.bar`, `Some(2)`).
#[must_use]
pub fn split_ordinal(path: &str) -> (&str, Option<usize>) {
    if let Some((head, n)) = path.rsplit_once('~')
        && let Ok(n) = n.parse::<usize>()
        && n >= 1
        && !head.is_empty()
    {
        return (head, Some(n));
    }
    (path, None)
}

/// Match `segments` (already split with the language's separators) against `symbols`.
///
/// A record matches when its `qualified` path (`.`-joined) ends with the segments at a
/// segment boundary. Comparison is ASCII-case-insensitive when `case_sensitive` is false
/// (Fortran). When any candidate is a definition, declarations are dropped.
#[must_use]
pub fn match_symbol<'a>(
    symbols: &'a [SymbolRecord],
    segments: &[&str],
    case_sensitive: bool,
    ordinal: Option<usize>,
) -> SymbolMatch<'a> {
    if segments.is_empty() {
        return SymbolMatch::NotFound;
    }
    let eq = |a: &str, b: &str| {
        if case_sensitive {
            a == b
        } else {
            a.eq_ignore_ascii_case(b)
        }
    };
    let mut candidates: Vec<&SymbolRecord> = symbols
        .iter()
        .filter(|s| {
            let q: Vec<&str> = s.qualified.split('.').collect();
            q.len() >= segments.len()
                && q[q.len() - segments.len()..]
                    .iter()
                    .zip(segments)
                    .all(|(a, b)| eq(a, b))
        })
        .collect();
    if candidates.iter().any(|s| s.is_definition) {
        candidates.retain(|s| s.is_definition);
    }
    // The same definition can be listed twice (e.g. a trait method under two paths).
    candidates.dedup_by_key(|s| s.byte_range);
    match (candidates.len(), ordinal) {
        (0, _) => SymbolMatch::NotFound,
        (n, Some(k)) if k > n => SymbolMatch::OrdinalOutOfRange {
            ordinal: k,
            candidates: n,
        },
        (1, _) => SymbolMatch::Unique(candidates[0]),
        (_, Some(k)) => SymbolMatch::Positional(candidates[k - 1]),
        (_, None) => SymbolMatch::Ambiguous(candidates),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scopic_ir::SymbolKindIR;

    fn rec(qualified: &str, start: u32, is_definition: bool) -> SymbolRecord {
        SymbolRecord {
            name: qualified.rsplit('.').next().unwrap_or(qualified).to_owned(),
            qualified: qualified.to_owned(),
            kind: SymbolKindIR::Function,
            byte_range: (start, start + 10),
            lines: (start, start + 1),
            signature_end_line: start,
            body_hash: String::new(),
            is_public: true,
            is_definition,
        }
    }

    #[test]
    fn suffix_match_at_segment_boundary_only() {
        let s = [rec("ns.Foo.bar", 1, true), rec("Barfoo.bar2", 20, true)];
        assert_eq!(
            match_symbol(&s, &["Foo", "bar"], true, None),
            SymbolMatch::Unique(&s[0])
        );
        assert_eq!(
            match_symbol(&s, &["oo", "bar"], true, None),
            SymbolMatch::NotFound
        );
        assert_eq!(
            match_symbol(&s, &["bar"], true, None),
            SymbolMatch::Unique(&s[0])
        );
    }

    #[test]
    fn ambiguity_and_ordinals() {
        let s = [rec("A.step", 1, true), rec("B.step", 30, true)];
        assert_eq!(
            match_symbol(&s, &["step"], true, None),
            SymbolMatch::Ambiguous(vec![&s[0], &s[1]])
        );
        assert_eq!(
            match_symbol(&s, &["step"], true, Some(2)),
            SymbolMatch::Positional(&s[1])
        );
        assert_eq!(
            match_symbol(&s, &["step"], true, Some(3)),
            SymbolMatch::OrdinalOutOfRange {
                ordinal: 3,
                candidates: 2
            }
        );
        assert_eq!(split_ordinal("Foo.bar~2"), ("Foo.bar", Some(2)));
        assert_eq!(split_ordinal("Foo.bar~0"), ("Foo.bar~0", None));
        assert_eq!(split_ordinal("op~"), ("op~", None));
    }

    #[test]
    fn definitions_win_over_declarations_and_case_folding() {
        let s = [rec("Foo.bar", 1, false), rec("Foo.bar", 40, true)];
        assert_eq!(
            match_symbol(&s, &["Foo", "bar"], true, None),
            SymbolMatch::Unique(&s[1])
        );
        let f = [rec("Physics.Advance", 1, true)];
        assert_eq!(
            match_symbol(&f, &["physics", "advance"], false, None),
            SymbolMatch::Unique(&f[0])
        );
        assert_eq!(
            match_symbol(&f, &["physics", "advance"], true, None),
            SymbolMatch::NotFound
        );
    }
}
