//! `scopic-bundle` — Static bundle emitter (directory & single-file HTML, §9.1–9.2, H-03).

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use scopic_engine::AssetTable;
use scopic_ir::{BlockIR, BlockKindIR, Hash128, MapIR, PortIR, PortId, RuntimeKindIR};
use scopic_render::embed::{csp_hash, inline_script_hashes, normalize_newlines};
use scopic_shell::{
    JS_RUNTIMES, JsRuntime, KATEX_FONTS, KATEX_JS, KATEX_LICENSE, KATEX_VERSION, SHELL_CSS,
    SHELL_JS, katex_css_with_font_urls,
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt::Write as _;

use scopic_source::hash128;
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

    /// `SCOP-B602`: nothing is written (§11.7).
    #[error(
        "single file is {size} bytes, over the {max}-byte budget (`[build.budget].single_file_max`)"
    )]
    OverBudget { size: u64, max: u64 },
}

/// What a Bundle is made of (§11.7, NFR-4): printed by `scopic build`, and the data of
/// `--report json`. Items are sorted by size, largest first.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct SizeReport {
    /// `"single_file"` or `"directory"`.
    pub mode: &'static str,
    /// Bytes of the single file, or of every file in the folder.
    pub total: u64,
    pub shell: u64,
    pub manifest: u64,
    /// Port shards as serialised JSON (the unit of `SCOP-B603`).
    pub ports: Vec<SizeItem>,
    /// Content-addressed assets as shipped (base64 inside a single file).
    pub assets: Vec<SizeItem>,
    /// Runtimes as shipped (base64 inside a single file).
    pub runtimes: Vec<SizeItem>,
}

#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct SizeItem {
    pub name: String,
    pub bytes: u64,
}

const fn base64_len(n: usize) -> u64 {
    (n.div_ceil(3) * 4) as u64
}

fn sorted(mut items: Vec<SizeItem>) -> Vec<SizeItem> {
    items.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    items
}

impl SizeReport {
    fn new(
        single: bool,
        total: u64,
        manifest: &MapIR,
        ports: &BTreeMap<PortId, PortIR>,
        assets: &AssetTable,
    ) -> Result<Self, BundleError> {
        let shipped = |n: usize| if single { base64_len(n) } else { n as u64 };
        let port_items = ports
            .iter()
            .map(|(id, p)| {
                Ok(SizeItem {
                    name: id.clone(),
                    bytes: serde_json::to_vec(p)?.len() as u64,
                })
            })
            .collect::<Result<Vec<_>, serde_json::Error>>()?;
        let asset_items = assets
            .entries
            .iter()
            .map(|(h, e)| SizeItem {
                name: format!("{}.{}", &h[..h.len().min(12)], e.ext),
                bytes: shipped(e.bytes.len()),
            })
            .collect();
        let mut runtimes: Vec<SizeItem> = used_js_runtimes(manifest)
            .iter()
            .map(|rt| SizeItem {
                name: rt.name.to_owned(),
                bytes: shipped(rt.js().len()),
            })
            .collect();
        if uses_katex(manifest) {
            let fonts: usize = KATEX_FONTS.iter().map(|(_, b)| b.len()).sum();
            runtimes.push(SizeItem {
                name: "katex".to_owned(),
                bytes: shipped(KATEX_JS.len())
                    + shipped(fonts)
                    + katex_css_with_font_urls(|f| format!("./fonts/{f}")).len() as u64,
            });
        }
        Ok(Self {
            mode: if single { "single_file" } else { "directory" },
            total,
            shell: (SHELL_JS.len() + SHELL_CSS.len()) as u64,
            manifest: serde_json::to_vec(manifest)?.len() as u64,
            ports: sorted(port_items),
            assets: sorted(asset_items),
            runtimes: sorted(runtimes),
        })
    }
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
) -> Result<SizeReport, BundleError> {
    emit_bundle_with(out_dir, manifest, ports, assets, mode, 0)
}

/// [`emit_bundle`] with a single-file size limit (`0` = none): above it nothing is
/// written and [`BundleError::OverBudget`] is returned (`SCOP-B602`, §11.7).
///
/// # Errors
/// As [`emit_bundle`], plus [`BundleError::OverBudget`].
pub fn emit_bundle_with(
    out_dir: &Path,
    manifest: &MapIR,
    ports: &BTreeMap<PortId, PortIR>,
    assets: &AssetTable,
    mode: &EmitMode,
    single_file_max: u64,
) -> Result<SizeReport, BundleError> {
    fs::create_dir_all(out_dir).map_err(|source| BundleError::Io {
        path: out_dir.to_path_buf(),
        source,
    })?;

    match mode {
        EmitMode::Directory => {
            emit_directory(out_dir, manifest, ports, assets)?;
            SizeReport::new(false, dir_size(out_dir), manifest, ports, assets)
        }
        EmitMode::SingleFile => {
            let total = emit_single_file(out_dir, manifest, ports, assets, single_file_max)?;
            SizeReport::new(true, total, manifest, ports, assets)
        }
    }
}

