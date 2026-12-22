//! `{diagram}` — diagram-as-code (§6.5.5).
//!
//! * `svg` (including `.excalidraw.svg`): sanitised, stored as a content-addressed asset.
//! * `mermaid`: kept as source; the shell renders it with the lazy Mermaid runtime
//!   (`securityLevel: "strict"`).
//! * `dot` / `d2`: rendered at compile time **only** when listed in
//!   `[build].diagram_tools` and found on `PATH` (DT-7: a non-hermetic, opt-in input).
//!   Otherwise `SCOP-B604` and the source is shown as a code block.

use crate::directives::compile_caption;
use crate::portal_card;
use crate::sanitize::sanitize_svg_bytes;
use scopic_ir::{
    AdmonitionKindIR, BlockIR, BlockKindIR, DiagnosticIR, DiagramPortalIR, DiagramSourceIR,
    InlineIR, RuntimeKindIR, SeverityIR, SourceSpanIR, SpanOriginIR,
};
use scopic_myst::{DirectiveBody, DirectiveNode, Span};
use scopic_plugin_api::make_block_id;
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
        Some(&["lang", "caption", "name", "label", "portals"])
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
        let mut portals_src = None;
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
                "portals" if !v.trim().is_empty() => portals_src = Some(v.clone()),
                "name" | "label" if !v.trim().is_empty() => label = Some(v.trim().to_owned()),
                _ => {}
            }
        }

        let (lang, bytes) = read_source(ctx, node, lang_opt)?;

        let caption = caption_src.map(|c| compile_caption(ctx, &c));
        let pairs = match portals_src.as_deref().map(parse_portals).transpose() {
            Ok(p) => p.unwrap_or_default(),
            Err(reason) => {
                return Err(RenderError::InvalidOption {
                    directive: DIRECTIVE,
                    option: "portals".to_owned(),
                    reason,
                });
            }
        };
        let raw_text = String::from_utf8_lossy(&bytes).into_owned();
        // What node keys are checked against: rendered SVG, or Mermaid source.
        let (source, rendered) = match lang {
            DiagramLang::Svg => svg_source(ctx, &bytes),
            DiagramLang::Mermaid => {
                ctx.require_runtime(RuntimeKindIR::Mermaid);
                let code = strip_mermaid_clicks(ctx, raw_text.trim_end(), span);
                if !pairs.is_empty() && !mermaid_kind_has_nodes(&code) {
                    diag(
                        ctx,
                        "SCOP-T311",
                        SeverityIR::Warning,
                        span,
                        "diagram portals need a Mermaid flowchart, class or state diagram; \
                         only the link list under the diagram will work"
                            .to_owned(),
                    );
                }
                (
                    DiagramSourceIR::Mermaid { code: code.clone() },
                    NodeText::Source(code),
                )
            }
            DiagramLang::Dot | DiagramLang::D2 => {
                let tool = lang.tool().unwrap_or_default();
                match external_svg(ctx, tool, &bytes) {
                    Ok(svg) => {
                        let (src, svg) = svg_source(ctx, svg.as_bytes());
                        // d2 keeps keys in encoded classes: check its source instead.
                        let text = if lang == DiagramLang::D2 {
                            NodeText::Source(raw_text.clone())
                        } else {
                            svg
                        };
                        (src, text)
                    }
                    Err(reason) => {
                        warn_b604(ctx, tool, &reason, span);
                        let code = raw_text.trim_end().to_owned();
                        let lines = ctx.highlight_code(Some(tool), &code);
                        let code_block = BlockKindIR::Code {
                            lang: Some(tool.to_owned()),
                            lines,
                            emphasize: Vec::new(),
                            caption,
                            outputs: Vec::new(),
                        };
                        let portals =
                            resolve_portals(ctx, &pairs, &NodeText::Source(raw_text.clone()), span);
                        if portals.is_empty() {
                            return Ok(code_block);
                        }
                        // The children stay reachable even without the picture.
                        return Ok(fallback_with_cards(code_block, portals));
                    }
                }
            }
        };
        let portals = resolve_portals(ctx, &pairs, &rendered, span);
        Ok(BlockKindIR::Diagram {
            source,
            caption,
            label,
            portals,
        })
    }
}

/// The diagram's language and bytes: a file argument, or the directive body with
/// `:lang:`.
fn read_source(
    ctx: &mut dyn RenderCtx,
    node: &DirectiveNode,
    lang_opt: Option<DiagramLang>,
) -> Result<(DiagramLang, Arc<[u8]>), RenderError> {
    let path = node
        .argument
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(raw) = path {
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
        Ok((lang, bytes))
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
        Ok((lang, Arc::from(body.into_bytes())))
    }
}

fn svg_source(ctx: &mut dyn RenderCtx, bytes: &[u8]) -> (DiagramSourceIR, NodeText) {
    let clean = sanitize_svg_bytes(bytes);
    let asset = ctx.add_asset(
        Arc::from(clean.clone().into_bytes()),
        "image/svg+xml",
        "svg",
    );
    (DiagramSourceIR::Svg { asset }, NodeText::Svg(clean))
}

