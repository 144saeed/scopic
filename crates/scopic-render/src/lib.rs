//! `scopic-render` — Built-in directive and role renderers (§8.3).

pub mod diagram;
pub mod directives;
pub mod embed;
pub mod plot;
pub mod roles;
pub mod sanitize;

use directives::{
    AdmonitionRenderer, CodeBlockRenderer, FigureRenderer, MathDirectiveRenderer,
    apply_anchor_options,
};
use roles::{
    EqRoleRenderer, MathRoleRenderer, PortRoleRenderer, RefRoleRenderer, SubSupRoleRenderer,
    SymRoleRenderer,
};
pub use sanitize::sanitize_svg_bytes;
use scopic_ir::{
    AdmonitionKindIR, AnchorTargetIR, BlockKindIR, EmphasisIR, InlineIR, LinkTypeIR, PortalIR,
    PortalKindIR,
};
use scopic_myst::{DirectiveBody, DirectiveNode, Span};
use scopic_plugin_api::{AnchorOpts, RegistryBuilder, RenderCtx, RenderError, Renderer};
use scopic_source::normalize_rel_path;

pub struct PortalRenderer;

impl Renderer for PortalRenderer {
    fn name(&self) -> &'static str {
        "portal"
    }

    fn known_options(&self) -> Option<&'static [&'static str]> {
        Some(&["title", "summary", "emphasis", "group"])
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

        let target_id = ctx
            .resolve_port(raw_target)
            .ok_or_else(|| RenderError::UnknownPort {
                directive: "portal",
                target: raw_target.to_owned(),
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

        let card = portal_card(ctx, &target_id, title_override, summary_override);

        let teaser = match &node.body {
            DirectiveBody::Empty => None,
            DirectiveBody::Raw(txt) => Some(vec![scopic_ir::BlockIR {
                id: scopic_plugin_api::make_block_id("teaser", txt, 1),
                kind: BlockKindIR::Paragraph {
                    inlines: vec![InlineIR::Text { text: txt.clone() }],
                },
            }]),
            DirectiveBody::Parsed(blocks) => Some(ctx.compile_blocks(blocks)),
        };

        Ok(BlockKindIR::PortalGrid {
            cards: vec![PortalIR {
                teaser,
                emphasis,
                group,
                ..card
            }],
        })
    }
}

/// A card for `target` as seen from the current Port: a child card when the current
/// Port is its canonical parent, else a teleport (§5.3 step 7). Shared by `{portal}`
/// and diagram portals (D-12).
pub(crate) fn portal_card(
    ctx: &dyn RenderCtx,
    target: &str,
    title: Option<String>,
    summary: Option<String>,
) -> PortalIR {
    let target = target.to_owned();
    let title = title
        .or_else(|| ctx.port_title(&target))
        .unwrap_or_else(|| target.clone());
    let summary = summary
        .map(|s| vec![InlineIR::Text { text: s }])
        .or_else(|| ctx.port_summary(&target));
    let kind = if ctx.is_canonical_child(&target) {
        PortalKindIR::Child
    } else {
        PortalKindIR::Teleport {
            link_type: LinkTypeIR::SeeAlso,
        }
    };
    PortalIR {
        target,
        kind,
        title: vec![InlineIR::Text { text: title }],
        summary,
        teaser: None,
        emphasis: EmphasisIR::Normal,
        group: None,
        auto: false,
    }
}

pub struct AnchorRenderer;

impl Renderer for AnchorRenderer {
    fn name(&self) -> &'static str {
        "anchor"
    }

    fn known_options(&self) -> Option<&'static [&'static str]> {
        Some(&[
            "name",
            "implements",
            "caption",
            "emphasize-lines",
            "collapse",
            "lang",
            "context",
        ])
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
        let mut opts = AnchorOpts::default();
        for (k, v, _) in &node.options {
            match k.as_str() {
                "name" if !v.is_empty() => explicit_name = Some(v.clone()),
                "lang" if !v.trim().is_empty() => opts.lang = Some(v.trim().to_owned()),
                "context" => opts.context = v.trim().parse::<u32>().unwrap_or(0).min(10),
                _ => {}
            }
        }

        let name = explicit_name.unwrap_or(default_name);
        let mut anchor_ir = ctx.resolve_anchor(&target, &name, &opts, span);
        apply_anchor_options(ctx, node, &mut anchor_ir);

        Ok(BlockKindIR::Anchor(Box::new(anchor_ir)))
    }
}

