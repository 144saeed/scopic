use scopic_ir::{DiagnosticIR, InlineIR, LinkTypeIR, SeverityIR, SourceSpanIR, SpanOriginIR};
use scopic_myst::Span;
use scopic_plugin_api::{PendingEdge, RenderCtx, RenderError, RoleRenderer};

/// Parse MyST role content supporting both `` `target` `` and `` `label <target>` `` forms.
#[must_use]
pub fn parse_role_target(content: &str) -> (Option<String>, String) {
    let trimmed = content.trim();
    if let Some(open_angle) = trimmed.rfind('<')
        && trimmed.ends_with('>')
    {
        let label = trimmed[..open_angle].trim();
        let target = trimmed[open_angle + 1..trimmed.len() - 1].trim();
        if !target.is_empty() {
            let label_opt = if label.is_empty() {
                None
            } else {
                Some(label.to_owned())
            };
            return (label_opt, target.to_owned());
        }
    }
    (None, trimmed.to_owned())
}

fn push_unresolved_diag(
    ctx: &mut dyn RenderCtx,
    code: &str,
    severity: SeverityIR,
    message: String,
    span: Span,
) -> u32 {
    let diag_idx = 0;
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
    diag_idx
}

pub struct PortRoleRenderer;

impl RoleRenderer for PortRoleRenderer {
    fn name(&self) -> &'static str {
        "port"
    }

    fn compile(
        &self,
        ctx: &mut dyn RenderCtx,
        content: &str,
        span: Span,
    ) -> Result<InlineIR, RenderError> {
        let (custom_text, raw_target) = parse_role_target(content);
        if raw_target.contains(':') {
            let d = push_unresolved_diag(
                ctx,
                "SCOP-R409",
                SeverityIR::Warning,
                format!("federated port reference `{raw_target}` is not supported yet"),
                span,
            );
            return Ok(InlineIR::Unresolved {
                text: custom_text.unwrap_or(raw_target),
                diagnostic: d,
            });
        }

        let Some(target_id) = ctx.resolve_port(&raw_target) else {
            let d = push_unresolved_diag(
                ctx,
                "SCOP-R401",
                SeverityIR::Error,
                format!("unknown Port reference `{raw_target}`"),
                span,
            );
            return Ok(InlineIR::Unresolved {
                text: custom_text.unwrap_or(raw_target),
                diagnostic: d,
            });
        };

        let display = custom_text
            .or_else(|| ctx.port_title(&target_id))
            .unwrap_or_else(|| target_id.clone());

        if &target_id != ctx.port_id() {
            ctx.register_edge(PendingEdge::CrossLink {
                to: target_id.clone(),
                link_type: LinkTypeIR::SeeAlso,
                label: None,
                is_inline_role: true,
            });
        }

        Ok(InlineIR::PortRef {
            target: target_id,
            link_type: LinkTypeIR::SeeAlso,
            children: vec![InlineIR::Text { text: display }],
        })
    }
}

pub struct EqRoleRenderer;

impl RoleRenderer for EqRoleRenderer {
    fn name(&self) -> &'static str {
        "eq"
    }

    fn compile(
        &self,
        ctx: &mut dyn RenderCtx,
        content: &str,
        span: Span,
    ) -> Result<InlineIR, RenderError> {
        let (_, label) = parse_role_target(content);
        let Some(target) = ctx.resolve_label(&label) else {
            let d = push_unresolved_diag(
                ctx,
                "SCOP-R402",
                SeverityIR::Error,
                format!("unknown equation label `{label}`"),
                span,
            );
            return Ok(InlineIR::Unresolved {
                text: format!("({label})"),
                diagnostic: d,
            });
        };

        Ok(InlineIR::EqRef {
            label: target.label,
            port: target.port,
            block: target.block,
            number: target.number,
        })
    }
}

pub struct RefRoleRenderer;

impl RoleRenderer for RefRoleRenderer {
    fn name(&self) -> &'static str {
        "ref"
    }

    fn compile(
        &self,
        ctx: &mut dyn RenderCtx,
        content: &str,
        span: Span,
    ) -> Result<InlineIR, RenderError> {
        let (custom_text, label) = parse_role_target(content);
        let Some(target) = ctx.resolve_label(&label) else {
            let d = push_unresolved_diag(
                ctx,
                "SCOP-R402",
                SeverityIR::Error,
                format!("unknown reference label `{label}`"),
                span,
            );
            return Ok(InlineIR::Unresolved {
                text: custom_text.unwrap_or(label),
                diagnostic: d,
            });
        };

        let display = custom_text.unwrap_or_else(|| {
            target
                .number
                .clone()
                .unwrap_or_else(|| target.label.clone())
        });

        Ok(InlineIR::Ref {
            label: target.label,
            port: target.port,
            block: target.block,
            children: vec![InlineIR::Text { text: display }],
        })
    }
}

pub struct SymRoleRenderer;

impl RoleRenderer for SymRoleRenderer {
    fn name(&self) -> &'static str {
        "sym"
    }

    fn compile(
        &self,
        ctx: &mut dyn RenderCtx,
        content: &str,
        span: Span,
    ) -> Result<InlineIR, RenderError> {
        let (custom_text, raw_target) = parse_role_target(content);
        let (resolved, anchor) = ctx.resolve_symbol(&raw_target);
        if resolved.is_none() && anchor.is_none() {
            push_unresolved_diag(
                ctx,
                "SCOP-R405",
                SeverityIR::Warning,
                format!("unresolved symbol reference `{raw_target}`"),
                span,
            );
        }

        let display = custom_text.unwrap_or_else(|| {
            raw_target
                .rsplit(['#', '.', ':'])
                .find(|s| !s.is_empty())
                .unwrap_or(&raw_target)
                .to_owned()
        });

        Ok(InlineIR::SymRef {
            target: raw_target,
            resolved,
            anchor,
            children: vec![InlineIR::Code { text: display }],
        })
    }
}

pub struct MathRoleRenderer;

impl RoleRenderer for MathRoleRenderer {
    fn name(&self) -> &'static str {
        "math"
    }

    fn compile(
        &self,
        _ctx: &mut dyn RenderCtx,
        content: &str,
        _span: Span,
    ) -> Result<InlineIR, RenderError> {
        Ok(InlineIR::Math {
            tex: content.trim().to_owned(),
        })
    }
}

pub struct SubSupRoleRenderer {
    pub is_sup: bool,
}

impl RoleRenderer for SubSupRoleRenderer {
    fn name(&self) -> &'static str {
        if self.is_sup { "sup" } else { "sub" }
    }

    fn compile(
        &self,
        _ctx: &mut dyn RenderCtx,
        content: &str,
        _span: Span,
    ) -> Result<InlineIR, RenderError> {
        let children = vec![InlineIR::Text {
            text: content.to_owned(),
        }];
        if self.is_sup {
            Ok(InlineIR::Sup { children })
        } else {
            Ok(InlineIR::Sub { children })
        }
    }
}
