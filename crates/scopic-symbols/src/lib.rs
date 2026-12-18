//! `scopic-symbols` — `TreeSitter` symbol extractors (§7).

pub mod highlight;
pub mod ts_extractor;

use scopic_plugin_api::{LanguageSpec, RegistryBuilder};
pub use ts_extractor::{
    DocstringRule, PostProcess, TreeSitterExtractor, TreeSitterLanguageConfig, Visibility,
};

// §7.1 language table. `.h` defaults to C; map it to C++ with
// `[sources.languages] h = "cpp"` (likewise `cu = "cpp"`).
static RUST_LANGS: &[LanguageSpec] = &[LanguageSpec {
    name: "rust",
    extensions: &["rs"],
}];
static PYTHON_LANGS: &[LanguageSpec] = &[LanguageSpec {
    name: "python",
    extensions: &["py", "pyi"],
}];
static C_LANGS: &[LanguageSpec] = &[LanguageSpec {
    name: "c",
    extensions: &["c", "h"],
}];
static CPP_LANGS: &[LanguageSpec] = &[LanguageSpec {
    name: "cpp",
    extensions: &["cc", "cpp", "cxx", "hpp", "hh", "hxx"],
}];
static TS_LANGS: &[LanguageSpec] = &[LanguageSpec {
    name: "typescript",
    extensions: &["ts", "mts", "cts"],
}];
static TSX_LANGS: &[LanguageSpec] = &[LanguageSpec {
    name: "tsx",
    extensions: &["tsx"],
}];
static JS_LANGS: &[LanguageSpec] = &[LanguageSpec {
    name: "javascript",
    extensions: &["js", "mjs", "cjs", "jsx"],
}];
// Extensions are matched lower-cased, so `.F` / `.F90` are covered.
static FORTRAN_LANGS: &[LanguageSpec] = &[LanguageSpec {
    name: "fortran",
    extensions: &["f", "for", "f77", "f90", "f95", "f03", "f08"],
}];

pub static RUST_CONFIG: TreeSitterLanguageConfig = TreeSitterLanguageConfig {
    id: "rust",
    version: 1,
    language: tree_sitter_rust::LANGUAGE,
    languages: RUST_LANGS,
    symbols_query: include_str!("../queries/rust/symbols.scm"),
    highlights_query: include_str!("../queries/rust/highlights.scm"),
    comment_kinds: &["line_comment", "block_comment"],
    docstring_rule: DocstringRule::None,
    case_sensitive: true,
    path_separators: &["::", "."],
    wrapper_kinds: &[],
    visibility: Visibility::Rust,
    post: PostProcess::RustTraitPaths,
};

pub static PYTHON_CONFIG: TreeSitterLanguageConfig = TreeSitterLanguageConfig {
    id: "python",
    version: 1,
    language: tree_sitter_python::LANGUAGE,
    languages: PYTHON_LANGS,
    symbols_query: include_str!("../queries/python/symbols.scm"),
    highlights_query: include_str!("../queries/python/highlights.scm"),
    comment_kinds: &["comment"],
    docstring_rule: DocstringRule::PythonFirstStatement,
    case_sensitive: true,
    path_separators: &["."],
    wrapper_kinds: &["decorated_definition"],
    visibility: Visibility::Python,
    post: PostProcess::None,
};

pub static C_CONFIG: TreeSitterLanguageConfig = TreeSitterLanguageConfig {
    id: "c",
    version: 1,
    language: tree_sitter_c::LANGUAGE,
    languages: C_LANGS,
    symbols_query: include_str!("../queries/c/symbols.scm"),
    highlights_query: include_str!("../queries/c/highlights.scm"),
    comment_kinds: &["comment"],
    docstring_rule: DocstringRule::None,
    case_sensitive: true,
    path_separators: &["."],
    wrapper_kinds: &[],
    visibility: Visibility::C,
    post: PostProcess::None,
};

