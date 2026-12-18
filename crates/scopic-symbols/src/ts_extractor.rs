use scopic_ir::{HlLineIR, SymbolKindIR};
use scopic_plugin_api::{
    ExtractError, Extractor, FileSymbols, LanguageSpec, NormalizeOpts, SourceFile, SymbolRecord,
};
use std::collections::BTreeMap;
use tree_sitter::{Node, Parser, Query, QueryCursor, StreamingIterator};
use tree_sitter_language::LanguageFn;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocstringRule {
    None,
    PythonFirstStatement,
}

pub struct TreeSitterLanguageConfig {
    pub id: &'static str,
    pub version: u32,
    pub language: LanguageFn,
    pub languages: &'static [LanguageSpec],
    pub symbols_query: &'static str,
    pub comment_kinds: &'static [&'static str],
    pub docstring_rule: DocstringRule,
    pub case_sensitive: bool,
    pub path_separators: &'static [&'static str],
}

pub struct TreeSitterExtractor {
    cfg: &'static TreeSitterLanguageConfig,
    query: Query,
}

impl TreeSitterExtractor {
    /// Compile the `TreeSitter` query for a static language configuration.
    ///
    /// # Panics
    /// Panics if the embedded `symbols.scm` query is invalid (caught by unit tests).
    #[must_use]
    pub fn new(cfg: &'static TreeSitterLanguageConfig) -> Self {
        let lang = cfg.language.into();
        let query = Query::new(&lang, cfg.symbols_query)
            .unwrap_or_else(|e| panic!("invalid symbols.scm for {}: {e}", cfg.id));
        Self { cfg, query }
    }

    /// One record: qualified path from enclosing containers, range, hash, visibility.
    fn make_record(
        &self,
        name_node_def: Node<'_>,
        name: String,
        mut kind: SymbolKindIR,
        containers: &BTreeMap<usize, String>,
        file: &SourceFile,
        opts: NormalizeOpts,
    ) -> SymbolRecord {
        // Python: a decorated definition's range includes its decorators (§7.3).
        let def_node = match name_node_def.parent() {
            Some(p) if p.kind() == "decorated_definition" => p,
            _ => name_node_def,
        };
        let mut chain = Vec::new();
        let mut anc = def_node.parent();
        while let Some(parent) = anc {
            if let Some(cname) = containers.get(&parent.id()) {
                chain.push(cname.clone());
            }
            anc = parent.parent();
        }
        chain.reverse();

        if !chain.is_empty() && kind == SymbolKindIR::Function {
            kind = SymbolKindIR::Method;
        }
        chain.push(name.clone());
        let qualified = chain.join(".");

        let start_byte = u32::try_from(def_node.start_byte()).unwrap_or(u32::MAX);
        let end_byte = u32::try_from(def_node.end_byte()).unwrap_or(u32::MAX);
        let start_line = u32::try_from(def_node.start_position().row + 1).unwrap_or(u32::MAX);
        let end_line = u32::try_from(def_node.end_position().row + 1).unwrap_or(u32::MAX);
        let signature_end_line = def_node
            .child_by_field_name("body")
            .and_then(|b| u32::try_from(b.start_position().row + 1).ok())
            .unwrap_or(start_line);

        let body_hash = self.hash_subtree(def_node, &file.bytes, opts);
        let is_public = is_symbol_public(self.cfg.id, name_node_def, &name);

        SymbolRecord {
            name,
            qualified,
            kind,
            byte_range: (start_byte, end_byte),
            lines: (start_line, end_line),
            signature_end_line,
            body_hash,
            is_public,
            is_definition: true,
        }
    }

