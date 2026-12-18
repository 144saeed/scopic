use scopic_ir::{Hash128, HlLineIR, RelPath, SymbolKindIR};
use std::sync::Arc;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ExtractError {
    #[error("source file `{file}` is not valid UTF-8")]
    InvalidUtf8 { file: RelPath },

    #[error("tree-sitter query/language error for `{lang}`: {message}")]
    Parser { lang: &'static str, message: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LanguageSpec {
    pub name: &'static str,
    pub extensions: &'static [&'static str],
}

#[derive(Clone, Debug)]
pub struct SourceFile {
    pub path: RelPath,
    pub bytes: Arc<[u8]>,
    pub content_hash: Hash128,
}

#[derive(Clone, Copy, Debug)]
pub struct NormalizeOpts {
    pub ignore_comments: bool,
}

impl Default for NormalizeOpts {
    fn default() -> Self {
        Self {
            ignore_comments: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileSymbols {
    pub file: RelPath,
    pub lang: &'static str,
    pub content_hash: Hash128,
    pub extractor_version: u32,
    pub symbols: Vec<SymbolRecord>,
    pub parse_errors: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SymbolRecord {
    pub name: String,
    pub qualified: String,
    pub kind: SymbolKindIR,
    pub byte_range: (u32, u32),
    pub lines: (u32, u32),
    pub signature_end_line: u32,
    pub body_hash: Hash128,
    pub is_public: bool,
    pub is_definition: bool,
}

/// Language or format symbol extractor seam (§8.2, H-05).
pub trait Extractor: Send + Sync + 'static {
    fn id(&self) -> &'static str;
    fn version(&self) -> u32;
    fn languages(&self) -> &[LanguageSpec];
    fn case_sensitive(&self) -> bool {
        true
    }

    /// Parse and extract all symbols with normalised body hashes.
    ///
    /// # Errors
    /// Returns [`ExtractError`] if the source file cannot be decoded or parsed.
    fn extract(&self, file: &SourceFile, opts: &NormalizeOpts)
    -> Result<FileSymbols, ExtractError>;

    /// Syntax-highlight a whole text into one [`HlLineIR`] per line (§7.8). Must be
    /// deterministic. The default is plain text (class 0).
    fn highlight_text(&self, text: &str) -> Vec<HlLineIR> {
        plain_lines(text)
    }

    /// Syntax-highlight a 1-based inclusive line range of a file. The whole file is
    /// highlighted so multi-line constructs (block comments, strings) keep their class.
    fn highlight(&self, file: &SourceFile, lines: (u32, u32)) -> Vec<HlLineIR> {
        let text = String::from_utf8_lossy(&file.bytes);
        let start = lines.0.saturating_sub(1) as usize;
        let end = lines.1 as usize;
        self.highlight_text(&text)
            .into_iter()
            .enumerate()
            .filter(|(idx, _)| *idx >= start && *idx < end)
            .map(|(_, line)| line)
            .collect()
    }

    /// Split a language-qualified path into segments (`ns::Foo::bar` -> `["ns", "Foo", "bar"]`).
    fn split_path<'a>(&self, path: &'a str) -> Vec<&'a str> {
        path.split('.').collect()
    }
}

/// Plain (class 0) lines, split like [`str::lines`] (§7.8 fallback for unknown languages).
#[must_use]
pub fn plain_lines(text: &str) -> Vec<HlLineIR> {
    text.lines()
        .map(|l| HlLineIR(vec![(0, l.to_owned())]))
        .collect()
}
