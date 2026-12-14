//! End-to-end CLI behaviour: exit codes (§13.3), map discovery, `init`, build gating.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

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

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// A repo with a fresh map; `extra` is appended to the root Port.
fn repo_with_map(extra: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tempdir");
    assert_eq!(code(&scopic(dir.path(), &["init"])), 0);
    let index = dir.path().join(".scopic/index.md");
    let mut body = fs::read_to_string(&index).expect("index");
    body.push_str(extra);
    fs::write(&index, body).expect("write index");
    dir
}

#[test]
fn init_refuses_to_overwrite_and_writes_gitignore() {
    let dir = repo_with_map("");
    assert_eq!(
        fs::read_to_string(dir.path().join(".scopic/.gitignore")).expect("gitignore"),
        "dist/\n.cache/\n"
    );
    let again = scopic(dir.path(), &["init"]);
    assert_eq!(code(&again), 2, "{}", stderr(&again));
    assert!(stderr(&again).contains("already exists"));
}

#[test]
fn check_discovers_the_map_from_a_subdirectory() {
    let dir = repo_with_map("");
    let sub = dir.path().join("src/deep");
    fs::create_dir_all(&sub).expect("mkdir");
    let out = scopic(&sub, &["check"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));

    let nowhere = tempfile::tempdir().expect("tempdir");
    assert_eq!(code(&scopic(nowhere.path(), &["check"])), 2);
}

#[test]
fn errors_exit_1_and_build_writes_nothing_without_keep_going() {
    let dir = repo_with_map("\nSee {port}`missing-port`.\n");
    let check = scopic(dir.path(), &["check"]);
    assert_eq!(code(&check), 1);
    assert!(stderr(&check).contains("index.md:"), "{}", stderr(&check));

    let out_dir = dir.path().join("out");
    let out = out_dir.to_str().expect("utf8");
    assert_eq!(code(&scopic(dir.path(), &["build", "-o", out])), 1);
    assert!(!out_dir.exists(), "strict build must not write a bundle");

    assert_eq!(
        code(&scopic(dir.path(), &["build", "--keep-going", "-o", out])),
        1
    );
    assert!(out_dir.join("index.html").exists());

    assert_eq!(
        code(&scopic(dir.path(), &["build", "--allow-errors", "-o", out])),
        0
    );
}

#[test]
fn warnings_fail_only_with_deny_and_formats_are_machine_readable() {
    // An unknown frontmatter key is a warning (SCOP-P108).
    let dir = repo_with_map("");
    let index = dir.path().join(".scopic/index.md");
    let body = fs::read_to_string(&index).expect("index").replacen(
        "id: index",
        "id: index\ncolour: red",
        1,
    );
    fs::write(&index, body).expect("write");

    assert_eq!(code(&scopic(dir.path(), &["check"])), 0);
    assert_eq!(
        code(&scopic(dir.path(), &["check", "--deny", "warnings"])),
        1
    );

    let json = scopic(dir.path(), &["check", "--format", "json"]);
    let doc: serde_json::Value = serde_json::from_slice(&json.stdout).expect("json document");
    assert_eq!(doc["ok"], true);
    assert_eq!(doc["diagnostics"][0]["code"], "SCOP-P108");

    let gh = String::from_utf8(scopic(dir.path(), &["check", "--format", "github"]).stdout)
        .expect("utf8");
    assert!(
        gh.starts_with("::warning file=.scopic/index.md,line="),
        "{gh}"
    );
}

#[test]
fn configuration_problems_exit_2() {
    let dir = repo_with_map("");
    let toml = dir.path().join(".scopic/scop.toml");
    let original = fs::read_to_string(&toml).expect("toml");

    fs::write(
        &toml,
        original.replace("path = \"..\"", "path = \"../nope\""),
    )
    .expect("write");
    let missing_target = scopic(dir.path(), &["check"]);
    assert_eq!(code(&missing_target), 2);
    assert!(stderr(&missing_target).contains("SCOP-C004"));

    fs::write(
        &toml,
        original.replace("format_version = 1", "format_version = 99"),
    )
    .expect("write");
    assert_eq!(code(&scopic(dir.path(), &["check"])), 2);

    fs::write(
        &toml,
        original.replace("root = \"index\"", "root = \"gone\""),
    )
    .expect("write");
    assert_eq!(code(&scopic(dir.path(), &["check"])), 2);
}
