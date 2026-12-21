//! Project detection (§5.8.1): module roots from manifests, with a directory fallback.

use std::collections::{BTreeMap, BTreeSet};

/// Directories that are never module roots in the fallback (tests, examples, docs,
/// vendored code). Manifests may still name them explicitly.
pub(crate) const NOT_MODULES: &[&str] = &[
    "bench",
    "benches",
    "doc",
    "docs",
    "example",
    "examples",
    "external",
    "test",
    "tests",
    "third_party",
    "vendor",
];

/// Where a module root came from (reported by `init`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    Cargo,
    Npm,
    Python,
    Cmake,
    Directory,
}

impl Origin {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Cargo => "Cargo workspace member",
            Self::Npm => "npm workspace",
            Self::Python => "Python package",
            Self::Cmake => "CMake subdirectory",
            Self::Directory => "directory",
        }
    }
}

/// A module root: a target-relative directory (`""` = repository root).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleRoot {
    pub dir: String,
    pub origin: Origin,
    /// Only files directly in `dir` belong to it (the fallback's base: `src/` or the
    /// repository root, whose subdirectories are modules of their own or excluded).
    pub shallow: bool,
}

/// `read` returns the text of a target-relative file, if it exists.
pub fn module_roots(
    files: &[String],
    supported: &dyn Fn(&str) -> bool,
    read: &dyn Fn(&str) -> Option<String>,
) -> Vec<ModuleRoot> {
    let dirs = all_dirs(files);
    let mut found: BTreeMap<String, Origin> = BTreeMap::new();
    let mut add = |dir: String, origin: Origin| {
        found.entry(dir).or_insert(origin);
    };

    if let Some(text) = read("Cargo.toml") {
        for d in cargo_members(&text, &dirs) {
            add(d, Origin::Cargo);
        }
    }
    if let Some(text) = read("package.json") {
        for d in npm_workspaces(&text, &dirs) {
            add(d, Origin::Npm);
        }
    }
    if files
        .iter()
        .any(|f| f == "pyproject.toml" || f == "setup.cfg" || f == "setup.py")
    {
        for d in python_packages(files) {
            add(d, Origin::Python);
        }
    }
    if let Some(text) = read("CMakeLists.txt") {
        for d in cmake_subdirectories(&text, &dirs) {
            add(d, Origin::Cmake);
        }
    }

    let has_sources = |dir: &str| {
        files
            .iter()
            .any(|f| is_under(f, dir) && supported(f.as_str()))
    };
    let mut roots: Vec<ModuleRoot> = found
        .into_iter()
        .filter(|(d, _)| has_sources(d))
        .map(|(dir, origin)| ModuleRoot {
            dir,
            origin,
            shallow: false,
        })
        .collect();
    if roots.is_empty() {
        roots = fallback(files, supported);
    }
    roots
}

/// Top-level directories under `src/` (else the repository root) holding at least one
/// supported file; supported files directly in that base form one more module.
fn fallback(files: &[String], supported: &dyn Fn(&str) -> bool) -> Vec<ModuleRoot> {
    let base = if files
        .iter()
        .any(|f| f.starts_with("src/") && supported(f.as_str()))
    {
        "src"
    } else {
        ""
    };
    let mut dirs = BTreeSet::new();
    let mut direct = false;
    for f in files.iter().filter(|f| supported(f.as_str())) {
        let Some(rest) = strip_dir(f, base) else {
            continue;
        };
        match rest.split_once('/') {
            Some((top, _)) if !NOT_MODULES.contains(&top) => {
                dirs.insert(join(base, top));
            }
            Some(_) => {}
            None => direct = true,
        }
    }
    let mut roots: Vec<ModuleRoot> = dirs
        .into_iter()
        .map(|dir| ModuleRoot {
            dir,
            origin: Origin::Directory,
            shallow: false,
        })
        .collect();
    if direct {
        roots.insert(
            0,
            ModuleRoot {
                dir: base.to_owned(),
                origin: Origin::Directory,
                shallow: true,
            },
        );
    }
    roots
}

