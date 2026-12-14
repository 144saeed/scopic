//! `scopic-symbols` — `TreeSitter` symbol extractors (§7).

pub mod ts_extractor;

use scopic_plugin_api::{LanguageSpec, RegistryBuilder};
pub use ts_extractor::{DocstringRule, TreeSitterExtractor, TreeSitterLanguageConfig};

static RUST_LANGS: &[LanguageSpec] = &[LanguageSpec {
    name: "rust",
    extensions: &["rs"],
}];

static PYTHON_LANGS: &[LanguageSpec] = &[LanguageSpec {
    name: "python",
    extensions: &["py", "pyi"],
}];

pub static RUST_CONFIG: TreeSitterLanguageConfig = TreeSitterLanguageConfig {
    id: "rust",
    version: 1,
    language: tree_sitter_rust::LANGUAGE,
    languages: RUST_LANGS,
    symbols_query: include_str!("../queries/rust/symbols.scm"),
    comment_kinds: &["line_comment", "block_comment"],
    docstring_rule: DocstringRule::None,
    case_sensitive: true,
    path_separators: &["::", "."],
};

pub static PYTHON_CONFIG: TreeSitterLanguageConfig = TreeSitterLanguageConfig {
    id: "python",
    version: 1,
    language: tree_sitter_python::LANGUAGE,
    languages: PYTHON_LANGS,
    symbols_query: include_str!("../queries/python/symbols.scm"),
    comment_kinds: &["comment"],
    docstring_rule: DocstringRule::PythonFirstStatement,
    case_sensitive: true,
    path_separators: &["."],
};

/// Register all built-in symbol extractors into a [`RegistryBuilder`].
pub fn register_builtins(builder: &mut RegistryBuilder) {
    builder
        .register_extractor(TreeSitterExtractor::new(&RUST_CONFIG))
        .register_extractor(TreeSitterExtractor::new(&PYTHON_CONFIG));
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
}
