//! `scopic-source` — Read-only target and map filesystem abstraction (§9, AP-6).

use camino::{Utf8Path, Utf8PathBuf};
use scopic_ir::{Hash128, RelPath};
use std::collections::BTreeMap;
use std::fs;
use std::sync::Arc;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum SourceError {
    #[error("disallowed or escaping relative path `{path}`: {reason}")]
    InvalidPath { path: String, reason: &'static str },

    #[error("I/O error reading `{path}`: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

/// Compute 128-bit lowercase hex `blake3` digest (IR-8 / §4.2).
#[must_use]
pub fn hash128(bytes: &[u8]) -> Hash128 {
    let digest = blake3::hash(bytes);
    let hex = digest.to_hex();
    hex.as_str()[..32].to_owned()
}

/// Normalise and validate a relative path (`/`-separated, no `.` or `..` escape, §3.7).
///
/// # Errors
/// Returns [`SourceError::InvalidPath`] if the path is empty, absolute, Windows-drive-prefixed,
/// or escapes its root via `..`.
pub fn normalize_rel_path(raw: &str) -> Result<RelPath, SourceError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(SourceError::InvalidPath {
            path: raw.to_owned(),
            reason: "empty path",
        });
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') || trimmed.starts_with('~') {
        return Err(SourceError::InvalidPath {
            path: raw.to_owned(),
            reason: "absolute or home-relative paths are forbidden",
        });
    }
    if trimmed.len() >= 2 && trimmed.as_bytes()[1] == b':' {
        return Err(SourceError::InvalidPath {
            path: raw.to_owned(),
            reason: "drive-prefixed paths are forbidden",
        });
    }

    let mut stack: Vec<&str> = Vec::new();
    for seg in trimmed.split(['/', '\\']) {
        match seg {
            "" | "." => {}
            ".." => {
                if stack.pop().is_none() {
                    return Err(SourceError::InvalidPath {
                        path: raw.to_owned(),
                        reason: "path escapes root directory",
                    });
                }
            }
            other => stack.push(other),
        }
    }

    if stack.is_empty() {
        return Err(SourceError::InvalidPath {
            path: raw.to_owned(),
            reason: "path resolves to root directory itself",
        });
    }

    Ok(stack.join("/"))
}

/// Metadata describing the target repository.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TargetIdentity {
    pub remote: Option<String>,
    pub revision: Option<String>,
    pub dirty: bool,
    pub license: Option<String>,
}

/// Read-only view of the target codebase (§9.1, AP-6).
pub trait SourceProvider: Send + Sync {
    fn identity(&self) -> &TargetIdentity;
    /// Read a target-root-relative file as immutable shared bytes.
    ///
    /// # Errors
    /// Returns [`SourceError`] if the path is invalid or cannot be read.
    fn read(&self, path: &RelPath) -> Result<Arc<[u8]>, SourceError>;
    fn exists(&self, path: &RelPath) -> bool;
}

/// Read-only view of the map directory (`.scopic/` or external map dir).
pub trait MapFileSystem: Send + Sync {
    /// List all discovered `.md` files relative to the map directory, sorted deterministically.
    ///
    /// # Errors
    /// Returns [`SourceError`] if directory traversal fails.
    fn list_markdown_files(&self) -> Result<Vec<RelPath>, SourceError>;
    /// Read a map-relative file.
    ///
    /// # Errors
    /// Returns [`SourceError`] if the path is invalid or cannot be read.
    fn read(&self, path: &RelPath) -> Result<Arc<[u8]>, SourceError>;
}

/// Disk-backed read-only [`SourceProvider`] over a local working tree.
#[derive(Debug)]
pub struct WorktreeSource {
    root: Utf8PathBuf,
    identity: TargetIdentity,
}

impl WorktreeSource {
    #[must_use]
    pub fn new(root: Utf8PathBuf) -> Self {
        Self {
            root,
            identity: TargetIdentity::default(),
        }
    }

    #[must_use]
    pub fn root(&self) -> &Utf8Path {
        &self.root
    }
}

impl SourceProvider for WorktreeSource {
    fn identity(&self) -> &TargetIdentity {
        &self.identity
    }

    fn read(&self, path: &RelPath) -> Result<Arc<[u8]>, SourceError> {
        let norm = normalize_rel_path(path)?;
        let full = self.root.join(&norm);
        let bytes = fs::read(&full).map_err(|source| SourceError::Io { path: norm, source })?;
        Ok(Arc::from(bytes))
    }

    fn exists(&self, path: &RelPath) -> bool {
        normalize_rel_path(path).is_ok_and(|norm| self.root.join(norm).is_file())
    }
}

/// Disk-backed read-only [`MapFileSystem`] over a map directory.
#[derive(Debug)]
pub struct DiskMapFs {
    map_dir: Utf8PathBuf,
}

