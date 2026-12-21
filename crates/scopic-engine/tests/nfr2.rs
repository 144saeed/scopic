//! NFR-2 gate (§17.5): edit → recompiled map in < 200 ms (p95) on a 40-Port map with
//! anchors into Rust and Python sources, using the `serve` cache.
//!
//! The 200 ms gate applies to optimised builds (CI runs this test with `--release`);
//! debug builds check a loose 1 s bound that still catches order-of-magnitude
//! regressions (such as rebuilding the registry per compile).

use scopic_config::MapConfig;
use scopic_engine::{CompileCache, CompileInputs, CompileMode, compile};
use scopic_plugin_api::Registry;
use scopic_source::MemoryFiles;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

const PORTS: usize = 40;
const RUNS: usize = 20;
const GATE: Duration = Duration::from_millis(200);

fn registry() -> Registry {
    let mut b = Registry::builder();
    scopic_symbols::register_builtins(&mut b);
    scopic_render::register_builtins(&mut b);
    b.build()
}

fn rust_module(i: usize, edit: usize) -> String {
    let mut s = format!("//! Module {i}.\n\npub struct Solver{i};\n\nimpl Solver{i} {{\n");
    for f in 0..12 {
        let _ = write!(
            s,
            "    /// Step {f}.\n    pub fn step{f}(&self, x: f64) -> f64 {{\n        let y = x * {f}.0 + {edit}.0;\n        y.sqrt()\n    }}\n\n"
        );
    }
    s.push_str("}\n");
    s
}

fn python_module(i: usize) -> String {
    let mut s = format!("\"\"\"Module {i}.\"\"\"\nimport math\n\n\n");
    for f in 0..12 {
        let _ = write!(
            s,
            "def rhs{f}(u):\n    \"\"\"Rhs {f}.\"\"\"\n    return math.sin(u) * {f}\n\n\n"
        );
    }
    s
}

fn port(i: usize, edit: usize) -> String {
    let parent = if i == 0 {
        String::new()
    } else {
        format!("parent: p{}\n", (i - 1) / 4)
    };
    let id = if i == 0 {
        "index".to_owned()
    } else {
        format!("p{i}")
    };
    let parent = parent.replace("parent: p0\n", "parent: index\n");
    format!(
        "---\nid: {id}\n{parent}---\n# Port {i}\n\nSome prose about the solver, revision {edit}. It uses $x^2$ and {{sym}}`src/m{i}.rs#Solver{i}.step0`.\n\n```{{anchor}} src/m{i}.rs#Solver{i}.step{}\n```\n\n```{{anchor}} src/m{i}.py#rhs{}\n```\n\n```python\nx = {i}\n```\n",
        i % 12,
        (i + 3) % 12
    )
}

struct Corpus {
    map: MemoryFiles,
    src: MemoryFiles,
}

fn corpus(port_edit: usize, src_edit: usize) -> Corpus {
    let mut map = MemoryFiles::new();
    let mut src = MemoryFiles::new();
    for i in 0..PORTS {
        let file = if i == 0 {
            "index.md".to_owned()
        } else {
            format!("p{i}.md")
        };
        let edit = if i == 7 { port_edit } else { 0 };
        map.insert(&file, port(i, edit)).expect("port");
        let code_edit = if i == 11 { src_edit } else { 0 };
        src.insert(&format!("src/m{i}.rs"), rust_module(i, code_edit))
            .expect("rs");
        src.insert(&format!("src/m{i}.py"), python_module(i))
            .expect("py");
    }
    Corpus { map, src }
}

fn p95(mut samples: Vec<Duration>) -> Duration {
    samples.sort();
    samples[(samples.len() * 95).div_ceil(100) - 1]
}

#[test]
fn edit_to_recompiled_map_is_under_200ms_p95() {
    let cfg = MapConfig::from_toml_str(
        "format_version = 1\n[map]\ntitle = \"NFR-2\"\n[drift]\nunbaselined = \"ignore\"\n",
    )
    .expect("config");
    let reg = registry();
    let cache = CompileCache::new();
    let run = |c: &Corpus| {
        let started = Instant::now();
        let out = compile(&CompileInputs {
            config: &cfg,
            map_files: &c.map,
            source: &c.src,
            registry: &reg,
            mode: CompileMode::Dev,
            lock: None,
            cache: Some(&cache),
        })
        .expect("compile");
        assert_eq!(out.manifest.ports.len(), PORTS);
        started.elapsed()
    };

    // Warm up: the first compile fills the cache (that is `serve` start-up, not an edit).
    run(&corpus(0, 0));
    let port_edits: Vec<Duration> = (1..=RUNS).map(|e| run(&corpus(e, 0))).collect();
    let source_edits: Vec<Duration> = (1..=RUNS).map(|e| run(&corpus(0, e))).collect();
    let (pe, se) = (p95(port_edits), p95(source_edits));
    println!("NFR-2: Port edit p95 {pe:?}, source edit p95 {se:?} ({PORTS} Ports)");
    let gate = if cfg!(debug_assertions) {
        Duration::from_secs(1)
    } else {
        GATE
    };
    assert!(pe < gate, "single-Port edit p95 {pe:?} ≥ {gate:?}");
    assert!(se < gate, "source edit p95 {se:?} ≥ {gate:?}");
}