pub static CPP_CONFIG: TreeSitterLanguageConfig = TreeSitterLanguageConfig {
    id: "cpp",
    version: 1,
    language: tree_sitter_cpp::LANGUAGE,
    languages: CPP_LANGS,
    symbols_query: include_str!("../queries/cpp/symbols.scm"),
    highlights_query: include_str!("../queries/cpp/highlights.scm"),
    comment_kinds: &["comment"],
    docstring_rule: DocstringRule::None,
    case_sensitive: true,
    path_separators: &["::", "."],
    wrapper_kinds: &["template_declaration"],
    visibility: Visibility::C,
    post: PostProcess::None,
};

pub static TYPESCRIPT_CONFIG: TreeSitterLanguageConfig = TS_BASE;

pub static TSX_CONFIG: TreeSitterLanguageConfig = TreeSitterLanguageConfig {
    id: "tsx",
    language: tree_sitter_typescript::LANGUAGE_TSX,
    languages: TSX_LANGS,
    highlights_query: include_str!("../queries/tsx/highlights.scm"),
    ..TS_BASE
};

/// TSX shares the TypeScript query and rules.
const TS_BASE: TreeSitterLanguageConfig = TreeSitterLanguageConfig {
    id: "typescript",
    version: 1,
    language: tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
    languages: TS_LANGS,
    symbols_query: include_str!("../queries/typescript/symbols.scm"),
    highlights_query: include_str!("../queries/typescript/highlights.scm"),
    comment_kinds: &["comment"],
    docstring_rule: DocstringRule::None,
    case_sensitive: true,
    path_separators: &["."],
    wrapper_kinds: &["export_statement"],
    visibility: Visibility::JavaScript,
    post: PostProcess::None,
};

pub static JAVASCRIPT_CONFIG: TreeSitterLanguageConfig = TreeSitterLanguageConfig {
    id: "javascript",
    version: 1,
    language: tree_sitter_javascript::LANGUAGE,
    languages: JS_LANGS,
    symbols_query: include_str!("../queries/javascript/symbols.scm"),
    highlights_query: include_str!("../queries/javascript/highlights.scm"),
    comment_kinds: &["comment", "html_comment"],
    docstring_rule: DocstringRule::None,
    case_sensitive: true,
    path_separators: &["."],
    wrapper_kinds: &["export_statement"],
    visibility: Visibility::JavaScript,
    post: PostProcess::None,
};

pub static FORTRAN_CONFIG: TreeSitterLanguageConfig = TreeSitterLanguageConfig {
    id: "fortran",
    version: 1,
    language: tree_sitter_fortran::LANGUAGE,
    languages: FORTRAN_LANGS,
    symbols_query: include_str!("../queries/fortran/symbols.scm"),
    highlights_query: include_str!("../queries/fortran/highlights.scm"),
    comment_kinds: &["comment"],
    docstring_rule: DocstringRule::None,
    case_sensitive: false,
    path_separators: &["%", "."],
    wrapper_kinds: &[],
    visibility: Visibility::Always,
    post: PostProcess::FortranTypeBound,
};

/// Every built-in language, in registration order.
pub static ALL_CONFIGS: [&TreeSitterLanguageConfig; 8] = [
    &RUST_CONFIG,
    &PYTHON_CONFIG,
    &C_CONFIG,
    &CPP_CONFIG,
    &TYPESCRIPT_CONFIG,
    &TSX_CONFIG,
    &JAVASCRIPT_CONFIG,
    &FORTRAN_CONFIG,
];