/// Bytes of every file under `dir`.
fn dir_size(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => dir_size(&e.path()),
            Ok(_) => e.metadata().map_or(0, |m| m.len()),
            Err(_) => 0,
        })
        .sum()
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

/// The static folder (§11.2): content-addressed files under `scop/`, JSONP shards and
/// data assets, so it works from `file://` with `connect-src 'none'` (ADR-0005).
///
/// ```text
/// index.html                   bootstrap: CSP, shell, manifest name, runtime holders
/// scop/shell.<h>.js|css
/// scop/manifest.<h>.js         __scop.manifest({…})
/// scop/ports/<shard_hash>.js   __scop.port("<id>", {…})
/// scop/assets/<h>.<ext>        every asset by URL; JSON, HTML and SVG also as
/// scop/assets/<h>.js           __scop.asset("<h>", "<text>")
/// scop/rt/<h>.<ext>            only the runtimes in use (KaTeX fonts by hash too)
/// THIRD_PARTY_LICENSES.txt     always present
/// ```
fn emit_directory(
    out_dir: &Path,
    manifest: &MapIR,
    ports: &BTreeMap<PortId, PortIR>,
    assets: &AssetTable,
) -> Result<(), BundleError> {
    let title = escape_html(&manifest.map.title);
    let has_katex = uses_katex(manifest);
    let js_runtimes = used_js_runtimes(manifest);
    let scop = out_dir.join("scop");
    // `scop/` is ScOpic's own: clear it, or content-addressed files of earlier builds
    // would pile up (and count towards the size report).
    if scop.exists() {
        fs::remove_dir_all(&scop).map_err(|source| BundleError::Io {
            path: scop.clone(),
            source,
        })?;
    }
    create_dir(&scop.join("ports"))?;
    if !assets.entries.is_empty() {
        create_dir(&scop.join("assets"))?;
    }

    // Content-addressed: the name is the hash of the bytes (§11.3).
    let put = |dir: &str, bytes: &[u8], ext: &str| -> Result<String, BundleError> {
        let name = format!("{}.{ext}", hash128(bytes));
        create_dir(&scop.join(dir))?;
        write_bytes(&scop.join(dir).join(&name), bytes)?;
        Ok(if dir.is_empty() {
            format!("scop/{name}")
        } else {
            format!("scop/{dir}/{name}")
        })
    };
    let shell_js = put("", SHELL_JS.as_bytes(), "js")?;
    let shell_css = put("", SHELL_CSS.as_bytes(), "css")?;

    let mut runtime_head = String::new();
    if has_katex {
        let mut fonts = BTreeMap::new();
        for (file, bytes) in KATEX_FONTS {
            let url = put("rt", bytes, "woff2")?;
            fonts.insert(*file, url.trim_start_matches("scop/rt/").to_owned());
        }
        let css = katex_css_with_font_urls(|f| fonts.get(f).cloned().unwrap_or_default());
        let css_url = put("rt", css.as_bytes(), "css")?;
        let js_url = put("rt", KATEX_JS.as_bytes(), "js")?;
        let _ = write!(
            runtime_head,
            "  <link rel=\"stylesheet\" href=\"{css_url}\">\n  <script type=\"text/plain\" id=\"scopic-rt-katex\" data-src=\"{js_url}\"></script>\n"
        );
    }
    for rt in &js_runtimes {
        let url = put("rt", rt.js().as_bytes(), "js")?;
        let _ = writeln!(
            runtime_head,
            "  <script type=\"text/plain\" id=\"scopic-rt-{}\" data-src=\"{url}\"></script>",
            rt.name
        );
    }
    write_bytes(
        &out_dir.join("THIRD_PARTY_LICENSES.txt"),
        third_party_licenses(has_katex, &js_runtimes).as_bytes(),
    )?;

    write_shards(&scop, manifest, ports, assets)?;
    let manifest_js = format!("__scop.manifest({});\n", serde_json::to_string(manifest)?);
    let manifest_url = put("", manifest_js.as_bytes(), "js")?;

    let csp = escape_html(&content_security_policy(
        &Csp::Folder,
        &embed_script_hashes(ports, assets),
    ));
    let index_html = format!(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta http-equiv="Content-Security-Policy" content="{csp}">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <meta name="scopic-manifest" content="{manifest_url}">
  <link rel="icon" href="data:,">
  <title>{title} — ScOpic</title>
  <link rel="stylesheet" href="{shell_css}">
{runtime_head}</head>
<body>
  <div id="scopic-app"></div>
  <script src="{shell_js}" defer></script>
</body>
</html>
"#
    );
    write_bytes(&out_dir.join("index.html"), index_html.as_bytes())
}

