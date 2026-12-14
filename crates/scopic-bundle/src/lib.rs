//! `scopic-bundle` — Static bundle emitter (directory & single-file HTML, §9.1–9.2, H-03).

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use scopic_engine::AssetTable;
use scopic_ir::{Hash128, MapIR, PortIR, PortId, RuntimeKindIR};
use scopic_shell::{KATEX_CSS, KATEX_JS, SHELL_CSS, SHELL_JS};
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
struct EmbeddedAsset<'a> {
    mime: &'a str,
    ext: &'a str,
    base64: String,
}

#[derive(Serialize)]
struct EmbeddedPayload<'a> {
    manifest: &'a MapIR,
    ports: &'a BTreeMap<PortId, PortIR>,
    assets: BTreeMap<&'a Hash128, EmbeddedAsset<'a>>,
}

/// Emit compiled Map IR, content-addressed assets, and Web Shell assets to `out_dir` (§11).
///
/// # Errors
/// Returns [`BundleError`] if writing files or serializing JSON fails.
pub fn emit_bundle(
    out_dir: &Path,
    manifest: &MapIR,
    ports: &BTreeMap<PortId, PortIR>,
    assets: &AssetTable,
    mode: &EmitMode,
) -> Result<(), BundleError> {
    fs::create_dir_all(out_dir).map_err(|source| BundleError::Io {
        path: out_dir.to_path_buf(),
        source,
    })?;

    match mode {
        EmitMode::Directory => emit_directory(out_dir, manifest, ports, assets),
        EmitMode::SingleFile => emit_single_file(out_dir, manifest, ports, assets),
    }
}

fn uses_katex(manifest: &MapIR) -> bool {
    manifest
        .runtimes
        .iter()
        .any(|r| r.kind == RuntimeKindIR::Katex)
}

fn emit_directory(
    out_dir: &Path,
    manifest: &MapIR,
    ports: &BTreeMap<PortId, PortIR>,
    assets: &AssetTable,
) -> Result<(), BundleError> {
    let title = escape_html(&manifest.map.title);
    let has_katex = uses_katex(manifest);

    let katex_head = if has_katex {
        r#"  <link rel="stylesheet" href="./rt/katex.min.css">
  <script src="./rt/katex.min.js" defer></script>
"#
    } else {
        ""
    };

    let index_html = format!(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{title} — ScOpic</title>
  <link rel="stylesheet" href="./app.css">
{katex_head}</head>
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

    if has_katex {
        let rt_dir = out_dir.join("rt");
        fs::create_dir_all(&rt_dir).map_err(|source| BundleError::Io {
            path: rt_dir.clone(),
            source,
        })?;
        write_bytes(&rt_dir.join("katex.min.css"), KATEX_CSS.as_bytes())?;
        write_bytes(&rt_dir.join("katex.min.js"), KATEX_JS.as_bytes())?;
    }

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

    if !assets.entries.is_empty() {
        let assets_dir = out_dir.join("assets");
        fs::create_dir_all(&assets_dir).map_err(|source| BundleError::Io {
            path: assets_dir.clone(),
            source,
        })?;
        for (hash, entry) in &assets.entries {
            write_bytes(
                &assets_dir.join(format!("{hash}.{}", entry.ext)),
                &entry.bytes,
            )?;
        }
    }

    Ok(())
}

fn emit_single_file(
    out_dir: &Path,
    manifest: &MapIR,
    ports: &BTreeMap<PortId, PortIR>,
    assets: &AssetTable,
) -> Result<(), BundleError> {
    let title = escape_html(&manifest.map.title);
    let has_katex = uses_katex(manifest);

    let embedded_assets: BTreeMap<&Hash128, EmbeddedAsset<'_>> = assets
        .entries
        .iter()
        .map(|(h, entry)| {
            (
                h,
                EmbeddedAsset {
                    mime: &entry.mime,
                    ext: &entry.ext,
                    base64: BASE64.encode(&entry.bytes),
                },
            )
        })
        .collect();

    let payload_json = serde_json::to_string(&EmbeddedPayload {
        manifest,
        ports,
        assets: embedded_assets,
    })?;
    let safe_json = payload_json.replace("</", r"<\/");
    let safe_js = SHELL_JS.replace("</", r"<\/");

    let katex_block = if has_katex {
        let safe_katex_js = KATEX_JS.replace("</", r"<\/");
        format!(
            r#"  <style>{KATEX_CSS}</style>
  <script>{safe_katex_js}</script>
"#
        )
    } else {
        String::new()
    };

    let html = format!(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{title} — ScOpic</title>
  <style>{SHELL_CSS}</style>
{katex_block}</head>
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
