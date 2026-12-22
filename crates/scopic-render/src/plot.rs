//! `{plot}` — interactive plots (§6.5.3, §11.6).
//!
//! The figure file is stored unchanged as a JSON asset; the shell draws it with Plotly
//! or Vega(-Lite), loaded lazily. Plotly's runtime is the smallest partial bundle that
//! covers the figure's trace types (`[build].plotly_bundle = "auto"`); the engine then
//! ships one Plotly bundle per map, the largest any plot needs.

use crate::directives::compile_caption;
use scopic_ir::{
    BlockKindIR, DiagnosticIR, LinkTypeIR, PlotKindIR, RuntimeKindIR, SeverityIR, SourceSpanIR,
    SpanOriginIR,
};
use scopic_myst::{DirectiveNode, Span};
use scopic_plugin_api::{PendingEdge, RenderCtx, RenderError, Renderer};
use scopic_shell::{PLOTLY_BASIC_TRACES, PLOTLY_CARTESIAN_TRACES};

const DIRECTIVE: &str = "plot";

/// `SCOP-B607` limit (§6.5.3).
pub const MAX_PLOT_BYTES: usize = 5 << 20;

pub struct PlotRenderer;

impl Renderer for PlotRenderer {
    fn name(&self) -> &'static str {
        DIRECTIVE
    }

    fn known_options(&self) -> Option<&'static [&'static str]> {
        Some(&["kind", "height", "caption", "name", "label", "validates"])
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
        let PlotOpts {
            kind: kind_opt,
            height,
            caption: caption_src,
            label,
            validates,
        } = PlotOpts::parse(node)?;

        let invalid = |reason| RenderError::InvalidPath {
            directive: DIRECTIVE,
            path: raw.to_owned(),
            reason,
        };
        let resolved = ctx.resolve_path(raw).map_err(invalid)?;
        let bytes = ctx.read_file(&resolved).map_err(invalid)?;
        if bytes.len() > MAX_PLOT_BYTES {
            return Ok(b607(
                ctx,
                span,
                format!(
                    "`{raw}` is {} KiB; plots are limited to 5 MiB",
                    bytes.len() / 1024
                ),
            ));
        }
        let json: serde_json::Value = match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(e) => return Ok(b607(ctx, span, format!("`{raw}` is not valid JSON: {e}"))),
        };
        let Some(plot_kind) = kind_opt.or_else(|| detect_kind(&json)) else {
            return Ok(b607(
                ctx,
                span,
                format!(
                    "`{raw}` is neither a Plotly figure (an object with a `data` array) nor a \
                     Vega/Vega-Lite spec (`$schema`); set `:kind:`"
                ),
            ));
        };
        let runtime = match plot_kind {
            PlotKindIR::Plotly => plotly_runtime(&ctx.config().build.plotly_bundle, &json),
            PlotKindIR::VegaLite | PlotKindIR::Vega => RuntimeKindIR::Vega,
        };
        ctx.require_runtime(runtime);

        if let Some(target) = validates {
            match ctx.resolve_port(&target) {
                Some(to) => ctx.register_edge(PendingEdge::CrossLink {
                    to,
                    link_type: LinkTypeIR::Validates,
                    label: None,
                    is_inline_role: false,
                }),
                None => {
                    return Err(RenderError::UnknownPort {
                        directive: DIRECTIVE,
                        target,
                    });
                }
            }
        }

        let asset = ctx.add_asset(bytes, "application/json", "json");
        let caption = caption_src.map(|c| compile_caption(ctx, &c));
        Ok(BlockKindIR::Plot {
            asset,
            plot_kind,
            runtime,
            height,
            caption,
            label,
        })
    }
}

/// Parsed options; `kind: None` means `auto`.
struct PlotOpts {
    kind: Option<PlotKindIR>,
    height: String,
    caption: Option<String>,
    label: Option<String>,
    validates: Option<String>,
}

impl PlotOpts {
    fn parse(node: &DirectiveNode) -> Result<Self, RenderError> {
        let invalid = |option: &str, reason: String| RenderError::InvalidOption {
            directive: DIRECTIVE,
            option: option.to_owned(),
            reason,
        };
        let mut opts = Self {
            kind: None,
            height: "420px".to_owned(),
            caption: None,
            label: node.target.clone(),
            validates: None,
        };
        for (k, v, _) in &node.options {
            let v = v.trim();
            if v.is_empty() {
                continue;
            }
            match k.as_str() {
                "kind" => {
                    opts.kind = match v {
                        "auto" => None,
                        "plotly" => Some(PlotKindIR::Plotly),
                        "vega-lite" => Some(PlotKindIR::VegaLite),
                        "vega" => Some(PlotKindIR::Vega),
                        other => {
                            return Err(invalid(
                                "kind",
                                format!("`{other}` is not one of auto, plotly, vega-lite, vega"),
                            ));
                        }
                    };
                }
                "height" if is_css_length(v) => v.clone_into(&mut opts.height),
                "height" => {
                    return Err(invalid(
                        "height",
                        format!("`{v}` is not a CSS length such as 420px or 30em"),
                    ));
                }
                "caption" => opts.caption = Some(v.to_owned()),
                "name" | "label" => opts.label = Some(v.to_owned()),
                "validates" => opts.validates = Some(v.to_owned()),
                _ => {}
            }
        }
        Ok(opts)
    }
}

