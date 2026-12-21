//! Golden IR snapshots for `fixtures/maps/*` (§17).
//!
//! For each fixture map: compile it, check the IR invariants and determinism, then
//! compare `manifest.json`, `ports/*.json` and `diagnostics.txt` with
//! `fixtures/golden/<map>/`. Regenerate after an intended change with
//! `SCOPIC_BLESS=1 cargo test -p scopic-testkit --test fixtures` and review the diff.

use camino::Utf8PathBuf;
use scopic_config::MapConfig;
use scopic_engine::{CompileInputs, CompileMode, CompileOutput, compile};
use scopic_ir::{SeverityIR, validate};
use scopic_plugin_api::Registry;
use scopic_source::{DiskMapFs, WorktreeSource};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;

fn fixtures_dir() -> Utf8PathBuf {
    Utf8PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn registry() -> Registry {
    let mut b = Registry::builder();
    scopic_symbols::register_builtins(&mut b);
    scopic_render::register_builtins(&mut b);
    b.build()
}

fn compile_map(name: &str) -> CompileOutput {
    compile_map_dir(&fixtures_dir().join("maps").join(name))
}

fn compile_map_dir(map_dir: &camino::Utf8Path) -> CompileOutput {
    let map_dir = map_dir.to_owned();
    let raw = fs::read_to_string(map_dir.join("scop.toml")).expect("scop.toml");
    let config = MapConfig::from_toml_str(&raw).expect("valid scop.toml");
    let target = map_dir.join(&config.target.path);
    let reg = registry();
    let lock = fs::read_to_string(map_dir.join(scopic_drift::LOCK_FILE))
        .ok()
        .map(|t| scopic_drift::LockFile::parse(&t).expect("valid scop.lock"));
    compile(&CompileInputs {
        config: &config,
        map_files: &DiskMapFs::new(map_dir),
        source: &WorktreeSource::new(target),
        registry: &reg,
        mode: CompileMode::Build,
        lock: lock.as_ref(),
        cache: None,
    })
    .expect("fixture maps compile; problems are diagnostics (AP-8)")
}

/// Rendered snapshot files, keyed by path relative to `fixtures/golden/<map>/`.
fn snapshot(out: &CompileOutput) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    let pretty = |v: &dyn erased::Json| v.pretty() + "\n";
    files.insert("manifest.json".to_owned(), pretty(&out.manifest));
    for (id, port) in &out.ports {
        files.insert(format!("ports/{id}.json"), pretty(port));
    }
    let mut diags = String::new();
    for d in &out.diagnostics {
        let at = match &d.span {
            Some(s) => format!("{}:{}:{}", s.file, s.line, s.col),
            None => String::new(),
        };
        let sev = match d.severity {
            SeverityIR::Error => "error",
            SeverityIR::Warning => "warning",
            SeverityIR::Info => "info",
            SeverityIR::Hint => "hint",
        };
        let _ = writeln!(diags, "{at} {sev} {} {}", d.code, d.message);
    }
    files.insert("diagnostics.txt".to_owned(), diags);
    files
}

mod erased {
    pub trait Json {
        fn pretty(&self) -> String;
    }
    impl<T: serde::Serialize> Json for T {
        fn pretty(&self) -> String {
            serde_json::to_string_pretty(self).expect("serialize IR")
        }
    }
}