/// `scop/ports/<shard_hash>.js` for every Port; every asset, plus a JSONP twin
/// `scop/assets/<h>.js` for the text ones.
fn write_shards(
    scop: &Path,
    manifest: &MapIR,
    ports: &BTreeMap<PortId, PortIR>,
    assets: &AssetTable,
) -> Result<(), BundleError> {
    for (id, port) in ports {
        let shard = serde_json::to_string(port)?;
        let hash = manifest
            .ports
            .iter()
            .find(|p| &p.id == id)
            .map_or_else(|| hash128(shard.as_bytes()), |p| p.shard_hash.clone());
        let js = format!("__scop.port({},{});\n", serde_json::to_string(id)?, shard);
        write_bytes(
            &scop.join("ports").join(format!("{hash}.js")),
            js.as_bytes(),
        )?;
    }
    for (hash, entry) in &assets.entries {
        write_bytes(
            &scop.join("assets").join(format!("{hash}.{}", entry.ext)),
            &entry.bytes,
        )?;
        if is_text_asset(&entry.mime) {
            let text = String::from_utf8_lossy(&entry.bytes);
            let js = format!(
                "__scop.asset({},{});\n",
                serde_json::to_string(hash)?,
                serde_json::to_string(&text)?
            );
            write_bytes(
                &scop.join("assets").join(format!("{hash}.js")),
                js.as_bytes(),
            )?;
        }
    }
    Ok(())
}

/// Assets the shell reads as text (plot JSON, embed HTML, SVG for diagram portals):
/// these also get a JSONP twin, since `fetch` does not work from `file://`.
fn is_text_asset(mime: &str) -> bool {
    matches!(mime, "application/json" | "text/html" | "image/svg+xml")
}

