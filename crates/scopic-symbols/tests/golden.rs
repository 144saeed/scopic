//! Extractor goldens for every built-in language (M2 exit). Each `golden/<lang>/input.*`
//! lists to `expected.txt`; regenerate with `SCOPIC_BLESS=1 cargo test -p scopic-symbols
//! --test golden` and review the diff.

use scopic_plugin_api::{Extractor, NormalizeOpts, SourceFile, match_symbol};
use scopic_symbols::{ALL_CONFIGS, TreeSitterExtractor};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::Arc;

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn input_for(lang: &str) -> (String, Vec<u8>) {
    let dir = golden_dir().join(lang);
    let entry = std::fs::read_dir(&dir)
        .expect("golden dir")
        .flatten()
        .find(|e| e.file_name().to_string_lossy().starts_with("input."))
        .unwrap_or_else(|| panic!("no input for {lang}"));
    let name = entry.file_name().to_string_lossy().into_owned();
    let bytes = std::fs::read(entry.path()).expect("read input");
    (name, bytes)
}

fn render(ext: &TreeSitterExtractor, path: &str, bytes: Vec<u8>) -> (String, u32) {
    let bytes: Arc<[u8]> = Arc::from(bytes.into_boxed_slice());
    let file = SourceFile {
        path: path.to_owned(),
        content_hash: blake3::hash(&bytes).to_hex().as_str()[..32].to_owned(),
        bytes,
    };
    let syms = ext
        .extract(&file, &NormalizeOpts::default())
        .expect("extract");
    let mut out = String::new();
    for s in &syms.symbols {
        let _ = writeln!(
            out,
            "L{}-{} sig={} {:<10} {:<5} {:<3} {}",
            s.lines.0,
            s.lines.1,
            s.signature_end_line,
            format!("{:?}", s.kind),
            if s.is_definition { "def" } else { "decl" },
            if s.is_public { "pub" } else { "-" },
            s.qualified,
        );
    }
    (out, syms.parse_errors)
}