fn check_golden(name: &str) {
    let out = compile_map(name);

    if let Err(violations) = validate(&out.manifest, &out.ports, true) {
        panic!("{name}: IR invariants violated: {violations:?}");
    }
    let again = compile_map(name);
    assert_eq!(
        snapshot(&out),
        snapshot(&again),
        "{name}: compilation is not deterministic (DT-1…DT-5)"
    );

    let golden = fixtures_dir().join("golden").join(name);
    let actual = snapshot(&out);
    if std::env::var_os("SCOPIC_BLESS").is_some() {
        let _ = fs::remove_dir_all(&golden);
        for (rel, body) in &actual {
            let path = golden.join(rel);
            fs::create_dir_all(path.parent().expect("parent")).expect("mkdir golden");
            fs::write(&path, body).expect("write golden");
        }
        return;
    }

    let mut expected = BTreeMap::new();
    for entry in walk(&golden) {
        let rel = entry
            .strip_prefix(&golden)
            .expect("prefix")
            .as_str()
            .replace('\\', "/");
        // Tolerate a CRLF checkout; the comparison is on content.
        let body = fs::read_to_string(&entry)
            .expect("read golden")
            .replace("\r\n", "\n");
        expected.insert(rel, body);
    }
    let missing: Vec<&String> = actual
        .keys()
        .filter(|k| !expected.contains_key(*k))
        .collect();
    let stale: Vec<&String> = expected
        .keys()
        .filter(|k| !actual.contains_key(*k))
        .collect();
    assert!(
        missing.is_empty() && stale.is_empty(),
        "{name}: snapshot files differ (new: {missing:?}, stale: {stale:?}); \
         run `SCOPIC_BLESS=1 cargo test -p scopic-testkit --test fixtures`"
    );
    for (rel, body) in &actual {
        let want = &expected[rel];
        if body != want {
            let line = body
                .lines()
                .zip(want.lines())
                .position(|(a, b)| a != b)
                .unwrap_or_else(|| body.lines().count().min(want.lines().count()));
            panic!(
                "{name}/{rel} differs from the golden snapshot at line {}:\n  got:  {}\n  want: {}\n\
                 If the change is intended: `SCOPIC_BLESS=1 cargo test -p scopic-testkit --test fixtures`",
                line + 1,
                body.lines().nth(line).unwrap_or("<eof>"),
                want.lines().nth(line).unwrap_or("<eof>"),
            );
        }
    }
}

fn walk(dir: &camino::Utf8Path) -> Vec<Utf8PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };
    for e in entries.flatten() {
        let Ok(path) = Utf8PathBuf::from_path_buf(e.path()) else {
            continue;
        };
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push(path);
        }
    }
    out.sort();
    out
}

#[test]
fn minimal_map_matches_golden() {
    check_golden("minimal");
}

#[test]
fn golden_path_map_matches_golden() {
    check_golden("golden-path");
    let out = compile_map("golden-path");
    let errors: Vec<_> = out
        .diagnostics
        .iter()
        .filter(|d| matches!(d.severity, SeverityIR::Error | SeverityIR::Warning))
        .collect();
    assert!(errors.is_empty(), "golden path must be clean: {errors:?}");
}

#[test]
fn pathological_map_degrades_to_diagnostics() {
    check_golden("pathological");
    let out = compile_map("pathological");
    let codes: std::collections::BTreeSet<&str> =
        out.diagnostics.iter().map(|d| d.code.as_str()).collect();
    for code in [
        "SCOP-A501",
        "SCOP-I201",
        "SCOP-I202",
        "SCOP-P101",
        "SCOP-P102",
        "SCOP-P103",
        "SCOP-P105",
        "SCOP-P107",
        "SCOP-P108",
        "SCOP-R401",
        "SCOP-R402",
        "SCOP-T303",
        "SCOP-T304",
    ] {
        assert!(
            codes.contains(code),
            "pathological map should report {code}; got {codes:?}"
        );
    }
    assert!(
        out.diagnostics
            .iter()
            .filter_map(|d| d.span.as_ref())
            .all(|s| s.line >= 1 && s.col >= 1),
        "every diagnostic span is 1-based"
    );
}

/// The showcase (`examples/showcase`, `just demo`) must stay clean and valid.
#[test]
fn showcase_example_is_clean() {
    let map = Utf8PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/showcase/.scopic");
    let out = compile_map_dir(&map);
    let problems: Vec<_> = out
        .diagnostics
        .iter()
        .filter(|d| matches!(d.severity, SeverityIR::Error | SeverityIR::Warning))
        .collect();
    assert!(problems.is_empty(), "showcase has problems: {problems:?}");
    if let Err(v) = validate(&out.manifest, &out.ports, true) {
        panic!("showcase IR invariants violated: {v:?}");
    }
    assert_eq!(out.manifest.ports.len(), 8);
}