fn parse_anchor_target(raw: &str) -> Result<(AnchorTargetIR, String), RenderError> {
    if let Some((file_part, sym_part)) = raw.split_once('#') {
        let norm_file = normalize_rel_path(file_part).map_err(|e| RenderError::InvalidPath {
            directive: "anchor",
            path: raw.to_owned(),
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
        let default_name = scopic_plugin_api::split_ordinal(sym)
            .0
            .rsplit(['.', ':', '%'])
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
    } else if let Some((file_part, start, end)) = split_region(raw) {
        let norm_file = normalize_rel_path(file_part).map_err(|e| RenderError::InvalidPath {
            directive: "anchor",
            path: raw.to_owned(),
            reason: e.to_string(),
        })?;
        let stem = std::path::Path::new(&norm_file)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("file")
            .to_owned();
        Ok((
            AnchorTargetIR::Region {
                file: norm_file,
                start,
                end,
            },
            format!("{stem}-L{start}"),
        ))
    } else {
        let norm_file = normalize_rel_path(raw).map_err(|e| RenderError::InvalidPath {
            directive: "anchor",
            path: raw.to_owned(),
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

/// `path:L120-L158` / `path:L120` (the second `L` is optional) → `(path, start, end)`.
fn split_region(raw: &str) -> Option<(&str, u32, u32)> {
    let (file, range) = raw.rsplit_once(":L")?;
    let (a, b) = range.split_once('-').unwrap_or((range, range));
    let b = b.strip_prefix('L').unwrap_or(b);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    if file.is_empty() || !digits(a) || !digits(b) {
        return None;
    }
    Some((file, a.parse().ok()?, b.parse().ok()?))
}

/// Register all built-in directive and role renderers into a [`RegistryBuilder`] (§8.4).
pub fn register_builtins(builder: &mut RegistryBuilder) {
    builder
        .register_renderer(PortalRenderer)
        .register_renderer(AnchorRenderer)
        .register_renderer(MathDirectiveRenderer)
        .register_renderer(diagram::DiagramRenderer)
        .register_renderer(plot::PlotRenderer)
        .register_renderer(embed::EmbedRenderer)
        .register_renderer(FigureRenderer {
            directive_name: "figure",
        })
        .register_renderer(FigureRenderer {
            directive_name: "image",
        })
        .register_renderer(CodeBlockRenderer {
            directive_name: "code-block",
        })
        .register_renderer(CodeBlockRenderer {
            directive_name: "code",
        })
        .register_renderer(AdmonitionRenderer {
            directive_name: "note",
            kind: AdmonitionKindIR::Note,
        })
        .register_renderer(AdmonitionRenderer {
            directive_name: "tip",
            kind: AdmonitionKindIR::Tip,
        })
        .register_renderer(AdmonitionRenderer {
            directive_name: "important",
            kind: AdmonitionKindIR::Important,
        })
        .register_renderer(AdmonitionRenderer {
            directive_name: "warning",
            kind: AdmonitionKindIR::Warning,
        })
        .register_renderer(AdmonitionRenderer {
            directive_name: "caution",
            kind: AdmonitionKindIR::Caution,
        })
        .register_renderer(AdmonitionRenderer {
            directive_name: "danger",
            kind: AdmonitionKindIR::Danger,
        })
        .register_renderer(AdmonitionRenderer {
            directive_name: "attention",
            kind: AdmonitionKindIR::Attention,
        })
        .register_renderer(AdmonitionRenderer {
            directive_name: "hint",
            kind: AdmonitionKindIR::Hint,
        })
        .register_renderer(AdmonitionRenderer {
            directive_name: "error",
            kind: AdmonitionKindIR::Error,
        })
        .register_renderer(AdmonitionRenderer {
            directive_name: "seealso",
            kind: AdmonitionKindIR::Seealso,
        })
        .register_renderer(AdmonitionRenderer {
            directive_name: "admonition",
            kind: AdmonitionKindIR::Generic,
        })
        .register_role(PortRoleRenderer)
        .register_role(EqRoleRenderer)
        .register_role(RefRoleRenderer)
        .register_role(SymRoleRenderer)
        .register_role(MathRoleRenderer)
        .register_role(SubSupRoleRenderer { is_sup: false })
        .register_role(SubSupRoleRenderer { is_sup: true });
}

#[cfg(test)]
mod region_tests {
    use super::split_region;

    #[test]
    fn region_syntax() {
        assert_eq!(split_region("src/a.py:L12-L30"), Some(("src/a.py", 12, 30)));
        assert_eq!(split_region("src/a.py:L12-30"), Some(("src/a.py", 12, 30)));
        assert_eq!(split_region("src/a.py:L7"), Some(("src/a.py", 7, 7)));
        assert_eq!(split_region("src/a.py"), None);
        assert_eq!(split_region("src/a.py:Lx"), None);
        assert_eq!(split_region(":L3"), None);
    }
}
