//! `scopic-bundle` — Static bundle emitter (directory & single-file HTML, §9.1–9.2, H-03).

use scopic_ir::{MapIR, PortIR, PortId};
use scopic_shell::{SHELL_CSS, SHELL_JS};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum BundleError {
    #[error("I/O error writing bundle at `{path}`: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EmitMode {
    Directory,
    SingleFile,
}

#[derive(Serialize)]
struct EmbeddedPayload<'a> {
    manifest: &'a MapIR,
    ports: &'a BTreeMap<PortId, PortIR>,
}

/// Emit compiled Map IR and Web Shell assets to `out_dir` (H-03).
///
/// # Errors
/// Returns [`BundleError`] if writing files or serializing JSON fails.
pub fn emit_bundle(
    out_dir: &Path,
    manifest: &MapIR,
    ports: &BTreeMap<PortId, PortIR>,
    mode: &EmitMode,
) -> Result<(), BundleError> {
    fs::create_dir_all(out_dir).map_err(|source| BundleError::Io {
        path: out_dir.to_path_buf(),
        source,
    })?;

    match mode {
        EmitMode::Directory => emit_directory(out_dir, manifest, ports),
        EmitMode::SingleFile => emit_single_file(out_dir, manifest, ports),
    }
}

fn emit_directory(
    out_dir: &Path,
    manifest: &MapIR,
    ports: &BTreeMap<PortId, PortIR>,
) -> Result<(), BundleError> {
    let title = escape_html(&manifest.map.title);
    let index_html = format!(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{title} — ScOpic</title>
  <link rel="stylesheet" href="./app.css">
</head>
<body>
  <div id="scopic-app"></div>
  <script src="./app.js" defer></script>
</body>
</html>
"#
    );

    write_bytes(&out_dir.join("index.html"), index_html.as_bytes())?;
    write_bytes(&out_dir.join("app.css"), SHELL_CSS.as_bytes())?;
    write_bytes(&out_dir.join("app.js"), SHELL_JS.as_bytes())?;

    let manifest_json = serde_json::to_vec_pretty(manifest)?;
    write_bytes(&out_dir.join("manifest.json"), &manifest_json)?;

    let ports_dir = out_dir.join("ports");
    fs::create_dir_all(&ports_dir).map_err(|source| BundleError::Io {
        path: ports_dir.clone(),
        source,
    })?;

    for (id, port) in ports {
        let shard_json = serde_json::to_vec_pretty(port)?;
        write_bytes(&ports_dir.join(format!("{id}.json")), &shard_json)?;
    }

    Ok(())
}

fn emit_single_file(
    out_dir: &Path,
    manifest: &MapIR,
    ports: &BTreeMap<PortId, PortIR>,
) -> Result<(), BundleError> {
    let title = escape_html(&manifest.map.title);
    let payload_json = serde_json::to_string(&EmbeddedPayload { manifest, ports })?;
    let safe_json = payload_json.replace("</", r"<\/");
    let safe_js = SHELL_JS.replace("</", r"<\/");

    let html = format!(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{title} — ScOpic</title>
  <style>{SHELL_CSS}</style>
</head>
<body>
  <div id="scopic-app"></div>
  <script>window.__SCOPIC_BUNDLE__ = {safe_json};</script>
  <script>{safe_js}</script>
</body>
</html>
"#
    );

    write_bytes(&out_dir.join("index.html"), html.as_bytes())
}

fn write_bytes(path: &Path, bytes: &[u8]) -> Result<(), BundleError> {
    fs::write(path, bytes).map_err(|source| BundleError::Io {
        path: path.to_path_buf(),
        source,
    })
}

fn escape_html(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