/// Register all built-in symbol extractors into a [`RegistryBuilder`].
pub fn register_builtins(builder: &mut RegistryBuilder) {
    for cfg in ALL_CONFIGS {
        builder.register_extractor(TreeSitterExtractor::new(cfg));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use scopic_ir::SymbolKindIR;
    use scopic_plugin_api::{Extractor, NormalizeOpts, SourceFile};
    use std::sync::Arc;

    fn src_file(path: &str, code: &str) -> SourceFile {
        let bytes: Arc<[u8]> = Arc::from(code.as_bytes());
        let hex = blake3::hash(&bytes).to_hex().as_str()[..32].to_owned();
        SourceFile {
            path: path.to_owned(),
            bytes,
            content_hash: hex,
        }
    }

    #[test]
    fn extracts_rust_struct_and_impl_method() {
        let ext = TreeSitterExtractor::new(&RUST_CONFIG);
        let file = src_file(
            "src/solver.rs",
            "pub struct Solver { dt: f64 }
impl Solver {
    pub fn step(&mut self) -> f64 {
        // comment
        self.dt
    }
}
",
        );
        let syms = ext
            .extract(&file, &NormalizeOpts::default())
            .expect("extract rust");
        assert_eq!(syms.parse_errors, 0);
        assert_eq!(syms.symbols.len(), 2);
        assert_eq!(syms.symbols[0].qualified, "Solver");
        assert_eq!(syms.symbols[0].kind, SymbolKindIR::Struct);
        assert!(syms.symbols[0].is_public);
        assert_eq!(syms.symbols[1].qualified, "Solver.step");
        assert_eq!(syms.symbols[1].kind, SymbolKindIR::Method);
        assert_eq!(syms.symbols[1].lines, (3, 6));
    }

    #[test]
    fn extracts_python_class_and_ignores_docstring_in_hash() {
        let ext = TreeSitterExtractor::new(&PYTHON_CONFIG);
        let f1 = src_file(
            "model.py",
            "class Integrator:
    def advance(self, x):
        \"\"\"Doc v1.\"\"\"
        return x + 1
",
        );
        let f2 = src_file(
            "model.py",
            "class Integrator:
    def advance(self, x):
        \"\"\"Doc v2 changed.\"\"\"
        return x + 1
",
        );
        let s1 = ext
            .extract(&f1, &NormalizeOpts::default())
            .expect("extract py 1");
        let s2 = ext
            .extract(&f2, &NormalizeOpts::default())
            .expect("extract py 2");
        assert_eq!(s1.symbols.len(), 2);
        assert_eq!(s1.symbols[1].qualified, "Integrator.advance");
        assert_eq!(s1.symbols[1].body_hash, s2.symbols[1].body_hash);
    }

    #[test]
    fn rust_trait_method_clashing_with_inherent_gets_trait_path() {
        let ext = TreeSitterExtractor::new(&RUST_CONFIG);
        let file = src_file(
            "s.rs",
            "struct Solver;\nimpl Solver { fn step(&self) {} }\nimpl Run for Solver { fn step(&self) {} }\nimpl Run for Other { fn go(&self) {} }\n",
        );
        let syms = ext
            .extract(&file, &NormalizeOpts::default())
            .expect("extract");
        let q: Vec<&str> = syms.symbols.iter().map(|s| s.qualified.as_str()).collect();
        assert_eq!(
            q,
            vec![
                "Solver",
                "Solver.step",
                "Solver.Run.step",
                "Solver.step",
                "Other.go"
            ]
        );
        let m = |path: &[&str]| scopic_plugin_api::match_symbol(&syms.symbols, path, true, None);
        assert!(
            matches!(m(&["Solver", "step"]), scopic_plugin_api::SymbolMatch::Ambiguous(c) if c.len() == 2)
        );
        assert!(
            matches!(m(&["Solver", "Run", "step"]), scopic_plugin_api::SymbolMatch::Unique(r) if r.lines == (3, 3))
        );
        assert!(
            matches!(
                m(&["Other", "go"]),
                scopic_plugin_api::SymbolMatch::Unique(_)
            ),
            "no alias without a clash"
        );
    }

    #[test]
    fn python_decorated_definition_range_includes_decorators() {
        let ext = TreeSitterExtractor::new(&PYTHON_CONFIG);
        let file = src_file(
            "d.py",
            "class A:\n    @property\n    def x(self):\n        return 1\n",
        );
        let syms = ext
            .extract(&file, &NormalizeOpts::default())
            .expect("extract");
        let x = syms
            .symbols
            .iter()
            .find(|s| s.qualified == "A.x")
            .expect("A.x");
        assert_eq!(x.lines, (2, 4));
    }
}
