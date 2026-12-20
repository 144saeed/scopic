//! Generic tree-sitter extractor driven by ScOpic-owned `symbols.scm` queries (§7.3).
//!
//! Capture convention:
//! - `@definition.<kind>` / `@declaration.<kind>` on the node + `@name` on its name;
//!   declarations (C/C++ prototypes, in-class method declarations) get
//!   `is_definition: false`.
//! - `@container.<kind>` + `@name` for nodes that qualify the definitions inside them.
//!   Only type-like containers (`class`, `struct`, `type`, `trait`, `interface`) turn a
//!   function into a method; `module`/namespace containers do not.
//! - A `@name` containing the language's path separator (C++ `ns::Foo::bar`, TS
//!   `A.B`) contributes its leading segments to the qualified path.

use scopic_ir::{HlLineIR, SymbolKindIR};
use scopic_plugin_api::{
    ExtractError, Extractor, FileSymbols, LanguageSpec, NormalizeOpts, SourceFile, SymbolRecord,
};
use std::collections::BTreeMap;
use tree_sitter::{Node, Parser, Query, QueryCursor, StreamingIterator};
use tree_sitter_highlight::HighlightConfiguration;
use tree_sitter_language::LanguageFn;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocstringRule {
    None,
    PythonFirstStatement,
}

/// Best-effort visibility (only used to rank scaffold suggestions).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    /// `pub` modifier.
    Rust,
    /// No leading underscore.
    Python,
    /// Not `static`.
    C,
    /// Exported (or a class member that is not `private`/`#private`).
    JavaScript,
    Always,
}

/// Language-specific post-processing after the generic extraction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PostProcess {
    None,
    /// `impl Trait for T` methods clashing with inherent ones get `T.Trait.m`.
    RustTraitPaths,
    /// Type-bound procedures: `procedure :: Advance => impl` adds `Type.Advance`.
    FortranTypeBound,
}

pub struct TreeSitterLanguageConfig {
    pub id: &'static str,
    pub version: u32,
    pub language: LanguageFn,
    pub languages: &'static [LanguageSpec],
    pub symbols_query: &'static str,
    /// Vendored `highlights.scm` (§7.8).
    pub highlights_query: &'static str,
    pub comment_kinds: &'static [&'static str],
    pub docstring_rule: DocstringRule,
    pub case_sensitive: bool,
    pub path_separators: &'static [&'static str],
    /// Parent nodes whose range belongs to the definition (decorators, `template<…>`,
    /// `export`).
    pub wrapper_kinds: &'static [&'static str],
    pub visibility: Visibility,
    pub post: PostProcess,
}

pub struct TreeSitterExtractor {
    cfg: &'static TreeSitterLanguageConfig,
    query: Query,
    highlight: HighlightConfiguration,
}

/// A container on the qualification chain.
#[derive(Clone, Debug)]
struct Container {
    segments: Vec<String>,
    type_like: bool,
}

/// One `@definition`/`@declaration` capture before qualification.
struct RawDef<'t> {
    node: Node<'t>,
    /// The `@name` node; excluded from the body hash so renames are found by S3.
    name_node: Option<Node<'t>>,
    name: String,
    kind: SymbolKindIR,
    is_definition: bool,
}

impl TreeSitterExtractor {
    /// Compile the `TreeSitter` query for a static language configuration.
    ///
    /// # Panics
    /// Panics if the embedded `symbols.scm` or `highlights.scm` query is invalid
    /// (caught by unit tests).
    #[must_use]
    pub fn new(cfg: &'static TreeSitterLanguageConfig) -> Self {
        let lang: tree_sitter::Language = cfg.language.into();
        let query = Query::new(&lang, cfg.symbols_query)
            .unwrap_or_else(|e| panic!("invalid symbols.scm for {}: {e}", cfg.id));
        let highlight = crate::highlight::build_config(lang, cfg.id, cfg.highlights_query)
            .unwrap_or_else(|e| panic!("invalid highlights.scm for {}: {e}", cfg.id));
        Self {
            cfg,
            query,
            highlight,
        }
    }

    fn split_segments(&self, text: &str) -> Vec<String> {
        let mut parts = vec![text.to_owned()];
        for &sep in self.cfg.path_separators {
            parts = parts
                .iter()
                .flat_map(|s| s.split(sep).map(str::to_owned))
                .collect();
        }
        parts
            .into_iter()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect()
    }

