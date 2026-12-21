//! `scopic-bundle` — Static bundle emitter (directory & single-file HTML, §9.1–9.2, H-03).

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use scopic_engine::AssetTable;
use scopic_ir::{Hash128, MapIR, PortIR, PortId, RuntimeKindIR};
use scopic_shell::{
    JS_RUNTIMES, JsRuntime, KATEX_FONTS, KATEX_JS, KATEX_LICENSE, KATEX_VERSION, SHELL_CSS,
    SHELL_JS, katex_css_with_font_urls,
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;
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

/// Script-only runtimes the map uses (§11.6), sorted by name: only these are shipped.
fn used_js_runtimes(manifest: &MapIR) -> Vec<&'static JsRuntime> {
    JS_RUNTIMES
        .iter()
        .filter(|rt| manifest.runtimes.iter().any(|r| r.kind.as_str() == rt.kind))
        .collect()
}

fn emit_directory(
    out_dir: &Path,
    manifest: &MapIR,
    ports: &BTreeMap<PortId, PortIR>,
    assets: &AssetTable,
) -> Result<(), BundleError> {
    let title = escape_html(&manifest.map.title);
    let has_katex = uses_katex(manifest);
    let js_runtimes = used_js_runtimes(manifest);

    // KaTeX JS is loaded lazily by the shell on first math render (§11.4); the inert
    // placeholder tells it where the runtime lives. Other runtimes work the same way.
    let mut runtime_head = if has_katex {
        r#"  <link rel="stylesheet" href="./rt/katex.min.css">
  <script type="text/plain" id="scopic-rt-katex" data-src="./rt/katex.min.js"></script>
"#
        .to_owned()
    } else {
        String::new()
    };
    for rt in &js_runtimes {
        let _ = writeln!(
            runtime_head,
            "  <script type=\"text/plain\" id=\"scopic-rt-{0}\" data-src=\"./rt/{0}.js\"></script>",
            rt.name
        );
    }

    let index_html = format!(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <link rel="icon" href="data:,">
  <title>{title} — ScOpic</title>
  <link rel="stylesheet" href="./app.css">
{runtime_head}</head>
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

    if !js_runtimes.is_empty() {
        let rt_dir = out_dir.join("rt");
        fs::create_dir_all(&rt_dir).map_err(|source| BundleError::Io {
            path: rt_dir.clone(),
            source,
        })?;
        for rt in &js_runtimes {
            write_bytes(&rt_dir.join(format!("{}.js", rt.name)), rt.js.as_bytes())?;
        }
    }
    if has_katex || !js_runtimes.is_empty() {
        write_bytes(
            &out_dir.join("THIRD_PARTY_LICENSES.txt"),
            third_party_licenses(has_katex, &js_runtimes).as_bytes(),
        )?;
    }
    if has_katex {
        let rt_dir = out_dir.join("rt");
        fs::create_dir_all(&rt_dir).map_err(|source| BundleError::Io {
            path: rt_dir.clone(),
            source,
        })?;
        let css = katex_css_with_font_urls(|f| format!("fonts/{f}"));
        write_bytes(&rt_dir.join("katex.min.css"), css.as_bytes())?;
        write_bytes(&rt_dir.join("katex.min.js"), KATEX_JS.as_bytes())?;
        let fonts_dir = rt_dir.join("fonts");
        fs::create_dir_all(&fonts_dir).map_err(|source| BundleError::Io {
            path: fonts_dir.clone(),
            source,
        })?;
        for (file, bytes) in KATEX_FONTS {
            write_bytes(&fonts_dir.join(file), bytes)?;
        }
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
    let js_runtimes = used_js_runtimes(manifest);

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

    // Fonts are inlined as data URIs; the JS sits in an inert `text/plain` element and is
    // only executed by the shell when the first formula is rendered (§11.4, §11.5).
    let mut runtime_block = if has_katex {
        let css =
            katex_css_with_font_urls(|file| match KATEX_FONTS.iter().find(|(f, _)| *f == file) {
                Some((_, bytes)) => format!("data:font/woff2;base64,{}", BASE64.encode(bytes)),
                None => String::new(),
            });
        let safe_katex_js = KATEX_JS.replace("</", r"<\/");
        format!(
            r#"  <style>{css}</style>
  <script type="text/plain" id="scopic-rt-katex">{safe_katex_js}</script>
"#
        )
    } else {
        String::new()
    };
    // Runtimes are inert base64 data (§11.5): minified code may contain `</` in a regex
    // literal, so escaping it in place would change the program. The shell decodes the
    // bytes into a `blob:` script when the first block needs the runtime.
    for rt in &js_runtimes {
        let _ = writeln!(
            runtime_block,
            "  <script type=\"application/octet-stream\" id=\"scopic-rt-{}\" data-encoding=\"base64\">{}</script>",
            rt.name,
            BASE64.encode(rt.js.as_bytes())
        );
    }

    let license_comment = if has_katex || !js_runtimes.is_empty() {
        format!(
            "<!--\n{}-->\n",
            third_party_licenses(has_katex, &js_runtimes).replace("--", "- -")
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
  <link rel="icon" href="data:,">
  <title>{title} — ScOpic</title>
  <style>{SHELL_CSS}</style>
{runtime_block}</head>
<body>
  <div id="scopic-app"></div>
  <script>window.__SCOPIC_BUNDLE__ = {safe_json};</script>
  <script>{safe_js}</script>
</body>
</html>
{license_comment}"#
    );

    write_bytes(&out_dir.join("index.html"), html.as_bytes())
}

/// Licences of the runtimes embedded in a Bundle (§11.2, §16.6), in a fixed order.
fn third_party_licenses(katex: bool, js: &[&JsRuntime]) -> String {
    let mut out = String::from("ScOpic Bundle - third-party runtimes\n");
    if katex {
        let _ = write!(out, "\n== KaTeX {KATEX_VERSION} (MIT) ==\n{KATEX_LICENSE}");
    }
    for rt in js {
        let _ = write!(
            out,
            "\n== {} {} ({}) ==\n{}",
            rt.title, rt.version, rt.spdx, rt.license
        );
    }
    out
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