impl DiskMapFs {
    #[must_use]
    pub fn new(map_dir: Utf8PathBuf) -> Self {
        Self { map_dir }
    }

    fn walk_dir(
        base: &Utf8Path,
        rel_prefix: &str,
        out: &mut Vec<RelPath>,
    ) -> Result<(), SourceError> {
        let entries = fs::read_dir(base).map_err(|source| SourceError::Io {
            path: rel_prefix.to_owned(),
            source,
        })?;

        for entry in entries {
            let entry = entry.map_err(|source| SourceError::Io {
                path: rel_prefix.to_owned(),
                source,
            })?;
            let file_name_os = entry.file_name();
            let Some(name) = file_name_os.to_str() else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let rel = if rel_prefix.is_empty() {
                name.to_owned()
            } else {
                format!("{rel_prefix}/{name}")
            };

            let ft = entry.file_type().map_err(|source| SourceError::Io {
                path: rel.clone(),
                source,
            })?;

            if ft.is_dir() {
                if matches!(name, "trails" | "overlays" | "dist") {
                    continue;
                }
                let child_path = base.join(name);
                Self::walk_dir(&child_path, &rel, out)?;
            } else if ft.is_file()
                && std::path::Path::new(name)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
            {
                out.push(rel);
            }
        }
        Ok(())
    }
}

impl MapFileSystem for DiskMapFs {
    fn list_markdown_files(&self) -> Result<Vec<RelPath>, SourceError> {
        let mut files = Vec::new();
        Self::walk_dir(&self.map_dir, "", &mut files)?;
        files.sort();
        Ok(files)
    }

    fn read(&self, path: &RelPath) -> Result<Arc<[u8]>, SourceError> {
        let norm = normalize_rel_path(path)?;
        let full = self.map_dir.join(&norm);
        let bytes = fs::read(&full).map_err(|source| SourceError::Io { path: norm, source })?;
        Ok(Arc::from(bytes))
    }
}

/// In-memory [`SourceProvider`] and [`MapFileSystem`] useful for deterministic unit tests.
#[derive(Clone, Debug, Default)]
pub struct MemoryFiles {
    files: BTreeMap<RelPath, Arc<[u8]>>,
    identity: TargetIdentity,
}

impl MemoryFiles {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert an in-memory file.
    ///
    /// # Errors
    /// Returns [`SourceError::InvalidPath`] if `path` is invalid.
    pub fn insert(&mut self, path: &str, content: impl AsRef<[u8]>) -> Result<(), SourceError> {
        let norm = normalize_rel_path(path)?;
        self.files.insert(norm, Arc::from(content.as_ref()));
        Ok(())
    }
}

impl SourceProvider for MemoryFiles {
    fn identity(&self) -> &TargetIdentity {
        &self.identity
    }

    fn read(&self, path: &RelPath) -> Result<Arc<[u8]>, SourceError> {
        let norm = normalize_rel_path(path)?;
        self.files
            .get(&norm)
            .cloned()
            .ok_or_else(|| SourceError::Io {
                path: norm,
                source: std::io::Error::new(std::io::ErrorKind::NotFound, "not found in memory"),
            })
    }

    fn exists(&self, path: &RelPath) -> bool {
        normalize_rel_path(path).is_ok_and(|norm| self.files.contains_key(&norm))
    }
}

impl MapFileSystem for MemoryFiles {
    fn list_markdown_files(&self) -> Result<Vec<RelPath>, SourceError> {
        Ok(self
            .files
            .keys()
            .filter(|k| {
                std::path::Path::new(k)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
                    && !k.starts_with("trails/")
                    && !k.starts_with("overlays/")
                    && !k.starts_with("dist/")
                    && !k.split('/').any(|seg| seg.starts_with('.'))
            })
            .cloned()
            .collect())
    }

    fn read(&self, path: &RelPath) -> Result<Arc<[u8]>, SourceError> {
        SourceProvider::read(self, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_blocks_escaping_paths() {
        assert_eq!(
            normalize_rel_path("src/solver/../lib.rs").expect("valid rel path"),
            "src/lib.rs"
        );
        assert!(normalize_rel_path("../outside.rs").is_err());
        assert!(normalize_rel_path("/etc/passwd").is_err());
        assert!(normalize_rel_path(r"C:\windows\win.ini").is_err());
        assert!(normalize_rel_path("~/secret").is_err());
    }

    #[test]
    fn memory_map_fs_discovers_ports_in_sorted_order() {
        let mut mem = MemoryFiles::new();
        mem.insert("solver.md", b"# Solver").expect("insert");
        mem.insert("index.md", b"# Root").expect("insert");
        mem.insert("trails/demo.md", b"# Trail").expect("insert");
        mem.insert(".hidden.md", b"# Hidden").expect("insert");

        let files = mem.list_markdown_files().expect("list");
        assert_eq!(files, vec!["index.md", "solver.md"]);
    }
}