    /// The node whose range is the definition: the capture, widened over wrappers.
    fn range_node<'t>(&self, node: Node<'t>) -> Node<'t> {
        let mut n = node;
        while let Some(p) = n.parent() {
            if self.cfg.wrapper_kinds.contains(&p.kind()) {
                n = p;
            } else {
                break;
            }
        }
        n
    }

    /// One record: qualified path from enclosing containers, range, hash, visibility.
    fn make_record(
        &self,
        def: &RawDef<'_>,
        containers: &BTreeMap<usize, Container>,
        file: &SourceFile,
        opts: NormalizeOpts,
    ) -> SymbolRecord {
        let range_node = self.range_node(def.node);
        let mut chain: Vec<String> = Vec::new();
        let mut innermost_type_like = None;
        let mut anc = def.node.parent();
        let mut ancestors = Vec::new();
        while let Some(parent) = anc {
            if let Some(c) = containers.get(&parent.id()) {
                ancestors.push(c);
                if innermost_type_like.is_none() {
                    innermost_type_like = Some(c.type_like);
                }
            }
            anc = parent.parent();
        }
        for c in ancestors.iter().rev() {
            chain.extend(c.segments.iter().cloned());
        }
        let mut name_segments = self.split_segments(&def.name);
        let name = name_segments.pop().unwrap_or_else(|| def.name.clone());
        chain.extend(name_segments);
        chain.push(name.clone());
        let qualified = chain.join(".");

        let mut kind = def.kind;
        if kind == SymbolKindIR::Function && innermost_type_like == Some(true) {
            kind = SymbolKindIR::Method;
        }

        let start_line = row_u32(range_node.start_position().row);
        // A node ending at column 0 (trailing newline, e.g. `#define`) ends on the line before.
        let end = range_node.end_position();
        let end_line = if end.column == 0 && end.row > range_node.start_position().row {
            u32::try_from(end.row).unwrap_or(u32::MAX)
        } else {
            row_u32(end.row)
        };
        SymbolRecord {
            is_public: self.is_public(def.node, range_node, &name, file),
            name,
            qualified,
            kind,
            byte_range: (
                u32::try_from(range_node.start_byte()).unwrap_or(u32::MAX),
                u32::try_from(range_node.end_byte()).unwrap_or(u32::MAX),
            ),
            lines: (start_line, end_line),
            signature_end_line: signature_end(def.node).unwrap_or(start_line),
            body_hash: self.hash_subtree(
                range_node,
                def.name_node.map(|n| n.id()),
                &file.bytes,
                opts,
            ),
            is_definition: def.is_definition,
        }
    }

    fn is_public(
        &self,
        node: Node<'_>,
        range_node: Node<'_>,
        name: &str,
        file: &SourceFile,
    ) -> bool {
        let has_child = |n: Node<'_>, kind: &str, text: Option<&str>| {
            (0..n.child_count()).filter_map(|i| n.child(i)).any(|c| {
                c.kind() == kind && text.is_none_or(|t| c.utf8_text(&file.bytes).ok() == Some(t))
            })
        };
        match self.cfg.visibility {
            Visibility::Rust => has_child(node, "visibility_modifier", None),
            Visibility::Python => {
                !name.starts_with('_') || (name.starts_with("__") && name.ends_with("__"))
            }
            Visibility::C => !has_child(node, "storage_class_specifier", Some("static")),
            Visibility::JavaScript => {
                if node.kind() == "method_definition" {
                    !name.starts_with('#')
                        && !has_child(node, "accessibility_modifier", Some("private"))
                } else {
                    range_node.kind() == "export_statement"
                }
            }
            Visibility::Always => true,
        }
    }

    /// Normaliser v1 (§7.5) over the definition's leaves, skipping the definition's
    /// own name node (`skip`), comments and docstrings.
    fn hash_subtree(
        &self,
        root: Node<'_>,
        skip: Option<usize>,
        src: &[u8],
        opts: NormalizeOpts,
    ) -> String {
        let mut hasher = blake3::Hasher::new();
        let mut stack = vec![root];

        while let Some(node) = stack.pop() {
            if Some(node.id()) == skip {
                continue;
            }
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
                    // CRLF checkouts (Windows `core.autocrlf`) hash like LF ones.
                    let text = text.replace("\r\n", "\n");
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

    /// Run the query: containers by node id, and raw definitions in match order.
    fn collect<'t>(
        &self,
        root: Node<'t>,
        src: &[u8],
    ) -> (BTreeMap<usize, Container>, Vec<RawDef<'t>>) {
        let capture_names = self.query.capture_names();
        let name_idx = self.query.capture_index_for_name("name");
        let mut containers = BTreeMap::new();
        let mut defs = Vec::new();
        let mut cursor = QueryCursor::new();
        let mut matches = cursor.matches(&self.query, root, src);
        while let Some(m) = matches.next() {
            let name_node = name_idx
                .and_then(|ni| m.captures().iter().find(|c| c.index == ni))
                .map(|c| c.node);
            let Some(name) = name_node
                .and_then(|n| n.utf8_text(src).ok())
                .map(strip_generic_args)
            else {
                continue;
            };
            for cap in m.captures() {
                let cap_name = capture_names[cap.index as usize];
                if let Some(kind) = cap_name.strip_prefix("container.") {
                    containers.insert(
                        cap.node.id(),
                        Container {
                            segments: self.split_segments(&name),
                            type_like: matches!(
                                kind,
                                "class" | "struct" | "type" | "trait" | "interface"
                            ),
                        },
                    );
                } else if let Some((kind, is_definition)) = parse_capture_kind(cap_name) {
                    defs.push(RawDef {
                        node: cap.node,
                        name_node,
                        name: name.clone(),
                        kind,
                        is_definition,
                    });
                }
            }
        }
        (containers, defs)
    }
}

