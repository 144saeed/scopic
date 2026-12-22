//! `{embed}` — sandboxed, self-contained HTML (§6.5.4, §11.9, §14.4).
//!
//! The file is stored as an asset with line endings normalised the way an HTML parser
//! sees them, so the SHA-256 of each inline `<script>` here equals the hash a browser
//! computes. Bundles add those hashes to their CSP: an `srcdoc` iframe inherits the
//! page's policy, so without them the embed's own scripts could not run (v1.4, §11.9).

use crate::directives::compile_caption;
use scopic_ir::{
    BlockKindIR, DiagnosticIR, SandboxTokenIR, SeverityIR, SourceSpanIR, SpanOriginIR,
};
use scopic_myst::{DirectiveNode, Span};
use scopic_plugin_api::{RenderCtx, RenderError, Renderer};
use sha2::{Digest, Sha256};
use std::sync::Arc;

const DIRECTIVE: &str = "embed";

/// The CSP prepended to every embed document (§11.9): no network at all.
pub const EMBED_CSP: &str = "default-src 'none'; script-src 'unsafe-inline'; \
     style-src 'unsafe-inline'; img-src data: blob:; font-src data:; media-src data: blob:";

pub struct EmbedRenderer;

impl Renderer for EmbedRenderer {
    fn name(&self) -> &'static str {
        DIRECTIVE
    }

    fn known_options(&self) -> Option<&'static [&'static str]> {
        Some(&["height", "caption", "allow", "title"])
    }

    fn version(&self) -> u32 {
        1
    }

    fn compile(
        &self,
        ctx: &mut dyn RenderCtx,
        node: &DirectiveNode,
        span: Span,
    ) -> Result<BlockKindIR, RenderError> {
        let raw = node
            .argument
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or(RenderError::MissingArgument {
                directive: DIRECTIVE,
            })?;
        let mut height = "480px".to_owned();
        let mut caption_src = None;
        let mut sandbox = vec![SandboxTokenIR::AllowScripts];
        let invalid = |option: &str, reason: String| RenderError::InvalidOption {
            directive: DIRECTIVE,
            option: option.to_owned(),
            reason,
        };
        for (k, v, _) in &node.options {
            let v = v.trim();
            match k.as_str() {
                "height" if !v.is_empty() => {
                    if !crate::plot::is_css_length(v) {
                        return Err(invalid(
                            "height",
                            format!("`{v}` is not a CSS length such as 480px or 30em"),
                        ));
                    }
                    v.clone_into(&mut height);
                }
                "caption" | "title" if !v.is_empty() => caption_src = Some(v.to_owned()),
                "allow" => {
                    for token in v.split([',', ' ']).map(str::trim).filter(|t| !t.is_empty()) {
                        let t = match token.trim_start_matches("allow-") {
                            "popups" => SandboxTokenIR::AllowPopups,
                            "downloads" => SandboxTokenIR::AllowDownloads,
                            "scripts" => SandboxTokenIR::AllowScripts,
                            other => {
                                return Err(invalid(
                                    "allow",
                                    format!(
                                        "`{other}` cannot be granted: embeds may only add \
                                         `popups` and `downloads` (never same-origin, \
                                         top-navigation or forms, §14.4)"
                                    ),
                                ));
                            }
                        };
                        if !sandbox.contains(&t) {
                            sandbox.push(t);
                        }
                    }
                }
                _ => {}
            }
        }
        sandbox.sort_by_key(|t| *t as u8);

        let invalid_path = |reason| RenderError::InvalidPath {
            directive: DIRECTIVE,
            path: raw.to_owned(),
            reason,
        };
        let resolved = ctx.resolve_path(raw).map_err(invalid_path)?;
        let bytes = ctx.read_file(&resolved).map_err(invalid_path)?;
        let html = normalize_newlines(&String::from_utf8_lossy(&bytes));

        let external = external_resources(&html);
        if !external.is_empty() {
            let shown: Vec<&str> = external.iter().take(3).map(String::as_str).collect();
            warn(
                ctx,
                "SCOP-B608",
                span,
                format!(
                    "`{raw}` references {} external resource(s) ({}{}); embeds cannot load \
                     anything from the network",
                    external.len(),
                    shown.join(", "),
                    if external.len() > 3 { ", …" } else { "" }
                ),
                "inline the resource (data: URL or inline <script>/<style>)",
            );
        }
        if has_event_handler_attributes(&html) {
            warn(
                ctx,
                "SCOP-B610",
                span,
                format!(
                    "`{raw}` uses inline event-handler attributes (onclick=…); the Bundle's \
                     CSP blocks them"
                ),
                "attach handlers from a <script> with addEventListener",
            );
        }

        let asset = ctx.add_asset(Arc::from(html.into_bytes()), "text/html", "html");
        let caption = caption_src.map(|c| compile_caption(ctx, &c));
        Ok(BlockKindIR::Embed {
            asset,
            height,
            caption,
            sandbox,
        })
    }
}

