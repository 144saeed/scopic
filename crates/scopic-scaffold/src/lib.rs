//! `scopic-scaffold` — Project map scaffolding for `scopic init` (§5.8, §11.2, §18.1).

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ScaffoldError {
    /// `init` never overwrites an existing map (G-6: authored content is never lost).
    #[error("a ScOpic map already exists at `{0}`")]
    AlreadyExists(PathBuf),

    #[error("I/O error at `{path}`: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// Content of the generated `.scopic/.gitignore` (§3.1 layout).
pub const MAP_GITIGNORE: &str = "dist/\n.cache/\n";

/// Initialize a `.scopic/` directory with `scop.toml`, `.gitignore` and the Root Port.
///
/// # Errors
/// Returns [`ScaffoldError::AlreadyExists`] if `.scopic/scop.toml` already exists, or
/// [`ScaffoldError::Io`] on an I/O error. Existing files are never overwritten.
pub fn init_map(project_root: &Path) -> Result<PathBuf, ScaffoldError> {
    let map_dir = project_root.join(".scopic");
    if map_dir.join("scop.toml").exists() {
        return Err(ScaffoldError::AlreadyExists(map_dir));
    }
    fs::create_dir_all(&map_dir).map_err(|source| ScaffoldError::Io {
        path: map_dir.clone(),
        source,
    })?;

    let title = detect_project_title(project_root);
    let toml_content = format!(
        "format_version = 1\n\n\
         [map]\n\
         title = {}\n\
         description = \"Codebase conceptual map\"\n\
         root = \"index\"\n\n\
         [target]\n\
         path = \"..\"\n",
        toml_string(&title)
    );
    let index_content = format!(
        "---\n\
         id: index\n\
         title: {}\n\
         summary: Top-level entry point for exploring this codebase.\n\
         ---\n\n\
         Welcome to this ScOpic map. Add `{{portal}}` directives to connect sub-ports and \
         `{{anchor}}` directives to ground explanations in live code.\n",
        yaml_string(&title)
    );

    write_new(&map_dir.join("scop.toml"), &toml_content)?;
    write_new(&map_dir.join(".gitignore"), MAP_GITIGNORE)?;
    write_new(&map_dir.join("index.md"), &index_content)?;
    Ok(map_dir)
}

/// Write `path` unless it already exists (a partially scaffolded map keeps its files).
fn write_new(path: &Path, content: &str) -> Result<(), ScaffoldError> {
    if path.exists() {
        return Ok(());
    }
    fs::write(path, content).map_err(|source| ScaffoldError::Io {
        path: path.to_owned(),
        source,
    })
}

fn detect_project_title(root: &Path) -> String {
    let named = |p: &Path| {
        p.file_name()
            .and_then(|s| s.to_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    named(root)
        .or_else(|| root.canonicalize().ok().as_deref().and_then(named))
        .unwrap_or_else(|| "Project Map".to_owned())
}

/// A TOML basic string literal (quotes included).
#[must_use]
pub fn toml_string(s: &str) -> String {
    quoted(s)
}

/// A YAML double-quoted scalar (quotes included); YAML shares JSON's escapes here.
#[must_use]
pub fn yaml_string(s: &str) -> String {
    quoted(s)
}

fn quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use scopic_config::{MapConfig, PortFrontmatter};

    #[test]
    fn awkward_project_names_round_trip_through_toml_and_yaml() {
        for name in [
            r#"my "quoted" \ proj"#,
            "solver: v2 # draft",
            "- dash",
            "tab\there",
        ] {
            let dir = tempfile::tempdir().expect("tempdir");
            let root = dir.path().join(name.replace(['\\', '\t'], "_"));
            fs::create_dir_all(&root).expect("mkdir");
            // Use the awkward name directly, independent of what the OS allows in paths.
            let toml = format!("format_version = 1\n[map]\ntitle = {}\n", toml_string(name));
            assert_eq!(
                MapConfig::from_toml_str(&toml).expect("toml").map.title,
                name
            );
            let fm = format!("title: {}\n", yaml_string(name));
            let parsed = PortFrontmatter::from_yaml_str(&fm).expect("yaml");
            assert_eq!(parsed.title.as_deref(), Some(name));
            init_map(&root).expect("init");
        }
    }

    #[test]
    fn init_writes_gitignore_and_never_overwrites() {
        let dir = tempfile::tempdir().expect("tempdir");
        let map = init_map(dir.path()).expect("first init");
        assert_eq!(
            fs::read_to_string(map.join(".gitignore")).expect("gitignore"),
            MAP_GITIGNORE
        );
        let cfg =
            MapConfig::from_toml_str(&fs::read_to_string(map.join("scop.toml")).expect("toml"))
                .expect("valid scop.toml");
        assert_eq!(cfg.target.path, "..");

        fs::write(map.join("index.md"), "edited").expect("edit");
        assert!(matches!(
            init_map(dir.path()),
            Err(ScaffoldError::AlreadyExists(_))
        ));
        assert_eq!(
            fs::read_to_string(map.join("index.md")).expect("index"),
            "edited"
        );
    }
}