/// Where a portal's node key is looked up (§6.5.5a "Compile-time checks").
enum NodeText {
    /// Rendered SVG: an element `id`, or a Graphviz `<title>`.
    Svg(String),
    /// Diagram source (Mermaid, d2): a lexical check of the key as a whole word.
    Source(String),
}

impl NodeText {
    fn has(&self, key: &str) -> bool {
        match self {
            Self::Svg(svg) => {
                let esc = escape_xml(key);
                svg.contains(&format!("id=\"{esc}\""))
                    || svg.contains(&format!("id='{esc}'"))
                    || svg.contains(&format!("<title>{esc}</title>"))
            }
            Self::Source(code) => has_word(code, key),
        }
    }
}

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// `key` occurs with no identifier character on either side.
fn has_word(text: &str, key: &str) -> bool {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(key).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + key.len()..].chars().next();
        !before.is_some_and(ident) && !after.is_some_and(ident)
    })
}

/// `:portals:` = `node -> port, node -> port` (§6.5.5a).
fn parse_portals(v: &str) -> Result<Vec<(String, String)>, String> {
    v.split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (node, port) = p
                .split_once("->")
                .ok_or_else(|| format!("`{p}` is not `node -> port`"))?;
            let (node, port) = (node.trim(), port.trim());
            if node.is_empty() || port.is_empty() || node.contains(char::is_whitespace) {
                return Err(format!("`{p}` is not `node -> port`"));
            }
            Ok((node.to_owned(), port.to_owned()))
        })
        .collect()
}

/// Check each pair and build its card: duplicates and missing nodes are `SCOP-T309`,
/// unknown Ports `SCOP-T310`; such pairs are dropped (the first of duplicates wins).
fn resolve_portals(
    ctx: &mut dyn RenderCtx,
    pairs: &[(String, String)],
    text: &NodeText,
    span: Span,
) -> Vec<DiagramPortalIR> {
    let mut out: Vec<DiagramPortalIR> = Vec::new();
    for (node, port) in pairs {
        if out.iter().any(|p| &p.node == node) {
            diag(
                ctx,
                "SCOP-T309",
                SeverityIR::Error,
                span,
                format!("diagram portal node `{node}` is listed twice; the first wins"),
            );
            continue;
        }
        let Some(target) = ctx.resolve_port(port) else {
            diag(
                ctx,
                "SCOP-T310",
                SeverityIR::Error,
                span,
                format!("diagram portal `{node} -> {port}`: no Port `{port}`"),
            );
            continue;
        };
        if !text.has(node) {
            diag(
                ctx,
                "SCOP-T309",
                SeverityIR::Error,
                span,
                format!("diagram portal node `{node}` does not occur in the diagram"),
            );
            continue;
        }
        out.push(DiagramPortalIR {
            node: node.clone(),
            card: portal_card(ctx, &target, None, None),
        });
    }
    out
}

/// `click …` lines would bind Mermaid callbacks or links; `securityLevel: "strict"`
/// ignores them anyway, and navigation belongs to `:portals:` (`SCOP-T312`, §14.4).
fn strip_mermaid_clicks(ctx: &mut dyn RenderCtx, code: &str, span: Span) -> String {
    let mut removed = 0;
    let kept: Vec<&str> = code
        .lines()
        .filter(|l| {
            let t = l.trim_start();
            let click = t.starts_with("click ") || t.starts_with("click\t");
            removed += usize::from(click);
            !click
        })
        .collect();
    if removed > 0 {
        diag(
            ctx,
            "SCOP-T312",
            SeverityIR::Hint,
            span,
            format!("{removed} Mermaid `click` line(s) removed; use `:portals:` for navigation"),
        );
    }
    kept.join("\n")
}

/// Flowcharts, class and state diagrams have nodes the shell can bind (`data-id`).
fn mermaid_kind_has_nodes(code: &str) -> bool {
    let mut in_front = false;
    for line in code.lines().map(str::trim) {
        if line == "---" {
            in_front = !in_front;
            continue;
        }
        if in_front || line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let kw = line.split_whitespace().next().unwrap_or_default();
        return matches!(
            kw,
            "flowchart" | "graph" | "classDiagram" | "stateDiagram" | "stateDiagram-v2"
        );
    }
    false
}

/// A `dot`/`d2` diagram that could not be rendered: its source, then its portal cards.
fn fallback_with_cards(code: BlockKindIR, portals: Vec<DiagramPortalIR>) -> BlockKindIR {
    let seed: String = portals.iter().map(|p| p.node.as_str()).collect();
    BlockKindIR::Admonition {
        kind: AdmonitionKindIR::Note,
        title: Some(vec![InlineIR::Text {
            text: "Diagram (not rendered)".to_owned(),
        }]),
        children: vec![
            BlockIR {
                id: make_block_id("diagram-src", &seed, 1),
                kind: code,
            },
            BlockIR {
                id: make_block_id("diagram-portals", &seed, 1),
                kind: BlockKindIR::PortalGrid {
                    cards: portals.into_iter().map(|p| p.card).collect(),
                },
            },
        ],
    }
}

fn diag(ctx: &mut dyn RenderCtx, code: &str, severity: SeverityIR, span: Span, message: String) {
    ctx.diag(DiagnosticIR {
        code: code.to_owned(),
        severity,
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
        help: None,
        related: Vec::new(),
    });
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