fn named_children(n: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    (0..n.named_child_count())
        .filter_map(move |i| u32::try_from(i).ok().and_then(|i| n.named_child(i)))
}

fn row_u32(row: usize) -> u32 {
    u32::try_from(row + 1).unwrap_or(u32::MAX)
}

/// Last line of the signature: where the token before the body ends (`def f(...):`,
/// `fn f() -> T`, a multi-line parameter list), else the body's first line.
fn signature_end(node: Node<'_>) -> Option<u32> {
    let body = find_body(node)?;
    let row = body
        .prev_sibling()
        .map_or(body.start_position().row, |p| p.end_position().row);
    Some(row_u32(row))
}

/// The definition's body, for `:collapse: signature` (also inside `const f = () => {}`).
fn find_body(node: Node<'_>) -> Option<Node<'_>> {
    if let Some(b) = node.child_by_field_name("body") {
        return Some(b);
    }
    let mut stack: Vec<(Node<'_>, u8)> = named_children(node).map(|c| (c, 1)).collect();
    while let Some((n, depth)) = stack.pop() {
        if let Some(b) = n.child_by_field_name("body") {
            return Some(b);
        }
        if depth < 3 {
            stack.extend(named_children(n).map(|c| (c, depth + 1)));
        }
    }
    None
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

/// `definition.<kind>` → (kind, true); `declaration.<kind>` → (kind, false).
fn parse_capture_kind(capture_name: &str) -> Option<(SymbolKindIR, bool)> {
    let (suffix, is_definition) = if let Some(s) = capture_name.strip_prefix("definition.") {
        (s, true)
    } else {
        (capture_name.strip_prefix("declaration.")?, false)
    };
    let kind = match suffix {
        "function" => SymbolKindIR::Function,
        "method" => SymbolKindIR::Method,
        "struct" => SymbolKindIR::Struct,
        "class" => SymbolKindIR::Class,
        "enum" => SymbolKindIR::Enum,
        "trait" => SymbolKindIR::Trait,
        "interface" => SymbolKindIR::Interface,
        "module" => SymbolKindIR::Module,
        "macro" => SymbolKindIR::Macro,
        "constant" => SymbolKindIR::Constant,
        "type" => SymbolKindIR::Type,
        "subroutine" => SymbolKindIR::Subroutine,
        "program" => SymbolKindIR::Program,
        _ => return None,
    };
    Some((kind, is_definition))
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

/// Drop balanced generic/template argument lists: `Vec<T>` → `Vec`,
/// `Foo<T>::bar` → `Foo::bar`. Operator names (`operator<`) are kept as they are.
fn strip_generic_args(raw: &str) -> String {
    let raw = raw.trim();
    if raw.contains("operator") {
        return raw.to_owned();
    }
    let mut out = String::with_capacity(raw.len());
    let mut depth = 0usize;
    for c in raw.chars() {
        match c {
            '<' => depth += 1,
            '>' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.trim().to_owned()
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
        let (containers, defs) = self.collect(root, &file.bytes);
        let mut symbols: Vec<SymbolRecord> = Vec::with_capacity(defs.len());
        let mut trait_methods: Vec<(usize, String)> = Vec::new();
        for def in &defs {
            if self.cfg.post == PostProcess::RustTraitPaths
                && let Some(tr) = enclosing_trait_impl(def.node, &file.bytes)
            {
                trait_methods.push((symbols.len(), tr));
            }
            symbols.push(self.make_record(def, &containers, file, *opts));
        }
        promote_out_of_line_methods(&mut symbols);
        match self.cfg.post {
            PostProcess::RustTraitPaths => add_trait_aliases(&mut symbols, &trait_methods),
            PostProcess::FortranTypeBound => {
                add_type_bound_aliases(&mut symbols, root, &file.bytes);
            }
            PostProcess::None => {}
        }
        symbols.sort_by(|a, b| {
            a.byte_range
                .0
                .cmp(&b.byte_range.0)
                .then(a.qualified.cmp(&b.qualified))
        });
        symbols.dedup();

        Ok(FileSymbols {
            file: file.path.clone(),
            lang: self.cfg.id,
            content_hash: file.content_hash.clone(),
            extractor_version: self.cfg.version,
            symbols,
            parse_errors: count_parse_errors(root),
        })
    }

    fn highlight_text(&self, text: &str) -> Vec<HlLineIR> {
        crate::highlight::highlight_text(&self.highlight, text)
    }
}

/// C++ out-of-line `void ns::Foo::bar()` has no type-like ancestor: it is a method when
/// `ns.Foo` is a class or struct in the same file.
fn promote_out_of_line_methods(symbols: &mut [SymbolRecord]) {
    let types: Vec<String> = symbols
        .iter()
        .filter(|s| {
            matches!(
                s.kind,
                SymbolKindIR::Class | SymbolKindIR::Struct | SymbolKindIR::Interface
            )
        })
        .map(|s| s.qualified.clone())
        .collect();
    for s in symbols.iter_mut() {
        if s.kind == SymbolKindIR::Function
            && let Some((parent, _)) = s.qualified.rsplit_once('.')
            && types.iter().any(|t| t == parent)
        {
            s.kind = SymbolKindIR::Method;
        }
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
fn enclosing_trait_impl(node: Node<'_>, src: &[u8]) -> Option<String> {
    let mut anc = node.parent();
    while let Some(p) = anc {
        if p.kind() == "impl_item" {
            let tr = p.child_by_field_name("trait")?;
            return tr.utf8_text(src).ok().map(strip_generic_args);
        }
        anc = p.parent();
    }
    None
}

/// Fortran type-bound procedures: `procedure :: Advance => state_advance` inside
/// `type :: State` makes the implementation reachable as `State.Advance` (and so as
/// `State%Advance`). Names compare ASCII-case-insensitively.
fn add_type_bound_aliases(symbols: &mut Vec<SymbolRecord>, root: Node<'_>, src: &[u8]) {
    let text = |n: Node<'_>| n.utf8_text(src).unwrap_or("").trim().to_owned();
    let mut pairs: Vec<(Node<'_>, String, String)> = Vec::new();
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        stack.extend(named_children(n));
        if n.kind() != "procedure_statement" {
            continue;
        }
        for d in named_children(n) {
            match d.kind() {
                // `procedure :: Advance => state_advance`
                "binding" => {
                    if let Some(binding) = first_named_of(d, "binding_name").map(text) {
                        let target =
                            first_named_of(d, "method_name").map_or_else(|| binding.clone(), text);
                        pairs.push((n, binding, target));
                    }
                }
                // `procedure :: Reset` binds the procedure of the same name.
                "method_name" => pairs.push((n, text(d), text(d))),
                _ => {}
            }
        }
    }
    let mut extra = Vec::new();
    for (n, binding, target) in pairs {
        let Some(type_name) = enclosing_derived_type(n).map(text) else {
            continue;
        };
        let Some(ty) = symbols
            .iter()
            .find(|s| s.kind == SymbolKindIR::Type && s.name.eq_ignore_ascii_case(&type_name))
        else {
            continue;
        };
        let impls: Vec<&SymbolRecord> = symbols
            .iter()
            .filter(|s| {
                matches!(s.kind, SymbolKindIR::Subroutine | SymbolKindIR::Function)
                    && s.name.eq_ignore_ascii_case(&target)
            })
            .collect();
        if let [imp] = impls.as_slice() {
            let mut alias = (*imp).clone();
            alias.qualified = format!("{}.{binding}", ty.qualified);
            alias.kind = SymbolKindIR::Method;
            extra.push(alias);
        }
    }
    symbols.extend(extra);
}

fn first_named_of<'t>(n: Node<'t>, kind: &str) -> Option<Node<'t>> {
    named_children(n).find(|c| c.kind() == kind)
}

fn enclosing_derived_type(n: Node<'_>) -> Option<Node<'_>> {
    let mut anc = n.parent();
    while let Some(p) = anc {
        if p.kind() == "derived_type_definition" {
            return first_named_of(p, "derived_type_statement")
                .and_then(|s| first_named_of(s, "type_name"));
        }
        anc = p.parent();
    }
    None
}
