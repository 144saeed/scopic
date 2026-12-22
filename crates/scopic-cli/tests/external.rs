//! Workflow D (blueprint §7.4, M8 exit): map a codebase you do not own.
//!
//! `init --external` → `check` → `build --single-file` against a repository the map
//! lives outside of, with revision pinning (`SCOP-B606`), remote checks (`SCOP-B609`),
//! `--repin`, the licence notice (`SCOP-B605`) and the read-only guarantee (R-E1).
//! The repository's Git metadata is written by hand (`HEAD`, a loose ref, `config`), so
//! the test needs no `git` binary.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const REV1: &str = "1111111111111111111111111111111111111111";
const REV2: &str = "2222222222222222222222222222222222222222";
const ORIGIN: &str = "https://github.com/example/lib.git";

fn scopic(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_scopic"))
        .current_dir(cwd)
        .args(args)
        .output()
        .expect("run scopic")
}

fn code(o: &Output) -> i32 {
    o.status.code().expect("exit code")
}

fn all(o: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

/// Every file under `dir` with its bytes (the read-only check).
fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(dir: &Path, out: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for e in fs::read_dir(dir).expect("read_dir").flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else {
                out.insert(p.clone(), fs::read(&p).expect("read"));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, &mut out);
    out
}

/// `lib/`: a small crate in a Git repository at `REV1`, with an `origin` remote.
fn third_party_repo(root: &Path) -> PathBuf {
    let lib = root.join("lib");
    fs::create_dir_all(lib.join("src")).expect("src");
    fs::write(
        lib.join("Cargo.toml"),
        "[package]\nname = \"lib\"\nlicense = \"BSD-3-Clause\"\n",
    )
    .expect("cargo");
    fs::write(
        lib.join("src/lib.rs"),
        "pub fn step(x: f64) -> f64 {\n    x + 1.0\n}\n",
    )
    .expect("lib.rs");
    let git = lib.join(".git");
    fs::create_dir_all(git.join("refs/heads")).expect("git");
    fs::write(git.join("HEAD"), "ref: refs/heads/main\n").expect("HEAD");
    fs::write(git.join("refs/heads/main"), format!("{REV1}\n")).expect("ref");
    fs::write(
        git.join("config"),
        format!("[remote \"origin\"]\n\turl = {ORIGIN}\n"),
    )
    .expect("config");
    lib
}

#[test]
fn workflow_d_external_map_end_to_end() {
    let tmp = tempfile::tempdir().expect("tmp");
    let root = tmp.path();
    let lib = third_party_repo(root);
    let before = snapshot(&lib);

    // init --external: the map is created outside the repository and pinned.
    let init = scopic(root, &["init", "--external", "my-map", "--repo", "lib"]);
    assert_eq!(code(&init), 0, "{}", all(&init));
    assert!(all(&init).contains("Pinned to 111111111111 of https://github.com/example/lib.git"));
    let toml = fs::read_to_string(root.join("my-map/scop.toml")).expect("scop.toml");
    assert!(toml.contains("path = \"../lib\""), "{toml}");
    assert!(toml.contains(&format!("revision = \"{REV1}\"")), "{toml}");
    assert!(toml.contains(&format!("remote = \"{ORIGIN}\"")), "{toml}");
    assert!(root.join("my-map/index.md").is_file());

    // check: clean, with --repo and through `[target].path` alike (R-M3).
    for args in [
        &[
            "check", "--map", "my-map", "--repo", "lib", "--deny", "warnings",
        ][..],
        &["check", "--map", "my-map", "--deny", "warnings"][..],
    ] {
        let check = scopic(root, args);
        assert_eq!(code(&check), 0, "{args:?}: {}", all(&check));
    }

    // build --single-file: the licence notice names the remote and licence (R-E4).
    let build = scopic(
        root,
        &["build", "--map", "my-map", "--repo", "lib", "--single-file"],
    );
    assert_eq!(code(&build), 0, "{}", all(&build));
    let out = all(&build);
    assert!(out.contains("SCOP-B605"), "{out}");
    assert!(
        out.contains("from `https://github.com/example/lib.git` (licence: BSD-3-Clause)"),
        "{out}"
    );
    let html = fs::read_to_string(root.join("my-map/dist/index.html")).expect("bundle");
    assert!(
        html.contains(r#""mode":"external""#),
        "the manifest records the mode"
    );

    // The repository was only read (R-E1).
    assert_eq!(
        snapshot(&lib),
        before,
        "ScOpic wrote into the target repository"
    );

    // Upstream moves on: revision ≠ pin is a warning by default (R-E3) …
    fs::write(lib.join(".git/refs/heads/main"), format!("{REV2}\n")).expect("ref");
    let moved = scopic(root, &["check", "--map", "my-map"]);
    assert_eq!(code(&moved), 0, "{}", all(&moved));
    assert!(all(&moved).contains("SCOP-B606"), "{}", all(&moved));
    assert!(
        all(&moved)
            .contains("the target is at 222222222222, but the map is pinned to 111111111111")
    );
    assert_eq!(
        code(&scopic(
            root,
            &["check", "--map", "my-map", "--deny", "warnings"]
        )),
        1
    );

    // … an error with `pin_policy = "error"`, silent with "ignore".
    let strict = toml.replace("[target]\n", "[target]\npin_policy = \"error\"\n");
    fs::write(root.join("my-map/scop.toml"), &strict).expect("policy");
    assert_eq!(code(&scopic(root, &["check", "--map", "my-map"])), 1);
    let lax = toml.replace("[target]\n", "[target]\npin_policy = \"ignore\"\n");
    fs::write(root.join("my-map/scop.toml"), &lax).expect("policy");
    let ignored = scopic(root, &["check", "--map", "my-map", "--deny", "warnings"]);
    assert_eq!(code(&ignored), 0, "{}", all(&ignored));
    fs::write(root.join("my-map/scop.toml"), &toml).expect("restore");

    // Another remote: "is this the same repository?" (B609). SSH and HTTPS forms of
    // one remote are the same.
    let config = lib.join(".git/config");
    fs::write(
        &config,
        "[remote \"origin\"]\n\turl = git@github.com:example/lib.git\n",
    )
    .expect("ssh remote");
    assert!(!all(&scopic(root, &["check", "--map", "my-map"])).contains("SCOP-B609"));
    fs::write(
        &config,
        "[remote \"origin\"]\n\turl = https://github.com/someone/fork\n",
    )
    .expect("fork");
    assert!(all(&scopic(root, &["check", "--map", "my-map"])).contains("SCOP-B609"));

    // --repin records the new revision and remote, in the map dir only.
    let pinned_lib = snapshot(&lib);
    let repin = scopic(
        root,
        &["check", "--map", "my-map", "--repin", "--deny", "warnings"],
    );
    assert_eq!(code(&repin), 0, "{}", all(&repin));
    let toml = fs::read_to_string(root.join("my-map/scop.toml")).expect("scop.toml");
    assert!(toml.contains(&format!("revision = \"{REV2}\"")), "{toml}");
    assert!(
        toml.contains("remote = \"https://github.com/someone/fork\""),
        "{toml}"
    );
    assert!(
        toml.contains("path = \"../lib\""),
        "other keys are kept: {toml}"
    );
    assert_eq!(
        snapshot(&lib),
        pinned_lib,
        "--repin wrote into the target repository"
    );
}

#[test]
fn targets_outside_git_get_an_info_and_cannot_be_repinned() {
    let tmp = tempfile::tempdir().expect("tmp");
    let root = tmp.path();
    let lib = third_party_repo(root);
    fs::remove_dir_all(lib.join(".git")).expect("no git");

    let init = scopic(root, &["init", "--external", "my-map", "--repo", "lib"]);
    assert_eq!(code(&init), 0, "{}", all(&init));
    assert!(all(&init).contains("SCOP-B611"), "{}", all(&init));
    let toml = fs::read_to_string(root.join("my-map/scop.toml")).expect("scop.toml");
    assert!(!toml.contains("revision"), "{toml}");

    let check = scopic(root, &["check", "--map", "my-map", "--deny", "warnings"]);
    assert_eq!(code(&check), 0, "info only: {}", all(&check));
    assert!(all(&check).contains("SCOP-B611"));
    assert_eq!(
        code(&scopic(root, &["check", "--map", "my-map", "--repin"])),
        2
    );

    // An external map dir inside the repository is refused.
    let inside = scopic(root, &["init", "--external", "lib/map", "--repo", "lib"]);
    assert_eq!(code(&inside), 2, "{}", all(&inside));
}