/// Plotly figure: an object with a `data` array. Vega: `$schema` naming vega(-lite).
#[must_use]
pub fn detect_kind(json: &serde_json::Value) -> Option<PlotKindIR> {
    if let Some(schema) = json.get("$schema").and_then(serde_json::Value::as_str) {
        if schema.contains("vega-lite") {
            return Some(PlotKindIR::VegaLite);
        }
        if schema.contains("vega") {
            return Some(PlotKindIR::Vega);
        }
    }
    json.get("data")
        .is_some_and(serde_json::Value::is_array)
        .then_some(PlotKindIR::Plotly)
}

/// The Plotly bundle for a figure (§11.6): `auto` picks the smallest bundle covering
/// every trace `type` (default `scatter`); an unknown type needs `full`.
#[must_use]
pub fn plotly_runtime(setting: &str, figure: &serde_json::Value) -> RuntimeKindIR {
    match setting {
        "basic" => return RuntimeKindIR::PlotlyBasic,
        "cartesian" => return RuntimeKindIR::PlotlyCartesian,
        "full" => return RuntimeKindIR::PlotlyFull,
        _ => {}
    }
    let traces = figure
        .get("data")
        .and_then(serde_json::Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let types = traces.iter().map(|t| {
        t.get("type")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("scatter")
    });
    let mut need = RuntimeKindIR::PlotlyBasic;
    for t in types {
        let this = if PLOTLY_BASIC_TRACES.contains(&t) {
            RuntimeKindIR::PlotlyBasic
        } else if PLOTLY_CARTESIAN_TRACES.contains(&t) {
            RuntimeKindIR::PlotlyCartesian
        } else {
            RuntimeKindIR::PlotlyFull
        };
        need = need.max(this);
    }
    need
}

pub(crate) fn is_css_length(v: &str) -> bool {
    let num_end = v
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(v.len());
    let (num, unit) = v.split_at(num_end);
    !num.is_empty()
        && num.parse::<f64>().is_ok_and(|n| n > 0.0)
        && matches!(unit, "px" | "em" | "rem" | "vh" | "%")
}

fn b607(ctx: &mut dyn RenderCtx, span: Span, message: String) -> BlockKindIR {
    let diagnostic = ctx.diag(DiagnosticIR {
        code: "SCOP-B607".to_owned(),
        severity: SeverityIR::Error,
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
    BlockKindIR::Error { diagnostic }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn plotly_bundle_is_the_smallest_that_covers_every_trace() {
        let fig = |types: &[Option<&str>]| {
            json!({ "data": types.iter().map(|t| match t {
                Some(t) => json!({ "type": t }),
                None => json!({ "x": [1] }),
            }).collect::<Vec<_>>() })
        };
        assert_eq!(
            plotly_runtime("auto", &fig(&[None, Some("bar")])),
            RuntimeKindIR::PlotlyBasic
        );
        assert_eq!(
            plotly_runtime("auto", &fig(&[Some("pie"), Some("heatmap")])),
            RuntimeKindIR::PlotlyCartesian
        );
        assert_eq!(
            plotly_runtime("auto", &fig(&[Some("scatter3d")])),
            RuntimeKindIR::PlotlyFull
        );
        assert_eq!(
            plotly_runtime("auto", &json!({"data": []})),
            RuntimeKindIR::PlotlyBasic
        );
        assert_eq!(
            plotly_runtime("full", &fig(&[None])),
            RuntimeKindIR::PlotlyFull
        );
    }

    #[test]
    fn kinds_and_lengths() {
        assert_eq!(detect_kind(&json!({"data": []})), Some(PlotKindIR::Plotly));
        assert_eq!(
            detect_kind(&json!({"$schema": "https://vega.github.io/schema/vega-lite/v6.json"})),
            Some(PlotKindIR::VegaLite)
        );
        assert_eq!(
            detect_kind(&json!({"$schema": "https://vega.github.io/schema/vega/v6.json"})),
            Some(PlotKindIR::Vega)
        );
        assert_eq!(detect_kind(&json!({"data": {"values": []}})), None);
        for ok in ["420px", "30em", "2.5rem", "50vh", "100%"] {
            assert!(is_css_length(ok), "{ok}");
        }
        for bad in ["", "px", "0px", "12", "1e3px", "10px;color:red"] {
            assert!(!is_css_length(bad), "{bad}");
        }
    }
}