fn warn(ctx: &mut dyn RenderCtx, code: &str, span: Span, message: String, help: &str) {
    ctx.diag(DiagnosticIR {
        code: code.to_owned(),
        severity: SeverityIR::Warning,
        message,
        port: Some(ctx.port_id().clone()),
        block: None,
        span: Some(SourceSpanIR {
            file: ctx.source_path().clone(),
            origin: SpanOriginIR::Map,
            line: span.line,
            col: span.col,
            end_line: span.end_line,
            end_col: span.end_col,
        }),
        help: Some(help.to_owned()),
        related: Vec::new(),
    });
}

/// The HTML parser's input normalisation: CRLF and lone CR become LF.
#[must_use]
pub fn normalize_newlines(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n")
}

/// The embed document as shown: [`EMBED_CSP`] first, then the file unchanged.
#[must_use]
pub fn embed_document(html: &str) -> String {
    format!("<meta http-equiv=\"Content-Security-Policy\" content=\"{EMBED_CSP}\">{html}")
}

/// `'sha256-…'` CSP sources for every inline `<script>` in `html` (sorted, unique).
#[must_use]
pub fn inline_script_hashes(html: &str) -> Vec<String> {
    let mut out: Vec<String> = inline_scripts(html)
        .into_iter()
        .map(|text| csp_hash(text.as_bytes()))
        .collect();
    out.sort();
    out.dedup();
    out
}

/// `'sha256-<base64>'` of `bytes`.
#[must_use]
pub fn csp_hash(bytes: &[u8]) -> String {
    use base64::Engine as _;
    let digest = Sha256::digest(bytes);
    format!(
        "'sha256-{}'",
        base64::engine::general_purpose::STANDARD.encode(digest)
    )
}

/// Text of each `<script>` element without a `src` (raw text, as the parser keeps it).
fn inline_scripts(html: &str) -> Vec<&str> {
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(pos) = lower[at..].find("<script") {
        let start = at + pos;
        let after = start + "<script".len();
        // `<scripts>` or `<script-x>` is another element.
        if !lower[after..].starts_with(|c: char| c == '>' || c.is_ascii_whitespace() || c == '/') {
            at = after;
            continue;
        }
        let Some(tag_end) = lower[after..].find('>') else {
            break;
        };
        let open = &lower[after..after + tag_end];
        let body_start = after + tag_end + 1;
        let Some(close) = lower[body_start..].find("</script") else {
            break;
        };
        if !has_attr(open, "src") {
            out.push(&html[body_start..body_start + close]);
        }
        at = body_start + close + "</script".len();
    }
    out
}

fn has_attr(tag: &str, name: &str) -> bool {
    tag.split(|c: char| c.is_ascii_whitespace() || c == '/')
        .any(|part| part == name || part.starts_with(&format!("{name}=")))
}