fn cargo_members(text: &str, dirs: &BTreeSet<String>) -> Vec<String> {
    let Ok(table) = text.parse::<toml::Table>() else {
        return Vec::new();
    };
    let Some(ws) = table.get("workspace").and_then(toml::Value::as_table) else {
        return Vec::new();
    };
    let strings = |key: &str| -> Vec<String> {
        let Some(list) = ws.get(key).and_then(toml::Value::as_array) else {
            return Vec::new();
        };
        list.iter()
            .filter_map(toml::Value::as_str)
            .map(str::to_owned)
            .collect()
    };
    let excluded: BTreeSet<String> = strings("exclude")
        .iter()
        .flat_map(|p| expand(p, dirs))
        .collect();
    strings("members")
        .iter()
        .flat_map(|p| expand(p, dirs))
        .filter(|d| !excluded.contains(d))
        .collect()
}

fn npm_workspaces(text: &str, dirs: &BTreeSet<String>) -> Vec<String> {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let list = match json.get("workspaces") {
        Some(serde_json::Value::Array(a)) => a.clone(),
        Some(serde_json::Value::Object(o)) => o
            .get("packages")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default(),
        _ => Vec::new(),
    };
    list.iter()
        .filter_map(serde_json::Value::as_str)
        .filter(|p| !p.starts_with('!'))
        .flat_map(|p| expand(p, dirs))
        .collect()
}

/// Top-level packages: directories at the root or directly under `src/` that hold an
/// `__init__.py`.
fn python_packages(files: &[String]) -> Vec<String> {
    let mut out = BTreeSet::new();
    for f in files {
        let Some(dir) = f.strip_suffix("/__init__.py") else {
            continue;
        };
        let top = match dir.strip_prefix("src/") {
            Some(rest) => rest.split('/').next().map(|t| join("src", t)),
            None => dir.split('/').next().map(str::to_owned),
        };
        if let Some(top) = top
            && files.iter().any(|g| g == &format!("{top}/__init__.py"))
            && !NOT_MODULES.contains(&top.rsplit('/').next().unwrap_or_default())
        {
            out.insert(top);
        }
    }
    out.into_iter().collect()
}

fn cmake_subdirectories(text: &str, dirs: &BTreeSet<String>) -> Vec<String> {
    let mut out = Vec::new();
    let lower = text.to_ascii_lowercase();
    let mut from = 0;
    while let Some(pos) = lower[from..].find("add_subdirectory") {
        let start = from + pos + "add_subdirectory".len();
        from = start;
        let rest = text[start..].trim_start();
        let Some(args) = rest.strip_prefix('(') else {
            continue;
        };
        let first = args
            .split(|c: char| c == ')' || c.is_whitespace())
            .find(|s| !s.is_empty())
            .unwrap_or_default()
            .trim_matches('"');
        let dir = first.trim_end_matches('/');
        if !dir.contains("${") && dirs.contains(dir) {
            out.push(dir.to_owned());
        }
    }
    out
}

/// Expand a workspace pattern (`crates/*`, `packages/**`, `tools/cli`) against the
/// known directories. `*` matches within one path segment; `**` matches one segment
/// too (workspace members are directories at a fixed depth in practice).
fn expand(pattern: &str, dirs: &BTreeSet<String>) -> Vec<String> {
    let pattern = pattern
        .trim()
        .trim_start_matches("./")
        .trim_end_matches('/');
    if pattern.is_empty() || pattern == "." {
        return Vec::new();
    }
    let parts: Vec<&str> = pattern.split('/').collect();
    dirs.iter()
        .filter(|d| {
            let segs: Vec<&str> = d.split('/').collect();
            segs.len() == parts.len() && segs.iter().zip(&parts).all(|(s, p)| wildcard(p, s))
        })
        .cloned()
        .collect()
}

fn wildcard(pattern: &str, text: &str) -> bool {
    if pattern == "*" || pattern == "**" {
        return !text.starts_with('.');
    }
    let Some((head, tail)) = pattern.split_once('*') else {
        return pattern == text;
    };
    text.len() >= head.len() + tail.len() && text.starts_with(head) && {
        let rest = &text[head.len()..];
        (0..=rest.len())
            .filter(|&i| rest.is_char_boundary(i))
            .any(|i| wildcard(tail, &rest[i..]) || (tail.is_empty() && i == rest.len()))
    }
}

