//! `{diagram}` — diagram-as-code (§6.5.5).
//!
//! * `svg` (including `.excalidraw.svg`): sanitised, stored as a content-addressed asset.
//! * `mermaid`: kept as source; the shell renders it with the lazy Mermaid runtime
//!   (`securityLevel: "strict"`).
//! * `dot` / `d2`: rendered at compile time **only** when listed in
//!   `[build].diagram_tools` and found on `PATH` (DT-7: a non-hermetic, opt-in input).
//!   Otherwise `SCOP-B604` and the source is shown as a code block.

use crate::directives::compile_caption;
use crate::sanitize::sanitize_svg_bytes;
use scopic_ir::{
    BlockKindIR, DiagnosticIR, DiagramSourceIR, RuntimeKindIR, SeverityIR, SourceSpanIR,
    SpanOriginIR,
};
use scopic_myst::{DirectiveBody, DirectiveNode, Span};
use scopic_plugin_api::{RenderCtx, RenderError, Renderer};
use std::collections::HashMap;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};

const DIRECTIVE: &str = "diagram";

/// Diagram languages (`:lang:` values).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagramLang {
    Svg,
    Mermaid,
    Dot,
    D2,
}

impl DiagramLang {
    fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "svg" => Some(Self::Svg),
            "mermaid" | "mmd" => Some(Self::Mermaid),
            "dot" | "gv" | "graphviz" => Some(Self::Dot),
            "d2" => Some(Self::D2),
            _ => None,
        }
    }

    fn from_path(path: &str) -> Option<Self> {
        Self::parse(Path::new(path).extension()?.to_str()?)
    }

    const fn tool(self) -> Option<&'static str> {
        match self {
            Self::Dot => Some("dot"),
            Self::D2 => Some("d2"),
            Self::Svg | Self::Mermaid => None,
        }
    }
}

pub struct DiagramRenderer;

impl Renderer for DiagramRenderer {
    fn name(&self) -> &'static str {
        DIRECTIVE
    }

    fn known_options(&self) -> Option<&'static [&'static str]> {
        Some(&["lang", "caption", "name", "label"])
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
        let mut lang_opt = None;
        let mut caption_src = None;
        let mut label = node.target.clone();
        for (k, v, _) in &node.options {
            match k.as_str() {
                "lang" => {
                    lang_opt =
                        Some(
                            DiagramLang::parse(v).ok_or_else(|| RenderError::InvalidOption {
                                directive: DIRECTIVE,
                                option: "lang".to_owned(),
                                reason: format!("`{v}` is not one of svg, mermaid, dot, d2"),
                            })?,
                        );
                }
                "caption" if !v.trim().is_empty() => caption_src = Some(v.clone()),
                "name" | "label" if !v.trim().is_empty() => label = Some(v.trim().to_owned()),
                _ => {}
            }
        }

        let path = node
            .argument
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let (lang, bytes): (DiagramLang, Arc<[u8]>) = if let Some(raw) = path {
            let lang = lang_opt
                .or_else(|| DiagramLang::from_path(raw))
                .ok_or_else(|| RenderError::InvalidArgument {
                    directive: DIRECTIVE,
                    arg: raw.to_owned(),
                    reason: "unknown diagram file type (use .svg, .mmd, .mermaid, .dot, .gv, \
                             .d2, or set :lang:)"
                        .to_owned(),
                })?;
            let invalid = |reason| RenderError::InvalidPath {
                directive: DIRECTIVE,
                path: raw.to_owned(),
                reason,
            };
            let resolved = ctx.resolve_path(raw).map_err(invalid)?;
            let bytes = ctx.read_file(&resolved).map_err(invalid)?;
            (lang, bytes)
        } else {
            let lang = lang_opt.ok_or(RenderError::MissingArgument {
                directive: DIRECTIVE,
            })?;
            let body = match &node.body {
                DirectiveBody::Raw(s) => s.clone(),
                _ => String::new(),
            };
            if body.trim().is_empty() {
                return Err(RenderError::MissingArgument {
                    directive: DIRECTIVE,
                });
            }
            (lang, Arc::from(body.into_bytes()))
        };

        let caption = caption_src.map(|c| compile_caption(ctx, &c));
        let source = match lang {
            DiagramLang::Svg => svg_source(ctx, &bytes),
            DiagramLang::Mermaid => {
                ctx.require_runtime(RuntimeKindIR::Mermaid);
                DiagramSourceIR::Mermaid {
                    code: String::from_utf8_lossy(&bytes).trim_end().to_owned(),
                }
            }
            DiagramLang::Dot | DiagramLang::D2 => {
                let tool = lang.tool().unwrap_or_default();
                match external_svg(ctx, tool, &bytes) {
                    Ok(svg) => svg_source(ctx, svg.as_bytes()),
                    Err(reason) => {
                        warn_b604(ctx, tool, &reason, span);
                        let code = String::from_utf8_lossy(&bytes).trim_end().to_owned();
                        let lines = ctx.highlight_code(Some(tool), &code);
                        return Ok(BlockKindIR::Code {
                            lang: Some(tool.to_owned()),
                            lines,
                            emphasize: Vec::new(),
                            caption,
                            outputs: Vec::new(),
                        });
                    }
                }
            }
        };
        Ok(BlockKindIR::Diagram {
            source,
            caption,
            label,
        })
    }
}

