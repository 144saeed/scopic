//! `scopic-render` — Built-in directive and role renderers (§8.3).

use scopic_ir::{
    AnchorTargetIR, BlockKindIR, EmphasisIR, InlineIR, LinkTypeIR, PortalIR, PortalKindIR,
};
use scopic_myst::{DirectiveBody, DirectiveNode, Span};
use scopic_plugin_api::{RegistryBuilder, RenderCtx, RenderError, Renderer};
use scopic_source::normalize_rel_path;

pub struct PortalRenderer;

impl Renderer for PortalRenderer {
    fn name(&self) -> &'static str {
        "portal"
    }

    fn version(&self) -> u32 {
        1
    }

    fn compile(
        &self,
        ctx: &mut dyn RenderCtx,
        node: &DirectiveNode,
        _span: Span,
    ) -> Result<BlockKindIR, RenderError> {
        let raw_target = node
            .argument
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or(RenderError::MissingArgument {
                directive: "portal",
            })?;

        let target_id =
            ctx.resolve_port(raw_target)
                .ok_or_else(|| RenderError::InvalidArgument {
                    directive: "portal",
                    arg: raw_target.to_owned(),
                    reason: format!("unknown target Port `{raw_target}`"),
                })?;

        let mut title_override: Option<String> = None;
        let mut summary_override: Option<String> = None;
        let mut emphasis = EmphasisIR::Normal;
        let mut group: Option<String> = None;

        for (k, v, _) in &node.options {
            match k.as_str() {
                "title" if !v.is_empty() => title_override = Some(v.clone()),
                "summary" if !v.is_empty() => summary_override = Some(v.clone()),
                "emphasis" => {
                    emphasis = match v.as_str() {
                        "primary" => EmphasisIR::Primary,
                        "minor" => EmphasisIR::Minor,
                        _ => EmphasisIR::Normal,
                    };
                }
                "group" if !v.is_empty() => group = Some(v.clone()),
                _ => {}
            }
        }

        let resolved_title = title_override
            .or_else(|| ctx.port_title(&target_id))
            .unwrap_or_else(|| target_id.clone());

        let resolved_summary = summary_override
            .map(|s| vec![InlineIR::Text { text: s }])
            .or_else(|| ctx.port_summary(&target_id));

        let kind = if ctx.is_canonical_child(&target_id) {
            PortalKindIR::Child
        } else {
            PortalKindIR::Teleport {
                link_type: LinkTypeIR::SeeAlso,
            }
        };

        let teaser = match &node.body {
            DirectiveBody::Empty => None,
            DirectiveBody::Raw(txt) => Some(vec![scopic_ir::BlockIR {
                id: "b-teaser".to_owned(),
                kind: BlockKindIR::Paragraph {
                    inlines: vec![InlineIR::Text { text: txt.clone() }],
                },
            }]),
            DirectiveBody::Parsed(blocks) => Some(ctx.compile_blocks(blocks)),
        };

        Ok(BlockKindIR::PortalGrid {
            cards: vec![PortalIR {
                target: target_id,
                kind,
                title: vec![InlineIR::Text {
                    text: resolved_title,
                }],
                summary: resolved_summary,
                teaser,
                emphasis,
                group,
                auto: false,
            }],
        })
    }
}

pub struct AnchorRenderer;

impl Renderer for AnchorRenderer {
    fn name(&self) -> &'static str {
        "anchor"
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
        let raw_arg = node
            .argument
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or(RenderError::MissingArgument {
                directive: "anchor",
            })?;

        let (target, default_name) = parse_anchor_target(raw_arg)?;

        let mut explicit_name: Option<String> = None;
        for (k, v, _) in &node.options {
            if k == "name" && !v.is_empty() {
                explicit_name = Some(v.clone());
            }
        }

        let name = explicit_name.unwrap_or(default_name);
        let mut anchor_ir = ctx.resolve_anchor(&target, &name, span);

        for (k, v, _) in &node.options {
            if k == "caption" && !v.is_empty() {
                anchor_ir.caption = Some(vec![InlineIR::Text { text: v.clone() }]);
            }
        }

        Ok(BlockKindIR::Anchor(Box::new(anchor_ir)))
    }
}

fn parse_anchor_target(raw: &str) -> Result<(AnchorTargetIR, String), RenderError> {
    if let Some((file_part, sym_part)) = raw.split_once('#') {
        let norm_file =
            normalize_rel_path(file_part).map_err(|e| RenderError::InvalidArgument {
                directive: "anchor",
                arg: raw.to_owned(),
                reason: e.to_string(),
            })?;
        let sym = sym_part.trim();
        if sym.is_empty() {
            return Err(RenderError::InvalidArgument {
                directive: "anchor",
                arg: raw.to_owned(),
                reason: "empty symbol path after `#`".to_owned(),
            });
        }
        let default_name = sym
            .rsplit(['.', ':'])
            .find(|s| !s.is_empty())
            .unwrap_or(sym)
            .to_owned();
        Ok((
            AnchorTargetIR::Symbol {
                file: norm_file,
                path: sym.to_owned(),
            },
            default_name,
        ))
    } else {
        let norm_file = normalize_rel_path(raw).map_err(|e| RenderError::InvalidArgument {
            directive: "anchor",
            arg: raw.to_owned(),
            reason: e.to_string(),
        })?;
        let default_name = std::path::Path::new(&norm_file)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_owned();
        Ok((AnchorTargetIR::File { file: norm_file }, default_name))
    }
}

/// Register all built-in directive renderers into a [`RegistryBuilder`].
pub fn register_builtins(builder: &mut RegistryBuilder) {
    builder
        .register_renderer(PortalRenderer)
        .register_renderer(AnchorRenderer);
}
