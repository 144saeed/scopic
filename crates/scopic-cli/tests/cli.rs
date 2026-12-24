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

/// §5.8: modules become Ports with anchors, the README seeds the root, `[[scaffold]]`
/// tracks every generated file, and the fresh map passes `check` with no warning.
#[test]
fn init_scaffolds_modules_and_the_fresh_map_checks_clean() {
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path();
    fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/*\"]\n",
    )
    .expect("cargo");
    for (krate, body) in [
        ("core", "pub struct Grid;\npub fn step(g: &Grid) {}\n"),
        ("cli", "fn main() {}\n"),
    ] {
        let src = root.join(format!("crates/{krate}/src"));
        fs::create_dir_all(&src).expect("mkdir");
        let file = if krate == "cli" { "main.rs" } else { "lib.rs" };
        fs::write(src.join(file), body).expect("write");
    }
    fs::write(
        root.join("README.md"),
        "# Grid Tools\n\n[![ci](https://x/b.svg)](https://x)\n\nSee [docs](docs/a.md).\n",
    )
    .expect("readme");

    let out = scopic(root, &["init"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("Your map skeleton — now make it yours."));
    assert!(stdout.contains("core/index.md"));
    assert!(stdout.contains("Next: scopic serve"));

    let core = fs::read_to_string(root.join(".scopic/core/index.md")).expect("core port");
    assert!(core.contains("```{anchor} crates/core/src/lib.rs#Grid\n```"));
    let index = fs::read_to_string(root.join(".scopic/index.md")).expect("root");
    assert!(index.contains("title: \"Grid Tools\""));
    assert!(index.contains("See docs."));
    assert!(!index.contains("b.svg"));
    let lock = fs::read_to_string(root.join(".scopic/scop.lock")).expect("lock");
    assert_eq!(lock.matches("[[scaffold]]").count(), 3);
    assert!(
        lock.contains("key = \"core/Grid\""),
        "init baselines anchors:\n{lock}"
    );

    let check = scopic(root, &["check", "--deny", "warnings"]);
    assert_eq!(code(&check), 0, "{}", stderr(&check));

    // A new crate: `--update` adds its Port (with baselines) and changes nothing else.
    let index_before = index.clone();
    fs::create_dir_all(root.join("crates/io/src")).expect("mkdir");
    fs::write(root.join("crates/io/src/lib.rs"), "pub fn read() {}\n").expect("write");
    let up = scopic(root, &["init", "--update"]);
    assert_eq!(code(&up), 0, "{}", stderr(&up));
    assert!(String::from_utf8_lossy(&up.stdout).contains("io/index.md"));
    assert_eq!(
        fs::read_to_string(root.join(".scopic/index.md")).expect("root"),
        index_before
    );
    let check = scopic(root, &["check", "--deny", "warnings"]);
    assert_eq!(code(&check), 0, "{}", stderr(&check));
    let again = scopic(root, &["init", "--update"]);
    assert!(String::from_utf8_lossy(&again.stdout).contains("nothing changed"));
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

/// §11.7: B602 writes nothing unless asked; B601/B603 warn; `--report json` is data.
#[test]
fn size_budgets_and_json_report() {
    let dir = repo_with_map("\nHello.\n");
    let toml = dir.path().join(".scopic/scop.toml");
    let base = fs::read_to_string(&toml).expect("toml");
    let out_dir = dir.path().join("single");
    let out = out_dir.to_str().expect("utf8");

    fs::write(
        &toml,
        format!("{base}\n[build.budget]\nsingle_file_max = \"10 KiB\"\n"),
    )
    .expect("w");
    let over = scopic(dir.path(), &["build", "--single-file", "-o", out]);
    assert_eq!(code(&over), 1);
    assert!(stderr(&over).contains("SCOP-B602"), "{}", stderr(&over));
    assert!(!out_dir.join("index.html").exists(), "B602 writes nothing");
    let forced = scopic(
        dir.path(),
        &["build", "--single-file", "--keep-going", "-o", out],
    );
    assert_eq!(code(&forced), 1);
    assert!(out_dir.join("index.html").exists());

    fs::write(
        &toml,
        format!(
            "{base}\n[build.budget]\nsingle_file_warn = \"10 KiB\"\nsingle_file_max = \"0\"\nshard_warn = \"1 B\"\n"
        ),
    )
    .expect("w");
    let warned = scopic(
        dir.path(),
        &["build", "--single-file", "--report", "json", "-o", out],
    );
    assert_eq!(code(&warned), 0, "{}", stderr(&warned));
    assert!(stderr(&warned).contains("SCOP-B601") && stderr(&warned).contains("SCOP-B603"));
    let json: serde_json::Value =
        serde_json::from_slice(&warned.stdout).expect("stdout is the JSON report");
    assert_eq!(json["size"]["mode"], "single_file");
    let total = json["size"]["total"].as_u64().expect("total");
    assert_eq!(
        total,
        fs::metadata(out_dir.join("index.html"))
            .expect("file")
            .len()
    );
    assert_eq!(
        json["diagnostics"],
        serde_json::json!(["SCOP-B601", "SCOP-B603"])
    );
    assert_eq!(json["size"]["ports"][0]["name"], "index");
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

/// §7.7: `--baseline` adds entries, `check` never writes, `--ack` / `--ack-all`
/// acknowledge changed code; the lock is sorted LF text.
#[test]
fn baseline_and_ack_update_scop_lock() {
    let dir =
        repo_with_map("\n```{anchor} src/lib.rs#step\n```\n\n```{anchor} src/lib.rs#scale\n```\n");
    let src = dir.path().join("src/lib.rs");
    fs::create_dir_all(src.parent().expect("parent")).expect("mkdir");
    fs::write(
        &src,
        "pub fn step(x: f64) -> f64 { x }\n\npub fn scale(x: f64) -> f64 { 2.0 * x }\n",
    )
    .expect("write src");
    let lock_path = dir.path().join(".scopic/scop.lock");
    let initial = fs::read_to_string(&lock_path).expect("init writes the lock");

    let unbaselined = scopic(dir.path(), &["check", "--deny", "warnings"]);
    assert_eq!(code(&unbaselined), 1);
    assert!(stderr(&unbaselined).contains("SCOP-A504"));
    assert_eq!(
        fs::read_to_string(&lock_path).expect("lock"),
        initial,
        "plain check never writes"
    );

    let base = scopic(dir.path(), &["check", "--baseline", "--deny", "warnings"]);
    assert_eq!(code(&base), 0, "{}", stderr(&base));
    assert!(String::from_utf8_lossy(&base.stdout).contains("2 baselined"));
    assert!(
        String::from_utf8_lossy(&base.stdout)
            .contains("Drift: 2 fresh, 0 moved, 0 changed, 0 broken")
    );
    let lock = fs::read_to_string(&lock_path).expect("lock written");
    assert!(lock.find("key = \"index/scale\"") < lock.find("key = \"index/step\""));
    assert!(!lock.contains('\r') && lock.ends_with('\n'));

    // Reformatting is invisible; a body edit is Changed (warning).
    fs::write(
        &src,
        "pub fn step(x: f64) -> f64 {\n    x + 1.0\n}\n\npub fn scale(x: f64) -> f64 { 3.0 * x }\n",
    )
    .expect("edit");
    let changed = scopic(dir.path(), &["check", "--deny", "warnings"]);
    assert_eq!(code(&changed), 1);
    assert_eq!(stderr(&changed).matches("SCOP-A502").count(), 2);
    assert_eq!(fs::read_to_string(&lock_path).expect("lock"), lock);

    let one = scopic(dir.path(), &["check", "--ack", "index/step"]);
    assert_eq!(code(&one), 0, "{}", stderr(&one));
    assert!(String::from_utf8_lossy(&one.stdout).contains("1 acknowledged"));
    assert_eq!(stderr(&one).matches("SCOP-A502").count(), 1);

    let all = scopic(dir.path(), &["check", "--ack-all", "--deny", "warnings"]);
    assert_eq!(code(&all), 0, "{}", stderr(&all));

    let unknown = scopic(dir.path(), &["check", "--ack", "nope"]);
    assert_eq!(code(&unknown), 2);

    // Rename: Moved (info, not a warning); acknowledging it makes it quiet.
    let code_now = fs::read_to_string(&src).expect("src");
    fs::write(&src, code_now.replace("pub fn step(", "pub fn advance(")).expect("rename");
    let moved = scopic(dir.path(), &["check", "--deny", "warnings"]);
    assert_eq!(code(&moved), 0, "{}", stderr(&moved));
    assert!(
        stderr(&moved).contains("info[SCOP-A503]"),
        "{}",
        stderr(&moved)
    );
    let acked = scopic(dir.path(), &["check", "--ack", "index/step"]);
    assert_eq!(code(&acked), 0, "{}", stderr(&acked));
    let quiet = scopic(dir.path(), &["check"]);
    assert!(!stderr(&quiet).contains("SCOP-A503"), "{}", stderr(&quiet));
    assert!(
        fs::read_to_string(&lock_path)
            .expect("lock")
            .contains("path = \"advance\"")
    );

    fs::write(&lock_path, "lock_version = 7\n").expect("corrupt");
    let bad = scopic(dir.path(), &["check"]);
    assert_eq!(code(&bad), 2);
    assert!(stderr(&bad).contains("SCOP-C001"));
}

/// §7.7 `--fix-moved`: the Port's `{anchor}` argument follows a rename and the lock
/// follows the new argument; `--fix-ids` pins implicit ids; JSON carries drift.
/// v1.21: `--baseline` drops lock entries of anchors no longer in the map, but only
/// when the map compiles without errors.
#[test]
fn baseline_drops_entries_of_removed_anchors() {
    let dir =
        repo_with_map("\n```{anchor} src/lib.rs#step\n```\n\n```{anchor} src/lib.rs#scale\n```\n");
    let src = dir.path().join("src/lib.rs");
    fs::create_dir_all(src.parent().expect("parent")).expect("mkdir");
    fs::write(
        &src,
        "pub fn step(x: f64) -> f64 { x }\n\npub fn scale(x: f64) -> f64 { 2.0 * x }\n",
    )
    .expect("write src");
    let index = dir.path().join(".scopic/index.md");
    let lock_path = dir.path().join(".scopic/scop.lock");
    assert_eq!(code(&scopic(dir.path(), &["check", "--baseline"])), 0);
    let without_scale = fs::read_to_string(&index)
        .expect("index")
        .replace("```{anchor} src/lib.rs#scale\n```\n", "");

    // An error elsewhere (a broken anchor): nothing is removed.
    fs::write(&index, &without_scale).expect("drop scale");
    fs::write(&src, "pub fn scale(x: f64) -> f64 { 2.0 * x }\n").expect("break step");
    let kept = scopic(dir.path(), &["check", "--baseline"]);
    assert_eq!(code(&kept), 1);
    let out = String::from_utf8_lossy(&kept.stdout);
    assert!(
        out.contains("0 removed") && out.contains("kept 1 entry of removed anchors"),
        "{out}"
    );
    assert!(
        fs::read_to_string(&lock_path)
            .expect("lock")
            .contains("key = \"index/scale\"")
    );

    // Without errors, the entry of the removed anchor goes; the others stay.
    fs::write(&src, "pub fn step(x: f64) -> f64 { x }\n").expect("restore step");
    let pruned = scopic(dir.path(), &["check", "--baseline", "--deny", "warnings"]);
    assert_eq!(code(&pruned), 0, "{}", stderr(&pruned));
    assert!(String::from_utf8_lossy(&pruned.stdout).contains("1 removed"));
    let lock = fs::read_to_string(&lock_path).expect("lock");
    assert!(!lock.contains("index/scale") && lock.contains("key = \"index/step\""));
}

#[test]
fn fix_moved_and_fix_ids_edit_port_files_only_on_request() {
    let dir = repo_with_map("\n```{anchor} src/lib.rs#step\n:name: step\n```\n");
    let src = dir.path().join("src/lib.rs");
    fs::create_dir_all(src.parent().expect("parent")).expect("mkdir");
    fs::write(&src, "pub fn step(x: f64) -> f64 { x }\n").expect("write src");
    let index = dir.path().join(".scopic/index.md");
    let lock_path = dir.path().join(".scopic/scop.lock");
    assert_eq!(code(&scopic(dir.path(), &["check", "--baseline"])), 0);

    fs::write(&src, "pub fn advance(x: f64) -> f64 { x }\n").expect("rename");
    let json = scopic(dir.path(), &["check", "--format", "json"]);
    let doc: serde_json::Value = serde_json::from_slice(&json.stdout).expect("json");
    assert_eq!(doc["drift"]["moved"], 1);
    let before = fs::read_to_string(&index).expect("index");
    assert!(
        before.contains("src/lib.rs#step"),
        "plain check never edits Ports"
    );

    let fix = scopic(dir.path(), &["check", "--fix-moved", "--deny", "warnings"]);
    assert_eq!(code(&fix), 0, "{}", stderr(&fix));
    assert!(String::from_utf8_lossy(&fix.stdout).contains("1 moved anchor(s) rewritten"));
    let after = fs::read_to_string(&index).expect("index");
    assert_eq!(
        after,
        before.replace("src/lib.rs#step", "src/lib.rs#advance")
    );
    assert!(!stderr(&fix).contains("SCOP-A50"), "{}", stderr(&fix));
    assert!(
        fs::read_to_string(&lock_path)
            .expect("lock")
            .contains("target = \"src/lib.rs#advance\"")
    );

    // A second Port without an id: --fix-ids pins both implicit ids.
    let notes = dir.path().join(".scopic/notes/intro.md");
    fs::create_dir_all(notes.parent().expect("parent")).expect("mkdir");
    fs::write(&notes, "---\nparent: index\n---\n\n# Intro\n").expect("notes");
    let ids = scopic(dir.path(), &["check", "--fix-ids"]);
    assert_eq!(code(&ids), 0, "{}", stderr(&ids));
    assert!(
        fs::read_to_string(&notes)
            .expect("notes")
            .starts_with("---\nid: notes-intro\nparent: index\n---\n")
    );
    let again = scopic(dir.path(), &["check", "--fix-ids"]);
    assert!(String::from_utf8_lossy(&again.stdout).contains("0 Port id(s) pinned"));
}

/// §3.5: a `scop.lock` with Git conflict markers is refused, then rebuilt with
/// `--baseline --resolve-lock-conflicts`.
#[test]
fn lock_merge_conflicts_are_resolved_from_sources() {
    let dir = repo_with_map("\n```{anchor} src/lib.rs#step\n```\n");
    let src = dir.path().join("src/lib.rs");
    fs::create_dir_all(src.parent().expect("parent")).expect("mkdir");
    fs::write(&src, "pub fn step(x: f64) -> f64 { x }\n").expect("write src");
    assert_eq!(code(&scopic(dir.path(), &["check", "--baseline"])), 0);
    let lock_path = dir.path().join(".scopic/scop.lock");
    let clean = fs::read_to_string(&lock_path).expect("lock");
    let line = clean
        .lines()
        .find(|l| l.starts_with("body_hash"))
        .expect("hash line");
    let conflicted = clean.replace(
        line,
        &format!("<<<<<<< HEAD\n{line}\n=======\nbody_hash = \"00000000000000000000000000000000\"\n>>>>>>> other"),
    );
    fs::write(&lock_path, &conflicted).expect("conflict");

    let refused = scopic(dir.path(), &["check"]);
    assert_eq!(code(&refused), 2);
    assert!(stderr(&refused).contains("--resolve-lock-conflicts"));
    assert_eq!(
        code(&scopic(dir.path(), &["check", "--resolve-lock-conflicts"])),
        2,
        "requires --baseline"
    );

    let fixed = scopic(
        dir.path(),
        &[
            "check",
            "--baseline",
            "--resolve-lock-conflicts",
            "--deny",
            "warnings",
        ],
    );
    assert_eq!(code(&fixed), 0, "{}", stderr(&fixed));
    assert!(String::from_utf8_lossy(&fixed.stdout).contains("index/step"));
    assert_eq!(fs::read_to_string(&lock_path).expect("lock"), clean);
}

/// §3.2 `[build]`: `output` is the default out dir, `single_file_name` names the single
/// file (`{map_slug}` from the map title), `strict` makes warnings fail the build.
#[test]
fn build_section_sets_output_name_and_strictness() {
    let dir = repo_with_map("");
    let toml = dir.path().join(".scopic/scop.toml");
    let base = fs::read_to_string(&toml).expect("toml");
    fs::write(
        &toml,
        format!(
            "{base}\n[build]\noutput = \"site\"\nsingle_file_name = \"{{map_slug}}.scopic.html\"\n"
        ),
    )
    .expect("w");
    let out = scopic(dir.path(), &["build", "--single-file"]);
    assert_eq!(code(&out), 0, "{}", stderr(&out));
    let site = dir.path().join(".scopic/site");
    let names: Vec<String> = fs::read_dir(&site)
        .expect("site")
        .map(|e| e.expect("entry").file_name().into_string().expect("utf8"))
        .collect();
    assert_eq!(names.len(), 1, "{names:?}");
    assert!(names[0].ends_with(".scopic.html"), "{names:?}");

    // An unknown frontmatter key is a warning (SCOP-P108): fatal only when strict.
    let index = dir.path().join(".scopic/index.md");
    let body = fs::read_to_string(&index).expect("index").replacen(
        "id: index",
        "id: index\ncolour: red",
        1,
    );
    fs::write(&index, body).expect("w");
    assert_eq!(code(&scopic(dir.path(), &["build"])), 0);
    fs::write(&toml, format!("{base}\n[build]\nstrict = true\n")).expect("w");
    assert_eq!(code(&scopic(dir.path(), &["build"])), 1);
}