#[test]
fn extractor_goldens() {
    let bless = std::env::var_os("SCOPIC_BLESS").is_some();
    let mut failures = Vec::new();
    for cfg in ALL_CONFIGS {
        let ext = TreeSitterExtractor::new(cfg);
        let (name, bytes) = input_for(cfg.id);
        let (actual, parse_errors) = render(&ext, &name, bytes);
        assert_eq!(
            parse_errors, 0,
            "{}: golden input must parse cleanly",
            cfg.id
        );
        let expected_path = golden_dir().join(cfg.id).join("expected.txt");
        if bless {
            std::fs::write(&expected_path, &actual).expect("write golden");
            continue;
        }
        let expected = std::fs::read_to_string(&expected_path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        if expected != actual {
            failures.push(format!(
                "── {} ──\nexpected:\n{expected}actual:\n{actual}",
                cfg.id
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{}\nIf intended: SCOPIC_BLESS=1 cargo test -p scopic-symbols --test golden",
        failures.join("\n")
    );
}

/// The §7.3 qualification rules, checked through the matcher users actually hit.
#[test]
fn qualification_rules_resolve_as_documented() {
    let unique = |lang: &str, path: &str| {
        let cfg = ALL_CONFIGS.iter().find(|c| c.id == lang).expect("lang");
        let ext = TreeSitterExtractor::new(cfg);
        let (name, bytes) = input_for(lang);
        let bytes: Arc<[u8]> = Arc::from(bytes.into_boxed_slice());
        let file = SourceFile {
            path: name,
            content_hash: String::new(),
            bytes,
        };
        let syms = ext
            .extract(&file, &NormalizeOpts::default())
            .expect("extract");
        match match_symbol(
            &syms.symbols,
            &ext.split_path(path),
            ext.case_sensitive(),
            None,
        ) {
            scopic_plugin_api::SymbolMatch::Unique(r) => Some((r.lines.0, r.is_definition)),
            _ => None,
        }
    };
    // C++: the out-of-line definition wins over the in-class declaration.
    assert_eq!(unique("cpp", "ns::Foo::bar"), Some((26, true)));
    assert_eq!(unique("cpp", "Foo::bar"), Some((26, true)));
    assert_eq!(unique("cpp", "a::b::Box::get"), Some((19, true)));
    // C: the definition wins over the prototype.
    assert_eq!(unique("c", "helper"), Some((6, true)));
    // Fortran: case-insensitive, `%` separator, type-bound binding → implementation.
    assert_eq!(unique("fortran", "physics%state%advance"), Some((10, true)));
    assert_eq!(unique("fortran", "State%Reset"), Some((17, true)));
    assert_eq!(unique("fortran", "ENERGY"), Some((22, true)));
    // TS: namespace members, class methods, exported arrow functions.
    assert_eq!(unique("typescript", "Geo.dist"), Some((5, true)));
    assert_eq!(unique("typescript", "Solver.step"), Some((12, true)));
    assert_eq!(unique("typescript", "advance"), Some((31, true)));
    assert_eq!(unique("typescript", "overloaded"), Some((27, true)));
    // Rust: trait method clashing with an inherent one.
    assert_eq!(unique("rust", "Solver.Integrate.step"), Some((24, true)));
    assert_eq!(
        unique("rust", "Solver.step"),
        None,
        "ambiguous: inherent + trait impl"
    );
    // Python: decorated method range starts at the decorator.
    assert_eq!(unique("python", "Model.rhs"), Some((14, true)));
}

const CLASS_TAGS: [&str; 16] = [
    "", "kw", "fn", "ty", "str", "num", "cmt", "op", "pun", "var", "const", "attr", "mod", "prop",
    "mac", "lbl",
];

/// `{tag:text}` per highlighted segment; plain text as is.
fn render_highlight(lines: &[scopic_ir::HlLineIR]) -> String {
    let mut out = String::new();
    for line in lines {
        for (class, text) in &line.0 {
            match CLASS_TAGS.get(usize::from(*class)) {
                Some(&"") => out.push_str(text),
                Some(tag) => {
                    let _ = write!(out, "{{{tag}:{text}}}");
                }
                None => {
                    let _ = write!(out, "{{?{class}:{text}}}");
                }
            }
        }
        out.push('\n');
    }
    out
}

/// Highlight goldens (§7.8): lossless, deterministic, one line per source line.
#[test]
fn highlight_goldens() {
    let bless = std::env::var_os("SCOPIC_BLESS").is_some();
    let mut failures = Vec::new();
    for cfg in ALL_CONFIGS {
        let ext = TreeSitterExtractor::new(cfg);
        let (_, bytes) = input_for(cfg.id);
        let text = String::from_utf8(bytes).expect("utf-8 input");
        let lines = ext.highlight_text(&text);
        assert_eq!(lines.len(), text.lines().count(), "{}: line count", cfg.id);
        for (hl, src) in lines.iter().zip(text.lines()) {
            let joined: String = hl.0.iter().map(|(_, t)| t.as_str()).collect();
            assert_eq!(joined, src, "{}: highlighting must be lossless", cfg.id);
            assert!(
                hl.0.iter().all(|(c, _)| *c < 16),
                "{}: class out of table",
                cfg.id
            );
        }
        assert_eq!(
            lines,
            ext.highlight_text(&text),
            "{}: deterministic",
            cfg.id
        );
        assert!(
            lines.iter().flat_map(|l| &l.0).any(|(c, _)| *c == 1),
            "{}: keywords must be highlighted",
            cfg.id
        );

        let actual = render_highlight(&lines);
        let expected_path = golden_dir().join(cfg.id).join("highlight.txt");
        if bless {
            std::fs::write(&expected_path, &actual).expect("write golden");
            continue;
        }
        let expected = std::fs::read_to_string(&expected_path)
            .unwrap_or_default()
            .replace("\r\n", "\n");
        if expected != actual {
            failures.push(format!(
                "── {} ──\nexpected:\n{expected}actual:\n{actual}",
                cfg.id
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{}\nIf intended: SCOPIC_BLESS=1 cargo test -p scopic-symbols --test golden",
        failures.join("\n")
    );
}

#[test]
fn highlight_handles_crlf_and_trailing_lines() {
    let cfg = ALL_CONFIGS.iter().find(|c| c.id == "rust").expect("rust");
    let ext = TreeSitterExtractor::new(cfg);
    let lines = ext.highlight_text("fn a() {}\r\n\r\n// x\r\n");
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[1].0, vec![(0, String::new())]);
    assert_eq!(lines[2].0, vec![(6, "// x".to_owned())]);
    assert_eq!(lines[0].0.first(), Some(&(1, "fn".to_owned())));
}

/// Normaliser v1 (§7.5): a CRLF checkout hashes like the LF original, also inside
/// multi-line string literals.
#[test]
fn body_hash_ignores_line_endings() {
    use scopic_plugin_api::{NormalizeOpts, SourceFile};
    let cfg = ALL_CONFIGS.iter().find(|c| c.id == "rust").expect("rust");
    let ext = TreeSitterExtractor::new(cfg);
    let lf = "fn f() -> &'static str {\n    // c\n    \"a\nb\"\n}\n";
    let hash = |text: &str| {
        let file = SourceFile {
            path: "a.rs".to_owned(),
            content_hash: String::new(),
            bytes: text.as_bytes().to_vec().into(),
        };
        let syms = ext
            .extract(
                &file,
                &NormalizeOpts {
                    ignore_comments: true,
                },
            )
            .expect("extract");
        syms.symbols[0].body_hash.clone()
    };
    assert_eq!(hash(lf), hash(&lf.replace('\n', "\r\n")));
    assert_ne!(hash(lf), hash(&lf.replace("\"a\nb\"", "\"a\nc\"")));
}
