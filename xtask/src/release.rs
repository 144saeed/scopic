//! Release maintenance (§16.6): one version everywhere, and the third-party notices
//! every artefact ships.

use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Where the notices live (and are copied into every artefact).
pub const NOTICES: &str = "THIRD_PARTY_NOTICES.md";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives in the workspace")
        .to_path_buf()
}

fn is_semver(v: &str) -> bool {
    let (core, pre) = v.split_once('-').unwrap_or((v, ""));
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
        && pre
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

/// `package.json` files whose version follows the workspace: the web shell and every
/// npm package under `packaging/npm/` (M10b).
fn package_jsons() -> Result<Vec<PathBuf>> {
    let mut out = vec![root().join("web/package.json")];
    let npm = root().join("packaging/npm");
    if npm.is_dir() {
        let mut stack = vec![npm];
        while let Some(dir) = stack.pop() {
            for e in fs::read_dir(&dir)? {
                let p = e?.path();
                if p.is_dir() && p.file_name().is_some_and(|n| n != "node_modules") {
                    stack.push(p);
                } else if p.file_name().is_some_and(|n| n == "package.json") {
                    out.push(p);
                }
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Lines of the root `Cargo.toml` that carry the release version: the
/// `[workspace.package]` version and each internal `scopic-*` dependency.
fn cargo_version_lines(toml: &str) -> Vec<(usize, String)> {
    let mut section = "";
    let mut out = Vec::new();
    for (i, line) in toml.lines().enumerate() {
        let t = line.trim();
        if t.starts_with('[') {
            section = if t == "[workspace.package]" {
                "package"
            } else if t == "[workspace.dependencies]" {
                "deps"
            } else {
                ""
            };
            continue;
        }
        let version = match section {
            "package" if t.starts_with("version") => t.split('"').nth(1),
            "deps" if t.starts_with("scopic-") && t.contains("version") => {
                t.split("version").nth(1).and_then(|r| r.split('"').nth(1))
            }
            _ => None,
        };
        if let Some(v) = version {
            out.push((i, v.to_owned()));
        }
    }
    out
}

/// `cargo xtask release-prep <version>`: set the version everywhere (§16.6).
pub fn release_prep(version: &str) -> Result<()> {
    if !is_semver(version) {
        bail!("`{version}` is not a semver version (like 0.1.0 or 0.2.0-rc.1)");
    }
    let path = root().join("Cargo.toml");
    let toml = fs::read_to_string(&path)?;
    let lines = cargo_version_lines(&toml);
    let mut edited: Vec<String> = toml.lines().map(str::to_owned).collect();
    for (i, old) in &lines {
        edited[*i] = edited[*i].replacen(&format!("\"{old}\""), &format!("\"{version}\""), 1);
    }
    let mut text = edited.join("\n");
    text.push('\n');
    fs::write(&path, text)?;

    for pj in package_jsons()? {
        let text = fs::read_to_string(&pj)?;
        fs::write(&pj, set_json_versions(&text, version))?;
    }
    // Workspace members only; no registry access.
    let status = Command::new(env!("CARGO"))
        .args(["update", "--workspace", "--offline"])
        .current_dir(root())
        .status()?;
    if !status.success() {
        bail!("cargo update --workspace failed");
    }
    check_versions()?;
    println!("[OK] Version set to {version}. Next: update CHANGELOG.md, commit, tag v{version}.");
    Ok(())
}

/// Set `"version"` (the first, top-level one) and every `"scopic-cli-*"` dependency
/// version in a `package.json`, editing the text so formatting and key order stay.
fn set_json_versions(text: &str, version: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut top_done = false;
    for line in text.split_inclusive('\n') {
        let t = line.trim_start();
        let is_top = !top_done && t.starts_with("\"version\":");
        let is_dep = t.starts_with("\"scopic-cli-");
        if (is_top || is_dep)
            && let Some((key, _)) = line.split_once(':')
        {
            let comma = if line.trim_end().ends_with(',') {
                ","
            } else {
                ""
            };
            let eol = if line.ends_with('\n') { "\n" } else { "" };
            let _ = write!(out, "{key}: \"{version}\"{comma}{eol}");
            top_done |= is_top;
        } else {
            out.push_str(line);
        }
    }
    out
}

/// `cargo xtask check-versions`: every version equals `[workspace.package].version`.
pub fn check_versions() -> Result<()> {
    let toml = fs::read_to_string(root().join("Cargo.toml"))?;
    let lines = cargo_version_lines(&toml);
    let Some((_, want)) = lines.first() else {
        bail!("no [workspace.package] version in Cargo.toml");
    };
    let mut bad = Vec::new();
    for (i, v) in &lines {
        if v != want {
            bad.push(format!("Cargo.toml:{}: {v}", i + 1));
        }
    }
    for pj in package_jsons()? {
        let v: Value = serde_json::from_str(&fs::read_to_string(&pj)?)?;
        let rel = pj.strip_prefix(root()).unwrap_or(&pj).display().to_string();
        if v["version"].as_str() != Some(want.as_str()) {
            bad.push(format!("{rel}: version {}", v["version"]));
        }
        if let Some(deps) = v.get("optionalDependencies").and_then(Value::as_object) {
            for (name, dep) in deps {
                if name.starts_with("scopic-cli-") && dep.as_str() != Some(want.as_str()) {
                    bad.push(format!("{rel}: {name} {dep}"));
                }
            }
        }
    }
    let lock = fs::read_to_string(root().join("Cargo.lock"))?;
    for block in lock.split("[[package]]") {
        let name = block.lines().find_map(|l| l.strip_prefix("name = "));
        let version = block.lines().find_map(|l| l.strip_prefix("version = "));
        if let (Some(n), Some(v)) = (name, version)
            && n.trim_matches('"').starts_with("scopic-")
            && !block.contains("source = ")
            && v.trim_matches('"') != want
        {
            bad.push(format!("Cargo.lock: {n} {v}"));
        }
    }
    if !bad.is_empty() {
        bail!(
            "versions differ from {want} (run `cargo xtask release-prep {want}`):\n  {}",
            bad.join("\n  ")
        );
    }
    println!("[OK] All versions are {want}.");
    Ok(())
}

struct Crate {
    name: String,
    version: String,
    license: String,
    repository: String,
    texts: Vec<(String, String)>,
}

/// `(name, version)` of every crate the `scopic-cli` binary links. `cargo metadata`
/// unifies features across the workspace (xtask included); `cargo tree -p scopic-cli`
/// resolves them for the binary alone.
fn linked_crates() -> Result<BTreeSet<(String, String)>> {
    let tree = Command::new(env!("CARGO"))
        .args([
            "tree",
            "-p",
            "scopic-cli",
            "-e",
            "normal,build",
            "--target",
            "all",
            "--locked",
            "--prefix",
            "none",
            "--format",
            "{p}",
        ])
        .current_dir(root())
        .output()?;
    if !tree.status.success() {
        bail!("cargo tree: {}", String::from_utf8_lossy(&tree.stderr));
    }
    Ok(String::from_utf8(tree.stdout)?
        .lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let name = it.next()?.to_owned();
            let version = it.next()?.trim_start_matches('v').to_owned();
            Some((name, version))
        })
        .collect())
}

/// LF line ends, tabs as spaces, no trailing spaces (the file is committed and patched with
/// `--whitespace=error-all`), no leading or trailing blank lines.
fn clean_text(t: &str) -> String {
    t.replace("\r\n", "\n")
        .replace('\t', "    ")
        .lines()
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

/// Licence, copying and notice files a crate package ships, normalised to LF.
fn license_texts(dir: &Path) -> Result<Vec<(String, String)>> {
    let mut names: Vec<String> = fs::read_dir(dir)?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| {
            let u = n.to_ascii_uppercase();
            let html = Path::new(n)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("html"));
            (u.starts_with("LICENSE")
                || u.starts_with("LICENCE")
                || u.starts_with("COPYING")
                || u.starts_with("NOTICE"))
                && !html
        })
        .collect();
    names.sort();
    let mut texts = Vec::new();
    for n in names {
        if let Ok(t) = fs::read_to_string(dir.join(&n)) {
            texts.push((n, clean_text(&t)));
        }
    }
    Ok(texts)
}

/// Every crate `scopic-cli` links (normal and build edges, all targets), from
/// `cargo metadata`, with the licence files its package ships.
fn rust_crates() -> Result<Vec<Crate>> {
    let out = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--locked"])
        .current_dir(root())
        .output()?;
    if !out.status.success() {
        bail!("cargo metadata: {}", String::from_utf8_lossy(&out.stderr));
    }
    let meta: Value = serde_json::from_slice(&out.stdout)?;
    let packages: BTreeMap<&str, &Value> = meta["packages"]
        .as_array()
        .context("packages")?
        .iter()
        .filter_map(|p| Some((p["id"].as_str()?, p)))
        .collect();
    let nodes: BTreeMap<&str, &Value> = meta["resolve"]["nodes"]
        .as_array()
        .context("resolve")?
        .iter()
        .filter_map(|n| Some((n["id"].as_str()?, n)))
        .collect();
    let start = packages
        .iter()
        .find(|(_, p)| p["name"] == "scopic-cli" && p["source"].is_null())
        .map(|(id, _)| *id)
        .context("scopic-cli")?;
    let mut seen = BTreeSet::new();
    let mut stack = vec![start];
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        for dep in nodes[id]["deps"].as_array().into_iter().flatten() {
            let runtime = dep["dep_kinds"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|k| k["kind"].is_null() || k["kind"] == "build");
            if runtime && let Some(pkg) = dep["pkg"].as_str() {
                stack.push(pkg);
            }
        }
    }
    let linked = linked_crates()?;
    let mut crates = Vec::new();
    for id in seen {
        let p = packages[id];
        if p["source"].is_null() {
            continue; // our own workspace crates
        }
        let key = (
            p["name"].as_str().unwrap_or_default().to_owned(),
            p["version"].as_str().unwrap_or_default().to_owned(),
        );
        if !linked.contains(&key) {
            continue; // only a dev tool (xtask) enables it
        }
        let dir = Path::new(p["manifest_path"].as_str().context("manifest")?)
            .parent()
            .context("crate dir")?
            .to_path_buf();
        let texts = license_texts(&dir)?;
        crates.push(Crate {
            name: p["name"].as_str().unwrap_or_default().to_owned(),
            version: p["version"].as_str().unwrap_or_default().to_owned(),
            license: p["license"]
                .as_str()
                .unwrap_or("(see repository)")
                .to_owned(),
            repository: p["repository"].as_str().unwrap_or("").to_owned(),
            texts,
        });
    }
    crates.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    Ok(crates)
}

/// The vendored JavaScript runtimes (`crates/scopic-shell/runtimes`).
fn js_runtimes() -> Result<Vec<Crate>> {
    let dir = root().join("crates/scopic-shell/runtimes");
    let manifest: toml::Table = fs::read_to_string(dir.join("runtimes.toml"))?.parse()?;
    let mut out = Vec::new();
    for (name, entry) in &manifest {
        let version = entry
            .get("version")
            .and_then(toml::Value::as_str)
            .unwrap_or("");
        let spdx = entry
            .get("spdx")
            .and_then(toml::Value::as_str)
            .unwrap_or("");
        let source = entry
            .get("source")
            .and_then(toml::Value::as_str)
            .unwrap_or("");
        let mut texts = Vec::new();
        if let Some(files) = entry.get("files").and_then(toml::Value::as_table) {
            for f in files.keys() {
                let base = f.rsplit('/').next().unwrap_or(f);
                if base.to_ascii_uppercase().starts_with("LICENSE") {
                    let t = fs::read_to_string(dir.join(f))?;
                    texts.push((f.clone(), clean_text(&t)));
                }
            }
        }
        out.push(Crate {
            name: name.clone(),
            version: version.to_owned(),
            license: spdx.to_owned(),
            repository: source.to_owned(),
            texts,
        });
    }
    Ok(out)
}

fn render_notices() -> Result<String> {
    let rust = rust_crates()?;
    let js = js_runtimes()?;
    let mut s = String::from(
        "# Third-party notices\n\n\
         ScOpic is dual-licensed under MIT or Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`).\n\
         The `scopic` binary also contains the components below, under their own licences.\n\
         Generated by `cargo xtask notices`; do not edit by hand.\n\n\
         ## Embedded JavaScript runtimes\n\n\
         | Component | Version | Licence | Source |\n| --- | --- | --- | --- |\n",
    );
    for c in &js {
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} |",
            c.name, c.version, c.license, c.repository
        );
    }
    let _ = write!(
        s,
        "\n## Rust crates ({})\n\n| Crate | Version | Licence | Repository |\n| --- | --- | --- | --- |\n",
        rust.len()
    );
    for c in &rust {
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} |",
            c.name, c.version, c.license, c.repository
        );
    }
    // Licence texts, each distinct text once, with the components that ship it.
    let mut by_text: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut none = Vec::new();
    for c in js.iter().chain(&rust) {
        if c.texts.is_empty() {
            none.push(format!("{} {}", c.name, c.version));
        }
        for (file, text) in &c.texts {
            by_text
                .entry(text.as_str())
                .or_default()
                .push(format!("{} {} ({file})", c.name, c.version));
        }
    }
    s.push_str(
        "\n## Licence texts\n\nEach text appears once, after the components that ship it.\n",
    );
    let mut groups: Vec<(&str, Vec<String>)> = by_text.into_iter().collect();
    groups.sort_by(|a, b| a.1.cmp(&b.1));
    for (text, users) in groups {
        let _ = write!(s, "\n### {}\n\n```text\n{text}\n```\n", users.join(", "));
    }
    if !none.is_empty() {
        let _ = write!(
            s,
            "\n## Without a licence file in the package\n\nThese packages declare their licence in metadata only (see the table and repository): {}.\n",
            none.join(", ")
        );
    }
    Ok(s)
}