    fn hash_subtree(&self, root: Node<'_>, src: &[u8], opts: NormalizeOpts) -> String {
        let mut hasher = blake3::Hasher::new();
        let mut stack = vec![root];

        while let Some(node) = stack.pop() {
            if opts.ignore_comments && self.cfg.comment_kinds.contains(&node.kind()) {
                continue;
            }
            if opts.ignore_comments
                && self.cfg.docstring_rule == DocstringRule::PythonFirstStatement
                && is_python_docstring(node)
            {
                continue;
            }

            if node.child_count() == 0 {
                hasher.update(&node.kind_id().to_le_bytes());
                if let Ok(text) = node.utf8_text(src) {
                    if self.cfg.case_sensitive {
                        hasher.update(text.as_bytes());
                    } else {
                        hasher.update(text.to_ascii_lowercase().as_bytes());
                    }
                }
            } else {
                let count = node.child_count();
                for idx in (0..count).rev() {
                    if let Some(child) = node.child(idx) {
                        stack.push(child);
                    }
                }
            }
        }

        let hex = hasher.finalize().to_hex();
        hex.as_str()[..32].to_owned()
    }
}

fn is_python_docstring(node: Node<'_>) -> bool {
    if node.kind() != "expression_statement" {
        return false;
    }
    let Some(first_child) = node.named_child(0) else {
        return false;
    };
    if first_child.kind() != "string" {
        return false;
    }
    node.parent()
        .is_some_and(|p| p.kind() == "block" && p.named_child(0) == Some(node))
}

fn parse_definition_kind(capture_name: &str) -> Option<SymbolKindIR> {
    let suffix = capture_name.strip_prefix("definition.")?;
    match suffix {
        "function" => Some(SymbolKindIR::Function),
        "method" => Some(SymbolKindIR::Method),
        "struct" => Some(SymbolKindIR::Struct),
        "class" => Some(SymbolKindIR::Class),
        "enum" => Some(SymbolKindIR::Enum),
        "trait" => Some(SymbolKindIR::Trait),
        "interface" => Some(SymbolKindIR::Interface),
        "module" => Some(SymbolKindIR::Module),
        "macro" => Some(SymbolKindIR::Macro),
        "constant" => Some(SymbolKindIR::Constant),
        "type" => Some(SymbolKindIR::Type),
        "subroutine" => Some(SymbolKindIR::Subroutine),
        "program" => Some(SymbolKindIR::Program),
        _ => None,
    }
}

fn count_parse_errors(root: Node<'_>) -> u32 {
    let mut errors = 0u32;
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.is_error() || node.is_missing() {
            errors = errors.saturating_add(1);
        }
        for idx in 0..node.child_count() {
            if let Some(child) = node.child(idx) {
                stack.push(child);
            }
        }
    }
    errors
}

fn clean_container_label(raw: &str) -> String {
    raw.split('<').next().unwrap_or(raw).trim().to_owned()
}

