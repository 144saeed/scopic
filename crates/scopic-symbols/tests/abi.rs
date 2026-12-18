//! Every vendored grammar loads into the linked tree-sitter runtime (ABI compatibility).
use tree_sitter::{Language, Parser};

#[test]
fn all_grammars_load_and_parse() {
    let langs: [(&str, Language, &str); 8] = [
        ("rust", tree_sitter_rust::LANGUAGE.into(), "fn f() {}"),
        (
            "python",
            tree_sitter_python::LANGUAGE.into(),
            "def f(): pass",
        ),
        (
            "c",
            tree_sitter_c::LANGUAGE.into(),
            "int f(void) { return 0; }",
        ),
        (
            "cpp",
            tree_sitter_cpp::LANGUAGE.into(),
            "namespace n { int f(); }",
        ),
        (
            "javascript",
            tree_sitter_javascript::LANGUAGE.into(),
            "function f() {}",
        ),
        (
            "typescript",
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            "function f(): void {}",
        ),
        (
            "tsx",
            tree_sitter_typescript::LANGUAGE_TSX.into(),
            "const C = () => <div/>;",
        ),
        (
            "fortran",
            tree_sitter_fortran::LANGUAGE.into(),
            "subroutine s\nend subroutine s\n",
        ),
    ];
    for (name, lang, src) in langs {
        let mut p = Parser::new();
        p.set_language(&lang)
            .unwrap_or_else(|e| panic!("{name}: incompatible ABI {}: {e}", lang.abi_version()));
        let tree = p.parse(src, None).expect("parse");
        assert!(
            !tree.root_node().has_error(),
            "{name}: {}",
            tree.root_node().to_sexp()
        );
    }
}