/// `cargo xtask notices [--check]`.
pub fn notices(check: bool) -> Result<()> {
    let text = render_notices()?;
    let path = root().join(NOTICES);
    if check {
        let current = fs::read_to_string(&path).unwrap_or_default();
        if current != text {
            bail!("{NOTICES} is out of date: run `cargo xtask notices`");
        }
        println!("[OK] {NOTICES} is up to date.");
    } else {
        fs::write(&path, text)?;
        println!("[OK] Wrote {NOTICES}.");
    }
    Ok(())
}

/// `[workspace.package].version` of the root `Cargo.toml`.
fn workspace_version() -> Result<String> {
    let toml = fs::read_to_string(root().join("Cargo.toml"))?;
    match cargo_version_lines(&toml).into_iter().next() {
        Some((_, v)) => Ok(v),
        None => bail!("no [workspace.package] version in Cargo.toml"),
    }
}
/// Workspace crates that may be published, dependencies first. Dev-dependencies do not
/// order anything: Cargo strips path-only ones when it packages a crate.
fn publish_order() -> Result<Vec<String>> {
    let out = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--no-deps", "--locked"])
        .current_dir(root())
        .output()
        .context("cargo metadata")?;
    if !out.status.success() {
        bail!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let meta: Value = serde_json::from_slice(&out.stdout)?;
    let mut deps: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for p in meta["packages"].as_array().into_iter().flatten() {
        let name = p["name"].as_str().unwrap_or_default().to_owned();
        // `publish = false` is an empty list; `null` means any registry.
        if p["publish"].as_array().is_some_and(Vec::is_empty) || name == "xtask" {
            continue;
        }
        let internal = p["dependencies"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|d| d["kind"].as_str() != Some("dev") && d["path"].is_string())
            .filter_map(|d| d["name"].as_str().map(str::to_owned))
            .collect();
        deps.insert(name, internal);
    }
    let mut order = Vec::new();
    let mut done = BTreeSet::new();
    while done.len() < deps.len() {
        let ready: Vec<String> = deps
            .iter()
            .filter(|(n, ds)| !done.contains(*n) && ds.iter().all(|d| done.contains(d)))
            .map(|(n, _)| n.clone())
            .collect();
        if ready.is_empty() {
            bail!("crate dependency cycle or unpublishable dependency among {deps:?}");
        }
        for n in ready {
            done.insert(n.clone());
            order.push(n);
        }
    }
    Ok(order)
}

/// Path of a crate in the crates.io sparse index.
fn index_path(name: &str) -> String {
    let n = name.to_ascii_lowercase();
    match n.len() {
        1 => format!("1/{n}"),
        2 => format!("2/{n}"),
        3 => format!("3/{}/{n}", &n[..1]),
        _ => format!("{}/{}/{n}", &n[..2], &n[2..4]),
    }
}

/// Whether crates.io already has `name` at `version` (read from the sparse index).
fn is_published(name: &str, version: &str) -> Result<bool> {
    let url = format!("https://index.crates.io/{}", index_path(name));
    let out = Command::new("curl")
        .args(["-sS", "-w", "\\n%{http_code}", &url])
        .output()
        .context("curl")?;
    let text = String::from_utf8_lossy(&out.stdout);
    let (body, code) = text.rsplit_once('\n').unwrap_or(("", text.as_ref()));
    match code.trim() {
        "404" => Ok(false),
        "200" => Ok(body.lines().any(|l| {
            serde_json::from_str::<Value>(l).is_ok_and(|v| v["vers"].as_str() == Some(version))
        })),
        other => bail!("crates.io index answered {other} for {url}"),
    }
}

/// `cargo xtask publish-crates`: upload each crate in dependency order. Re-running
/// after a partial failure skips what is already on crates.io.
pub fn publish_crates(dry_run: bool) -> Result<()> {
    let version = workspace_version()?;
    let order = publish_order()?;
    if dry_run {
        // Crates that depend on unpublished siblings only resolve in a workspace
        // publish, which overlays the local packages.
        println!("[dry-run] {} crates: {}", order.len(), order.join(", "));
        let status = Command::new(env!("CARGO"))
            .args(["publish", "--workspace", "--locked", "--dry-run"])
            .current_dir(root())
            .status()
            .context("cargo publish")?;
        if !status.success() {
            bail!("cargo publish --workspace --dry-run failed");
        }
        return Ok(());
    }
    for name in order {
        if is_published(&name, &version)? {
            println!("[skip] {name} {version} is already on crates.io");
            continue;
        }
        println!("[publish] {name} {version}");
        let status = Command::new(env!("CARGO"))
            .args(["publish", "--locked", "-p", &name])
            .current_dir(root())
            .status()
            .context("cargo publish")?;
        if !status.success() {
            bail!("cargo publish -p {name} failed");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_and_version_lines() {
        assert!(is_semver("0.1.0") && is_semver("1.2.3-rc.1"));
        assert!(!is_semver("0.1") && !is_semver("v0.1.0") && !is_semver("0.1.0-rc 1"));
        let toml = "[workspace.package]\nversion = \"0.1.0\"\n\n[workspace.dependencies]\n\
                    scopic-ir = { version = \"0.1.0\", path = \"x\" }\nscopic-testkit = { path = \"y\" }\n\
                    serde = \"1.0\"\n\n[profile.release]\nversion = \"9\"\n";
        assert_eq!(
            cargo_version_lines(toml),
            [(1, "0.1.0".to_owned()), (4, "0.1.0".to_owned())]
        );
    }

    #[test]
    fn package_json_versions_keep_formatting() {
        let before = "{\n      \"name\": \"scopic\",\n      \"version\": \"0.1.0\",\n      \
                      \"optionalDependencies\": {\n            \"scopic-cli-linux-x64-gnu\": \"0.1.0\",\n            \
                      \"other\": \"1.0.0\"\n      },\n      \"zeta\": { \"version\": \"9\" }\n}\n";
        let after = set_json_versions(before, "0.2.0");
        assert_eq!(after, before.replacen("\"0.1.0\"", "\"0.2.0\"", 2));
    }

    #[test]
    fn sparse_index_paths() {
        assert_eq!(index_path("a"), "1/a");
        assert_eq!(index_path("ab"), "2/ab");
        assert_eq!(index_path("abc"), "3/a/abc");
        assert_eq!(index_path("Scopic-CLI"), "sc/op/scopic-cli");
    }
}
