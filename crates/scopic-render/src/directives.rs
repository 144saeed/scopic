use crate::sanitize::sanitize_svg_bytes;
use scopic_ir::{AdmonitionKindIR, BlockKindIR, CollapseIR, HlLineIR, InlineIR, RuntimeKindIR};
use scopic_myst::{DirectiveBody, DirectiveNode, Span};
use scopic_plugin_api::{PendingEdge, RenderCtx, RenderError, Renderer};
use std::path::Path;

/// Compile a caption written in MyST inline syntax (math, roles, emphasis, links).
pub fn compile_caption(ctx: &mut dyn RenderCtx, text: &str) -> Vec<InlineIR> {
    let ast = scopic_myst::parse_port(text.trim().as_bytes(), ctx.source_path().as_str());
    let inlines: Vec<_> = ast
        .blocks
        .iter()
        .filter_map(|b| match &b.value {
            scopic_myst::Block::Paragraph(i) => Some(i.clone()),
            _ => None,
        })
        .flatten()
        .collect();
    if inlines.is_empty() {
        return vec![InlineIR::Text {
            text: text.trim().to_owned(),
        }];
    }
    ctx.compile_inlines(&inlines)
}

#[must_use]
pub fn parse_line_ranges(spec: &str) -> Vec<u32> {
    let mut out = Vec::new();
    for part in spec.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((a, b)) = trimmed.split_once('-') {
            if let (Ok(start), Ok(end)) = (a.trim().parse::<u32>(), b.trim().parse::<u32>()) {
                for line in start..=end {
                    if !out.contains(&line) {
                        out.push(line);
                    }
                }
            }
        } else if let Ok(line) = trimmed.parse::<u32>()
            && !out.contains(&line)
        {
            out.push(line);
        }
    }
    out.sort_unstable();
    out
}

pub struct MathDirectiveRenderer;

impl Renderer for MathDirectiveRenderer {
    fn name(&self) -> &'static str {
        "math"
    }

    fn known_options(&self) -> Option<&'static [&'static str]> {
        Some(&["label", "name", "tag"])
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
        ctx.require_runtime(RuntimeKindIR::Katex);

        let tex = match &node.body {
            DirectiveBody::Raw(s) => s.trim().to_owned(),
            DirectiveBody::Empty | DirectiveBody::Parsed(_) => String::new(),
        };

        let mut label = node.target.clone();
        let mut tag_override: Option<String> = None;

        for (k, v, _) in &node.options {
            match k.as_str() {
                "label" | "name" if !v.is_empty() => label = Some(v.clone()),
                "tag" if !v.is_empty() => tag_override = Some(v.clone()),
                _ => {}
            }
        }

        let number = if let Some(tag) = tag_override {
            Some(tag)
        } else {
            ctx.claim_label_number(label.as_deref())
        };

        let implemented_by = if let Some(lbl) = label.as_deref() {
            ctx.implementations_for(lbl)
        } else {
            Vec::new()
        };

        Ok(BlockKindIR::Math {
            tex,
            label,
            number,
            implemented_by,
            terms: Vec::new(),
        })
    }
}

pub struct AdmonitionRenderer {
    pub directive_name: &'static str,
    pub kind: AdmonitionKindIR,
}

impl Renderer for AdmonitionRenderer {
    fn name(&self) -> &'static str {
        self.directive_name
    }

    fn known_options(&self) -> Option<&'static [&'static str]> {
        Some(&["title", "class"])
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
        let mut title = node
            .argument
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|t| vec![InlineIR::Text { text: t.to_owned() }]);

        for (k, v, _) in &node.options {
            if k == "title" && !v.is_empty() {
                title = Some(vec![InlineIR::Text { text: v.clone() }]);
            }
        }

        let children = match &node.body {
            DirectiveBody::Empty => Vec::new(),
            DirectiveBody::Raw(txt) => vec![scopic_ir::BlockIR {
                id: scopic_plugin_api::make_block_id("admonition_body", txt, 1),
                kind: BlockKindIR::Paragraph {
                    inlines: vec![InlineIR::Text { text: txt.clone() }],
                },
            }],
            DirectiveBody::Parsed(blocks) => ctx.compile_blocks(blocks),
        };

        Ok(BlockKindIR::Admonition {
            kind: self.kind,
            title,
            children,
        })
    }
}

pub struct FigureRenderer {
    pub directive_name: &'static str,
}

