//! `tree-sitter-highlight` → IR class table v1 (§4.4, §7.8).
//!
//! Each language has a ScOpic-vendored `queries/<lang>/highlights.scm` (concatenated
//! upstream queries; later patterns win). Capture names are mapped onto the fixed IR
//! class table by longest dotted prefix (`function.method` → `function`). Captures with
//! no entry (`embedded`) keep the enclosing class. Output is deterministic: the same
//! text always yields the same segments, and any highlighter error falls back to
//! plain lines.

use scopic_ir::HlLineIR;
use scopic_plugin_api::plain_lines;
use tree_sitter_highlight::{Highlight, HighlightConfiguration, HighlightEvent, Highlighter};

/// IR class indices (§4.4 class table v1).
pub mod class {
    pub const PLAIN: u8 = 0;
    pub const KEYWORD: u8 = 1;
    pub const FUNCTION: u8 = 2;
    pub const TYPE: u8 = 3;
    pub const STRING: u8 = 4;
    pub const NUMBER: u8 = 5;
    pub const COMMENT: u8 = 6;
    pub const OPERATOR: u8 = 7;
    pub const PUNCTUATION: u8 = 8;
    pub const VARIABLE: u8 = 9;
    pub const CONSTANT: u8 = 10;
    pub const ATTRIBUTE: u8 = 11;
    pub const MODULE: u8 = 12;
    pub const PROPERTY: u8 = 13;
    pub const MACRO: u8 = 14;
    pub const LABEL: u8 = 15;
}

/// Recognised capture names → IR class. Changing this table is an IR **major** change
/// (§5 "Highlight class table change").
pub const CAPTURE_CLASSES: &[(&str, u8)] = &[
    ("attribute", class::ATTRIBUTE),
    ("boolean", class::CONSTANT),
    ("comment", class::COMMENT),
    ("constant", class::CONSTANT),
    ("constructor", class::TYPE),
    ("custom_directive", class::ATTRIBUTE),
    ("delimiter", class::PUNCTUATION),
    ("escape", class::STRING),
    ("function", class::FUNCTION),
    ("function.macro", class::MACRO),
    ("function.special", class::MACRO),
    ("keyword", class::KEYWORD),
    ("label", class::LABEL),
    ("module", class::MODULE),
    ("number", class::NUMBER),
    ("operator", class::OPERATOR),
    ("property", class::PROPERTY),
    ("punctuation", class::PUNCTUATION),
    ("string", class::STRING),
    ("tag", class::TYPE),
    ("type", class::TYPE),
    ("variable", class::VARIABLE),
    ("variable.builtin", class::KEYWORD),
];

/// Build the highlight configuration for one language.
///
/// # Errors
/// Returns the query error message if the vendored `highlights.scm` does not compile.
pub fn build_config(
    language: tree_sitter::Language,
    id: &str,
    highlights: &str,
) -> Result<HighlightConfiguration, String> {
    let mut cfg =
        HighlightConfiguration::new(language, id, highlights, "", "").map_err(|e| e.to_string())?;
    let names: Vec<&str> = CAPTURE_CLASSES.iter().map(|(n, _)| *n).collect();
    cfg.configure(&names);
    Ok(cfg)
}

/// Highlight a whole text into one line per [`str::lines`] line.
#[must_use]
pub fn highlight_text(cfg: &HighlightConfiguration, text: &str) -> Vec<HlLineIR> {
    try_highlight(cfg, text).unwrap_or_else(|| plain_lines(text))
}

fn try_highlight(cfg: &HighlightConfiguration, text: &str) -> Option<Vec<HlLineIR>> {
    let mut highlighter = Highlighter::new();
    let events = highlighter
        .highlight(cfg, text.as_bytes(), None, None, |_| None)
        .ok()?;
    let mut lines: Vec<Vec<(u8, String)>> = vec![Vec::new()];
    let mut stack: Vec<u8> = Vec::new();
    for event in events {
        match event.ok()? {
            HighlightEvent::HighlightStart(Highlight(idx)) => {
                stack.push(CAPTURE_CLASSES.get(idx).map_or(class::PLAIN, |(_, c)| *c));
            }
            HighlightEvent::HighlightEnd => {
                stack.pop();
            }
            HighlightEvent::Source { start, end } => {
                let class = stack.last().copied().unwrap_or(class::PLAIN);
                for (i, piece) in text.get(start..end)?.split('\n').enumerate() {
                    if i > 0 {
                        lines.push(Vec::new());
                    }
                    if let Some(line) = lines.last_mut() {
                        push_segment(line, class, piece);
                    }
                }
            }
        }
    }
    let count = text.lines().count();
    lines.resize_with(count, Vec::new);
    Some(lines.into_iter().map(finish_line).collect())
}

/// Append text, merging with the previous segment when the class is the same.
fn push_segment(line: &mut Vec<(u8, String)>, class: u8, text: &str) {
    if text.is_empty() {
        return;
    }
    match line.last_mut() {
        Some((c, s)) if *c == class => s.push_str(text),
        _ => line.push((class, text.to_owned())),
    }
}

/// Drop a CRLF's `\r` (as [`str::lines`] does); an empty line is one empty plain segment.
fn finish_line(mut line: Vec<(u8, String)>) -> HlLineIR {
    if let Some((_, s)) = line.last_mut()
        && s.ends_with('\r')
    {
        s.pop();
        if s.is_empty() {
            line.pop();
        }
    }
    if line.is_empty() {
        line.push((class::PLAIN, String::new()));
    }
    HlLineIR(line)
}