fn svg_source(ctx: &mut dyn RenderCtx, bytes: &[u8]) -> DiagramSourceIR {
    let clean = sanitize_svg_bytes(bytes);
    let asset = ctx.add_asset(Arc::from(clean.into_bytes()), "image/svg+xml", "svg");
    DiagramSourceIR::Svg { asset }
}

fn warn_b604(ctx: &mut dyn RenderCtx, tool: &str, reason: &str, span: Span) {
    ctx.diag(DiagnosticIR {
        code: "SCOP-B604".to_owned(),
        severity: SeverityIR::Warning,
        message: format!("`{tool}` diagram not rendered: {reason}; showing its source"),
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
        help: Some(format!(
            "add \"{tool}\" to `[build].diagram_tools` in scop.toml and install it on PATH, \
             or use a Mermaid or SVG diagram"
        )),
        related: Vec::new(),
    });
}

/// `(tool, tool version, source hash)` → SVG, for the life of the process.
type SvgMemo = Mutex<HashMap<(String, String, String), String>>;
static MEMO: OnceLock<SvgMemo> = OnceLock::new();

/// Run `dot`/`d2` when opted in, memoised per `(tool, tool version, source)` (§6.5.5).
fn external_svg(ctx: &dyn RenderCtx, tool: &str, source: &[u8]) -> Result<String, String> {
    if !ctx.config().build.diagram_tools.iter().any(|t| t == tool) {
        return Err(format!("`{tool}` is not listed in `[build].diagram_tools`"));
    }
    let version = tool_version(tool).ok_or_else(|| format!("`{tool}` was not found on PATH"))?;
    let key = (
        tool.to_owned(),
        version,
        blake3::hash(source).to_hex().to_string(),
    );
    let memo = MEMO.get_or_init(Mutex::default);
    if let Some(hit) = memo.lock().ok().and_then(|m| m.get(&key).cloned()) {
        return Ok(hit);
    }
    let args: &[&str] = if tool == "dot" {
        &["-Tsvg"]
    } else {
        &["-", "-"]
    };
    let svg = run(tool, args, source)?;
    if let Ok(mut m) = memo.lock() {
        m.insert(key, svg.clone());
    }
    Ok(svg)
}

static VERSIONS: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();

/// `tool --version` / `dot -V` output, cached per process.
fn tool_version(tool: &str) -> Option<String> {
    let versions = VERSIONS.get_or_init(Mutex::default);
    if let Some(v) = versions.lock().ok().and_then(|m| m.get(tool).cloned()) {
        return v;
    }
    let flag = if tool == "dot" { "-V" } else { "--version" };
    let v = Command::new(tool)
        .arg(flag)
        .stdin(Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            // `dot -V` prints to stderr.
            let mut text = String::from_utf8_lossy(&o.stdout).into_owned();
            text.push_str(&String::from_utf8_lossy(&o.stderr));
            text.trim().to_owned()
        });
    if let Ok(mut m) = versions.lock() {
        m.insert(tool.to_owned(), v.clone());
    }
    v
}

fn run(tool: &str, args: &[&str], input: &[u8]) -> Result<String, String> {
    let mut child = Command::new(tool)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run `{tool}`: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(input)
            .map_err(|e| format!("cannot write to `{tool}`: {e}"))?;
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("`{tool}` failed: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let first = err.lines().next().unwrap_or("no message").trim();
        return Err(format!("`{tool}` exited with {}: {first}", out.status));
    }
    String::from_utf8(out.stdout).map_err(|_| format!("`{tool}` produced non-UTF-8 output"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_from_options_and_extensions() {
        assert_eq!(DiagramLang::parse("Mermaid"), Some(DiagramLang::Mermaid));
        assert_eq!(DiagramLang::parse("graphviz"), Some(DiagramLang::Dot));
        assert_eq!(DiagramLang::parse("plantuml"), None);
        for (path, lang) in [
            ("a/flow.mmd", DiagramLang::Mermaid),
            ("flow.mermaid", DiagramLang::Mermaid),
            ("arch.excalidraw.svg", DiagramLang::Svg),
            ("g.GV", DiagramLang::Dot),
            ("x.d2", DiagramLang::D2),
        ] {
            assert_eq!(DiagramLang::from_path(path), Some(lang), "{path}");
        }
        assert_eq!(DiagramLang::from_path("notes.txt"), None);
    }
}
