//! `scopic-scaffold` — Project map scaffolding for `scopic init` (§11.2, §18.1).

use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ScaffoldError {
    #[error("map directory `{0}` already exists (use --force to overwrite)")]
    AlreadyExists(PathBuf),

    #[error("I/O error at `{path}`: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// Initialize a `.scopic/` directory with a starter `scop.toml` and `index.md`.
///
/// # Errors
/// Returns [`ScaffoldError`] if `.scopic` already exists (unless `force` is true) or on I/O error.
pub fn init_map(project_root: &Path, force: bool) -> Result<PathBuf, ScaffoldError> {
    let map_dir = project_root.join(".scopic");
    if map_dir.exists() && !force {
        return Err(ScaffoldError::AlreadyExists(map_dir));
    }
    fs::create_dir_all(&map_dir).map_err(|source| ScaffoldError::Io {
        path: map_dir.clone(),
        source,
    })?;

    let title = detect_project_title(project_root);
    let toml_content = format!(
        r#"format_version = 1

[map]
title = "{title}"
description = "Codebase conceptual map"
root = "index"
"#
    );
    let index_content = format!(
        r"---
id: index
title: {title}
summary: Top-level entry point for exploring this codebase.
---

# {title}

Welcome to this ScOpic map. Add `{{portal}}` directives to connect sub-ports and `{{anchor}}` directives to ground explanations in live code.
"
    );

    let toml_path = map_dir.join("scop.toml");
    fs::write(&toml_path, toml_content).map_err(|source| ScaffoldError::Io {
        path: toml_path,
        source,
    })?;

    let index_path = map_dir.join("index.md");
    fs::write(&index_path, index_content).map_err(|source| ScaffoldError::Io {
        path: index_path,
        source,
    })?;

    Ok(map_dir)
}

fn detect_project_title(root: &Path) -> String {
    root.file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("Project Map")
        .replace('"', "")
}