fn emit_single_file(
    out_dir: &Path,
    manifest: &MapIR,
    ports: &BTreeMap<PortId, PortIR>,
    assets: &AssetTable,
    max: u64,
) -> Result<u64, BundleError> {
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
    // Inert JSON (§11.5): `</` only occurs inside JSON strings, where `<\/` is the
    // same string, so the element cannot be closed early.
    let safe_json = payload_json.replace("</", r"<\/");
    let safe_js = inline_script_text(SHELL_JS);

    // Fonts are inlined as data URIs; the JS sits in an inert `text/plain` element and is
    // only executed by the shell when the first formula is rendered (§11.4, §11.5).
    let mut runtime_block = if has_katex {
        let css =
            katex_css_with_font_urls(|file| match KATEX_FONTS.iter().find(|(f, _)| *f == file) {
                Some((_, bytes)) => format!("data:font/woff2;base64,{}", BASE64.encode(bytes)),
                None => String::new(),
            });
        format!(
            r#"  <style>{css}</style>
  <script type="application/octet-stream" id="scopic-rt-katex" data-encoding="base64">{}</script>
"#,
            BASE64.encode(KATEX_JS.as_bytes())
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
            BASE64.encode(rt.js().as_bytes())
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

    let csp = escape_html(&content_security_policy(
        &Csp::SingleFile {
            shell: csp_hash(safe_js.as_bytes()),
        },
        &embed_script_hashes(ports, assets),
    ));
    let html = format!(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <meta http-equiv="Content-Security-Policy" content="{csp}">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <link rel="icon" href="data:,">
  <title>{title} — ScOpic</title>
  <style>{SHELL_CSS}</style>
{runtime_block}</head>
<body>
  <div id="scopic-app"></div>
  <script type="application/json" id="scopic-bundle">{safe_json}</script>
  <script>{safe_js}</script>
</body>
</html>
{license_comment}"#
    );

    let size = html.len() as u64;
    if max > 0 && size > max {
        return Err(BundleError::OverBudget { size, max });
    }
    write_bytes(&out_dir.join("index.html"), html.as_bytes())?;
    Ok(size)
}

/// Which Bundle a policy is for (§11.9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Csp {
    /// Static folder: the shell, JSONP shards and runtimes are files (`'self'`); no
    /// `fetch` at all (M7), so `connect-src 'none'`.
    Folder,
    /// Single file: only the inline shell (by hash) and `blob:` runtimes may run.
    SingleFile { shell: String },
}

/// The Bundle's Content-Security-Policy (§11.9, v1.4). `embeds` are the hashes of the
/// inline scripts of every `{embed}`: an `srcdoc` iframe inherits this policy, so its
/// scripts run only if listed here. No network access in either variant (NFR-9).
#[must_use]
pub fn content_security_policy(kind: &Csp, embeds: &[String]) -> String {
    let (script_self, style_self) = match kind {
        Csp::Folder => ("'self'".to_owned(), "'self' "),
        Csp::SingleFile { shell } => (shell.clone(), ""),
    };
    let mut script = format!("{script_self} blob:");
    for h in embeds {
        script.push(' ');
        script.push_str(h);
    }
    format!(
        "default-src 'none'; script-src {script}; style-src {style_self}'unsafe-inline' blob:; \
         img-src 'self' data: blob:; font-src 'self' data: blob:; media-src 'self' data: blob:; \
         frame-src blob: data: about:; connect-src 'none'; base-uri 'none'; \
         form-action 'none'; object-src 'none'"
    )
}

/// Hashes of the inline scripts of every embed in the map, sorted and unique.
fn embed_script_hashes(ports: &BTreeMap<PortId, PortIR>, assets: &AssetTable) -> Vec<String> {
    let mut hashes: Vec<String> = ports
        .values()
        .flat_map(|p| embed_assets(&p.blocks))
        .filter_map(|h| assets.entries.get(&h))
        .flat_map(|e| inline_script_hashes(&String::from_utf8_lossy(&e.bytes)))
        .collect();
    hashes.sort();
    hashes.dedup();
    hashes
}

fn embed_assets(blocks: &[BlockIR]) -> Vec<Hash128> {
    let mut out = Vec::new();
    for b in blocks {
        match &b.kind {
            BlockKindIR::Embed { asset, .. } => out.push(asset.hash.clone()),
            BlockKindIR::Admonition { children, .. } | BlockKindIR::BlockQuote { children } => {
                out.extend(embed_assets(children));
            }
            BlockKindIR::List { items, .. } => {
                for item in items {
                    out.extend(embed_assets(item));
                }
            }
            _ => {}
        }
    }
    out
}

/// Make code safe inside an executable `<script>`: only `</script` can end the element,
/// so only that is escaped (`<\/script` means the same in a JS string). Escaping every
/// `</` would break a regex literal such as `/</`.
/// The shell as an inline `<script>`: `</script` escaped, and newlines as the HTML
/// parser will see them, so the CSP hash matches what the browser hashes. A Windows
/// checkout without `.gitattributes` gives `dist/app.js` CRLF line endings, which the
/// parser turns into LF before hashing.
fn inline_script_text(js: &str) -> String {
    normalize_newlines(&escape_script_close(js))
}

fn escape_script_close(js: &str) -> String {
    let lower = js.to_ascii_lowercase();
    let mut out = String::with_capacity(js.len());
    let mut last = 0;
    let mut at = 0;
    while let Some(pos) = lower[at..].find("</script") {
        let i = at + pos;
        out.push_str(&js[last..i]);
        out.push_str("<\\/");
        last = i + 2;
        at = i + 2;
    }
    out.push_str(&js[last..]);
    out
}

/// Licences of the runtimes embedded in a Bundle (§11.2, §16.6), in a fixed order.
fn third_party_licenses(katex: bool, js: &[&JsRuntime]) -> String {
    let mut out = String::from("ScOpic Bundle - third-party runtimes\n");
    if !katex && js.is_empty() {
        out.push_str("\nThis Bundle embeds no third-party runtime.\n");
    }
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

fn create_dir(path: &Path) -> Result<(), BundleError> {
    fs::create_dir_all(path).map_err(|source| BundleError::Io {
        path: path.to_path_buf(),
        source,
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_shell_is_hashed_as_the_browser_parses_it() {
        let text = inline_script_text("a();\r\nb('</SCRIPT>');\rc();\n");
        assert_eq!(text, "a();\nb('<\\/SCRIPT>');\nc();\n");
        assert_eq!(
            csp_hash(text.as_bytes()),
            csp_hash(inline_script_text(&text).as_bytes()),
            "normalising twice must not change the hash"
        );
    }
}