impl Renderer for FigureRenderer {
    fn name(&self) -> &'static str {
        self.directive_name
    }

    fn known_options(&self) -> Option<&'static [&'static str]> {
        Some(&["alt", "width", "name", "label", "caption", "align"])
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
        let raw_path = node
            .argument
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or(RenderError::MissingArgument {
                directive: self.directive_name,
            })?;

        let resolved = ctx
            .resolve_path(raw_path)
            .map_err(|reason| RenderError::InvalidPath {
                directive: self.directive_name,
                path: raw_path.to_owned(),
                reason,
            })?;

        let raw_bytes = ctx
            .read_file(&resolved)
            .map_err(|reason| RenderError::InvalidPath {
                directive: self.directive_name,
                path: raw_path.to_owned(),
                reason,
            })?;

        let ext = Path::new(&resolved.path)
            .extension()
            .and_then(|e| e.to_str())
            .map_or_else(|| "bin".to_owned(), str::to_ascii_lowercase);

        let (final_bytes, mime) = if ext == "svg" {
            let clean = sanitize_svg_bytes(&raw_bytes);
            (std::sync::Arc::from(clean.into_bytes()), "image/svg+xml")
        } else {
            (raw_bytes, mime_for_ext(&ext))
        };

        let asset = ctx.add_asset(final_bytes, mime, &ext);

        let mut alt = String::new();
        let mut width: Option<String> = None;
        let mut label = node.target.clone();
        let mut caption_opt: Option<String> = None;

        for (k, v, _) in &node.options {
            match k.as_str() {
                "alt" => alt.clone_from(v),
                "width" if !v.is_empty() => width = Some(v.clone()),
                "name" | "label" if !v.is_empty() => label = Some(v.clone()),
                "caption" if !v.is_empty() => caption_opt = Some(v.clone()),
                _ => {}
            }
        }

        let caption_src = caption_opt.or_else(|| match &node.body {
            DirectiveBody::Raw(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
            _ => None,
        });
        let caption = caption_src.as_deref().map(|c| compile_caption(ctx, c));

        if alt.is_empty()
            && let Some(src) = &caption_src
        {
            alt.clone_from(src);
        }

        let number = if self.directive_name == "figure" {
            ctx.claim_label_number(label.as_deref())
        } else {
            None
        };

        Ok(BlockKindIR::Figure {
            asset,
            alt,
            caption,
            label,
            number,
            width,
        })
    }
}

pub struct CodeBlockRenderer {
    pub directive_name: &'static str,
}

impl Renderer for CodeBlockRenderer {
    fn name(&self) -> &'static str {
        self.directive_name
    }

    fn known_options(&self) -> Option<&'static [&'static str]> {
        Some(&["caption", "emphasize-lines", "linenos", "name"])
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
        let lang = node
            .argument
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);

        let mut emphasize = Vec::new();
        let mut caption = None;

        for (k, v, _) in &node.options {
            match k.as_str() {
                "emphasize-lines" if !v.is_empty() => emphasize = parse_line_ranges(v),
                "caption" if !v.is_empty() => {
                    caption = Some(compile_caption(ctx, v));
                }
                _ => {}
            }
        }

        let raw_code = match &node.body {
            DirectiveBody::Raw(s) => s.as_str(),
            _ => "",
        };
        let lines: Vec<HlLineIR> = raw_code
            .lines()
            .map(|l| HlLineIR(vec![(0, l.to_owned())]))
            .collect();

        Ok(BlockKindIR::Code {
            lang,
            lines,
            emphasize,
            caption,
            outputs: Vec::new(),
        })
    }
}

pub fn apply_anchor_options(
    ctx: &mut dyn RenderCtx,
    node: &DirectiveNode,
    anchor_ir: &mut scopic_ir::AnchorIR,
) {
    for (k, v, opt_span) in &node.options {
        match k.as_str() {
            "caption" if !v.is_empty() => {
                anchor_ir.caption = Some(compile_caption(ctx, v));
            }
            "collapse" => {
                anchor_ir.collapse = if v == "signature" {
                    CollapseIR::Signature
                } else {
                    CollapseIR::Full
                };
            }
            "emphasize-lines" if !v.is_empty() => {
                if let Some(slice) = &mut anchor_ir.slice {
                    slice.emphasize = parse_line_ranges(v);
                }
            }
            "implements" if !v.is_empty() => {
                for raw_lbl in v.split(',') {
                    let lbl = raw_lbl.trim();
                    if lbl.is_empty() {
                        continue;
                    }
                    ctx.register_edge(PendingEdge::Implements {
                        anchor_key: anchor_ir.key.clone(),
                        label: lbl.to_owned(),
                        span: *opt_span,
                    });
                    if let Some(label_ref) = ctx.resolve_label(lbl) {
                        anchor_ir.implements.push(label_ref);
                    }
                }
            }
            _ => {}
        }
    }
}

fn mime_for_ext(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "json" => "application/json",
        "html" | "htm" => "text/html; charset=utf-8",
        _ => "application/octet-stream",
    }
}