impl Extractor for TreeSitterExtractor {
    fn id(&self) -> &'static str {
        self.cfg.id
    }

    fn version(&self) -> u32 {
        self.cfg.version
    }

    fn languages(&self) -> &[LanguageSpec] {
        self.cfg.languages
    }

    fn case_sensitive(&self) -> bool {
        self.cfg.case_sensitive
    }

    fn split_path<'a>(&self, path: &'a str) -> Vec<&'a str> {
        let mut parts = vec![path];
        for &sep in self.cfg.path_separators {
            parts = parts.into_iter().flat_map(|s| s.split(sep)).collect();
        }
        parts.into_iter().filter(|s| !s.is_empty()).collect()
    }

    fn extract(
        &self,
        file: &SourceFile,
        opts: &NormalizeOpts,
    ) -> Result<FileSymbols, ExtractError> {
        let src_str = std::str::from_utf8(&file.bytes).map_err(|_| ExtractError::InvalidUtf8 {
            file: file.path.clone(),
        })?;

        let mut parser = Parser::new();
        parser
            .set_language(&self.cfg.language.into())
            .map_err(|e| ExtractError::Parser {
                lang: self.cfg.id,
                message: e.to_string(),
            })?;

        let tree = parser
            .parse(src_str, None)
            .ok_or_else(|| ExtractError::Parser {
                lang: self.cfg.id,
                message: "tree-sitter returned no syntax tree".to_owned(),
            })?;

        let root = tree.root_node();
        let parse_errors = count_parse_errors(root);
        let capture_names = self.query.capture_names();
        let name_idx = self.query.capture_index_for_name("name");

        let mut containers: BTreeMap<usize, String> = BTreeMap::new();
        let mut raw_defs: Vec<(Node<'_>, String, SymbolKindIR)> = Vec::new();

        let mut cursor = QueryCursor::new();
        let mut matches = cursor.matches(&self.query, root, file.bytes.as_ref());

        while let Some(m) = matches.next() {
            let name_text = name_idx
                .and_then(|ni| m.captures().iter().find(|c| c.index == ni))
                .and_then(|c| c.node.utf8_text(&file.bytes).ok())
                .map(clean_container_label);

            let Some(name_str) = name_text else {
                continue;
            };

            for cap in m.captures() {
                let cap_name = capture_names[cap.index as usize];
                if cap_name.starts_with("container.") {
                    containers.insert(cap.node.id(), name_str.clone());
                } else if let Some(kind) = parse_definition_kind(cap_name) {
                    raw_defs.push((cap.node, name_str.clone(), kind));
                }
            }
        }

        let mut symbols = Vec::with_capacity(raw_defs.len());
        // Rust: methods of `impl Trait for T`, as (index into `symbols`, trait name).
        let mut trait_methods: Vec<(usize, String)> = Vec::new();
        for (name_node_def, name, kind) in raw_defs {
            if let Some(tr) = enclosing_trait_impl(self.cfg.id, name_node_def, &file.bytes) {
                trait_methods.push((symbols.len(), tr));
            }
            symbols.push(self.make_record(name_node_def, name, kind, &containers, file, *opts));
        }

        add_trait_aliases(&mut symbols, &trait_methods);
        symbols.sort_by(|a, b| {
            a.byte_range
                .0
                .cmp(&b.byte_range.0)
                .then(a.qualified.cmp(&b.qualified))
        });

        Ok(FileSymbols {
            file: file.path.clone(),
            lang: self.cfg.id,
            content_hash: file.content_hash.clone(),
            extractor_version: self.cfg.version,
            symbols,
            parse_errors,
        })
    }

    fn highlight(&self, file: &SourceFile, lines: (u32, u32)) -> Vec<HlLineIR> {
        // Plain unhighlighted lines for M0.5 (syntax highlighting added in M2)
        let Ok(text) = std::str::from_utf8(&file.bytes) else {
            return Vec::new();
        };
        let start = lines.0.saturating_sub(1) as usize;
        let end = lines.1 as usize;
        text.lines()
            .enumerate()
            .filter(|(idx, _)| *idx >= start && *idx < end)
            .map(|(_, line)| HlLineIR(vec![(0, line.to_owned())]))
            .collect()
    }
}

/// `impl Trait for Solver { fn step }` clashing with an inherent `Solver.step`: the
/// trait method is also reachable as `Solver.<Trait>.step` (§7.3).
fn add_trait_aliases(symbols: &mut Vec<SymbolRecord>, trait_methods: &[(usize, String)]) {
    let mut extra = Vec::new();
    for (idx, tr) in trait_methods {
        let rec = &symbols[*idx];
        let clash = symbols
            .iter()
            .enumerate()
            .any(|(j, o)| j != *idx && o.qualified == rec.qualified);
        if clash && let Some((head, last)) = rec.qualified.rsplit_once('.') {
            let mut alias = rec.clone();
            alias.qualified = format!("{head}.{tr}.{last}");
            extra.push(alias);
        }
    }
    symbols.extend(extra);
}

/// Rust: the trait name when `node` sits in `impl Trait for Type`.
fn enclosing_trait_impl(lang_id: &str, node: Node<'_>, src: &[u8]) -> Option<String> {
    if lang_id != "rust" {
        return None;
    }
    let mut anc = node.parent();
    while let Some(p) = anc {
        if p.kind() == "impl_item" {
            let tr = p.child_by_field_name("trait")?;
            return tr.utf8_text(src).ok().map(clean_container_label);
        }
        anc = p.parent();
    }
    None
}

fn is_symbol_public(lang_id: &str, node: Node<'_>, name: &str) -> bool {
    match lang_id {
        "rust" => (0..node.child_count())
            .filter_map(|i| node.child(i))
            .any(|c| c.kind() == "visibility_modifier"),
        "python" => !name.starts_with('_'),
        _ => true,
    }
}
