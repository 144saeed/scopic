//! NFR-1 gate (§5.8.3, §17.5): `scopic init` on a 50k-LOC mixed corpus (Rust, C++,
//! Python, Fortran) in < 3 s, p95 of 5 runs. It runs the real binary, so the time
//! includes building the registry, scanning, parsing and baselining the anchors.
//!
//! The 3 s gate applies to optimised builds (CI runs this test with `--release`);
//! debug builds use a 5k-LOC corpus and a loose 10 s bound.

#[path = "../../../xtask/src/corpus.rs"]
#[allow(dead_code)]
mod corpus;

use std::fs;
use std::process::Command;
use std::time::{Duration, Instant};

const RUNS: usize = 5;

#[test]
fn init_on_a_50k_loc_corpus_is_under_3s_p95() {
    let (lines, gate) = if cfg!(debug_assertions) {
        (5_000, Duration::from_secs(10))
    } else {
        (50_000, Duration::from_secs(3))
    };
    let dir = tempfile::tempdir().expect("tempdir");
    let stats = corpus::generate(dir.path(), lines).expect("corpus");
    assert!(stats.lines >= lines);

    let mut samples = Vec::with_capacity(RUNS);
    for _ in 0..RUNS {
        let _ = fs::remove_dir_all(dir.path().join(".scopic"));
        let start = Instant::now();
        let out = Command::new(env!("CARGO_BIN_EXE_scopic"))
            .current_dir(dir.path())
            .arg("init")
            .output()
            .expect("run scopic init");
        samples.push(start.elapsed());
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let check = Command::new(env!("CARGO_BIN_EXE_scopic"))
        .current_dir(dir.path())
        .args(["check", "--deny", "warnings"])
        .output()
        .expect("run scopic check");
    assert!(
        check.status.success(),
        "the scaffold checks clean: {}",
        String::from_utf8_lossy(&check.stderr)
    );

    samples.sort();
    let p95 = samples[(samples.len() * 95).div_ceil(100) - 1];
    println!(
        "NFR-1: init p95 {p95:?} over {RUNS} runs ({} files, {} lines, {} modules)",
        stats.files, stats.lines, stats.modules
    );
    assert!(p95 < gate, "init p95 {p95:?} ≥ {gate:?}");
}