/// `http(s)://` and protocol-relative URLs in `src`/`href`/`url(…)`/`@import` (B608).
#[must_use]
pub fn external_resources(html: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    for prefix in [
        "src=", "href=", "url(", "@import", "srcset=", "action=", "poster=",
    ] {
        let mut at = 0;
        while let Some(pos) = lower[at..].find(prefix) {
            let start = at + pos + prefix.len();
            at = start;
            let rest = lower[start..].trim_start_matches([' ', '"', '\'', '(']);
            if rest.starts_with("http://") || rest.starts_with("https://") || rest.starts_with("//")
            {
                let offset = lower.len() - rest.len();
                let end = html[offset..]
                    .find(['"', '\'', ')', ' ', '>', '\n'])
                    .map_or(html.len(), |e| offset + e);
                // An `<a href>` is navigation, not a resource load.
                if prefix == "href="
                    && lower[..start].rfind('<').is_some_and(|t| {
                        lower[t..].starts_with("<a ") || lower[t..].starts_with("<a\n")
                    })
                {
                    continue;
                }
                out.push(html[offset..end].to_owned());
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// `on…=` attributes inside tags (outside scripts and comments, heuristically).
fn has_event_handler_attributes(html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    let mut in_tag = false;
    let bytes = lower.as_bytes();
    let mut i = 0;
    let scripts_removed = {
        // Blank out script bodies so `x.onclick = …` in code does not count.
        let mut s = lower.clone();
        for body in inline_scripts(&lower) {
            let start = body.as_ptr() as usize - lower.as_ptr() as usize;
            s.replace_range(start..start + body.len(), &" ".repeat(body.len()));
        }
        s
    };
    let b = scripts_removed.as_bytes();
    debug_assert_eq!(b.len(), bytes.len());
    while i < b.len() {
        match b[i] {
            b'<' => in_tag = true,
            b'>' => in_tag = false,
            b'o' if in_tag
                && i > 0
                && b[i - 1].is_ascii_whitespace()
                && b.get(i + 1) == Some(&b'n') =>
            {
                let name_end = b[i..]
                    .iter()
                    .position(|c| !c.is_ascii_alphabetic())
                    .map_or(b.len(), |p| i + p);
                if name_end > i + 2 && b.get(name_end) == Some(&b'=') {
                    return true;
                }
            }
            _ => {}
        }
        i += 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = "<!doctype html><html><head>\
        <script src=\"https://cdn.example/x.js\"></script>\
        <link rel=\"stylesheet\" href=\"//fonts.example/css\">\
        <style>body{background:url('https://img.example/b.png')}</style>\
        <SCRIPT type=\"module\">const a = 1;\nwindow.onload = () => a;</SCRIPT>\
        </head><body><a href=\"https://docs.example\">docs</a>\
        <button id=b>go</button><script>document.getElementById('b').onclick = f;</script>\
        </body></html>";

    #[test]
    fn inline_scripts_are_hashed_like_a_browser() {
        let scripts = inline_scripts(DOC);
        assert_eq!(
            scripts,
            [
                "const a = 1;\nwindow.onload = () => a;",
                "document.getElementById('b').onclick = f;"
            ]
        );
        // Known vector: sha256("alert(1)") in base64.
        assert_eq!(
            csp_hash(b"alert(1)"),
            "'sha256-bhHHL3z2vDgxUt0W3dWQOrprscmda2Y5pLsLg4GF+pI='"
        );
        assert_eq!(inline_script_hashes(DOC).len(), 2);
        assert_eq!(normalize_newlines("a\r\nb\rc"), "a\nb\nc");
    }

    /// The shell prepends the same policy (`web/src/render/embed.ts`).
    #[test]
    fn the_shell_uses_the_same_embed_csp() {
        let ts = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/src/render/embed.ts"),
        )
        .expect("shell source");
        assert!(
            ts.contains(&format!("\"{EMBED_CSP}\"")),
            "EMBED_CSP differs from the shell"
        );
    }

    #[test]
    fn external_resources_but_not_links_or_code() {
        assert_eq!(
            external_resources(DOC),
            [
                "//fonts.example/css",
                "https://cdn.example/x.js",
                "https://img.example/b.png"
            ]
        );
        assert!(
            !has_event_handler_attributes(DOC),
            "handlers set from scripts are fine"
        );
        assert!(has_event_handler_attributes(
            "<button onclick=\"go()\">x</button>"
        ));
        assert!(!has_event_handler_attributes("<p>once upon a time</p>"));
    }
}