/// Every ancestor directory of every file (`a/b/c.rs` → `a`, `a/b`).
fn all_dirs(files: &[String]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for f in files {
        let mut end = 0;
        while let Some(i) = f[end..].find('/') {
            end += i;
            out.insert(f[..end].to_owned());
            end += 1;
        }
    }
    out
}

/// Whether `file` lies inside `dir` (`""` = everywhere).
#[must_use]
pub fn is_under(file: &str, dir: &str) -> bool {
    strip_dir(file, dir).is_some()
}

pub(crate) fn strip_dir<'a>(file: &'a str, dir: &str) -> Option<&'a str> {
    if dir.is_empty() {
        Some(file)
    } else {
        file.strip_prefix(dir)?.strip_prefix('/')
    }
}

fn join(base: &str, name: &str) -> String {
    if base.is_empty() {
        name.to_owned()
    } else {
        format!("{base}/{name}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    fn src(f: &str) -> bool {
        let ext = f.rsplit_once('.').map_or("", |(_, e)| e);
        matches!(ext, "rs" | "py" | "ts" | "cpp")
    }

    fn dirs_of(roots: &[ModuleRoot]) -> Vec<&str> {
        roots.iter().map(|r| r.dir.as_str()).collect()
    }

    #[test]
    fn manifests_name_module_roots() {
        let fs = files(&[
            "Cargo.toml",
            "crates/core/src/lib.rs",
            "crates/cli/src/main.rs",
            "crates/old/src/lib.rs",
            "crates/docs-only/README.md",
            "tools/gen/src/main.rs",
        ]);
        let read = |p: &str| {
            (p == "Cargo.toml").then(|| {
                "[workspace]\nmembers = [\"crates/*\", \"tools/gen\"]\nexclude = [\"crates/old\"]\n"
                    .to_owned()
            })
        };
        let roots = module_roots(&fs, &src, &read);
        assert_eq!(dirs_of(&roots), ["crates/cli", "crates/core", "tools/gen"]);
        assert!(roots.iter().all(|r| r.origin == Origin::Cargo));

        let fs = files(&[
            "package.json",
            "packages/ui/index.ts",
            "CMakeLists.txt",
            "solver/a.cpp",
            "pyproject.toml",
            "src/pkg/__init__.py",
            "src/pkg/sub/__init__.py",
            "tests/__init__.py",
        ]);
        let read = |p: &str| match p {
            "package.json" => Some(r#"{"workspaces": {"packages": ["packages/*"]}}"#.to_owned()),
            "CMakeLists.txt" => Some("project(x)\nadd_subdirectory( solver )\n".to_owned()),
            _ => None,
        };
        let roots = module_roots(&fs, &src, &read);
        assert_eq!(dirs_of(&roots), ["packages/ui", "solver", "src/pkg"]);
    }

    #[test]
    fn fallback_uses_src_directories_and_skips_tests() {
        let fs = files(&[
            "src/main.rs",
            "src/solver/mod.rs",
            "src/io/read.rs",
            "src/tests/t.rs",
            "src/assets/logo.png",
        ]);
        let roots = module_roots(&fs, &src, &|_| None);
        assert_eq!(dirs_of(&roots), ["src", "src/io", "src/solver"]);

        let fs = files(&["heat.py", "plots/fig.py", "docs/conf.py"]);
        assert_eq!(dirs_of(&module_roots(&fs, &src, &|_| None)), ["", "plots"]);
    }

    #[test]
    fn wildcards_stay_within_a_segment() {
        assert!(wildcard("*", "core"));
        assert!(wildcard("scopic-*", "scopic-ir"));
        assert!(wildcard("*-cli", "scopic-cli"));
        assert!(!wildcard("scopic-*", "other"));
        assert!(!wildcard("*", ".hidden"));
    }
}
