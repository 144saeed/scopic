use crate::error::CompileError;
use crate::references::{
    AssetTable, PortAstRef, ReferenceIndex, build_reference_index, make_block_id,
};
use crate::topology::{
    PortTopologyInput, Topology, UNPLACED_GROUP, resolve_target_id, resolve_topology,
};
use crate::{CompileInputs, CompileOutput};
use rayon::prelude::*;
use scopic_config::{MapConfig, PortFrontmatter, derive_implicit_id, is_valid_port_id};
use scopic_drift::{
    AnchorKind, Baseline, LockAnchor, LockFile, NORMALIZER_VERSION, compare_with_baseline,
    region_hash,
};
use scopic_ir::{
    AlignIR, AnchorIR, AnchorRefIR, AnchorTargetIR, AssetRefIR, BlockIR, BlockKindIR, CodeSliceIR,
    CollapseIR, CrossLinkIR, DiagnosticCountsIR, DiagnosticIR, DriftIR, DriftStateIR,
    DriftSummaryIR, EmphasisIR, FootnoteIR, GeneratorIR, Hash128, HlLineIR, IR_VERSION, InlineIR,
    LabelRefIR, LinkOriginIR, LinkTypeIR, MapIR, MapMetaIR, PortIR, PortId, PortSummaryIR,
    PortalIR, PortalKindIR, RelPath, RuntimeKindIR, RuntimeRefIR, SeverityIR, SourceSpanIR,
    SpanOriginIR, SymbolLocIR, TargetIR, TargetModeIR,
};
use scopic_myst::{Align, Block, Inline, Node, PortAst, Span, parse_port};
use scopic_plugin_api::{
    AnchorOpts, NormalizeOpts, PathBase, PendingEdge, RenderCtx, ResolvedPath, SourceFile,
    SymbolMatch, match_symbol, split_ordinal,
};
use scopic_source::{SourceProvider, hash128, normalize_rel_path};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

struct ParsedPort {
    id: PortId,
    source_path: RelPath,
    frontmatter: PortFrontmatter,
    frontmatter_span: Span,
    ast: PortAst,
    title_text: String,
    title_inlines: Vec<InlineIR>,
    summary_inlines: Option<Vec<InlineIR>>,
    portal_targets: Vec<(String, Span)>,
}

pub(crate) fn run_compile(inputs: &CompileInputs<'_>) -> Result<CompileOutput, CompileError> {
    let ParsedMap {
        ports: parsed_list,
        id_to_idx,
        alias_to_id,
        diagnostics: identity_diagnostics,
    } = parse_all_ports(inputs)?;

    let mut map_diagnostics = identity_diagnostics;
    // §3.2: unknown top-level keys are a forward-compatibility warning. Tables that the
    // spec defines but this version does not implement yet are accepted silently.
    for key in inputs.config.unknown.keys() {
        if !matches!(key.as_str(), "bibliography" | "serve") {
            map_diagnostics.push(DiagnosticIR {
                code: "SCOP-C003".to_owned(),
                severity: SeverityIR::Warning,
                message: format!("unknown key or table `{key}` in scop.toml; ignored"),
                port: None,
                block: None,
                span: Some(map_span(&"scop.toml".to_owned(), Span::default())),
                help: None,
                related: Vec::new(),
            });
        }
    }
    let topo_inputs: Vec<PortTopologyInput> = parsed_list
        .iter()
        .map(|p| PortTopologyInput {
            id: p.id.clone(),
            source_path: p.source_path.clone(),
            explicit_parent: p.frontmatter.parent.clone(),
            explicit_parent_span: p.frontmatter_span,
            portal_targets: p.portal_targets.clone(),
            group: p.frontmatter.group.clone(),
            order: p.frontmatter.order,
            title: p.title_text.clone(),
        })
        .collect();
    let topo = resolve_topology(
        inputs.config,
        &topo_inputs,
        &id_to_idx,
        &alias_to_id,
        &mut map_diagnostics,
    )?;

    let ports_by_id: BTreeMap<PortId, PortAstRef<'_>> = parsed_list
        .iter()
        .map(|p| {
            (
                p.id.clone(),
                PortAstRef {
                    id: &p.id,
                    source_path: &p.source_path,
                    ast: &p.ast,
                },
            )
        })
        .collect();

    let ref_index = build_reference_index(
        &topo,
        &ports_by_id,
        inputs.config.math.numbering,
        &mut map_diagnostics,
    );

    let mut assets = AssetTable::default();
    let mut cross_links = Vec::new();
    let mut port_runtimes: BTreeMap<PortId, Vec<RuntimeKindIR>> = BTreeMap::new();
    let mut observed: BTreeMap<String, LockAnchor> = BTreeMap::new();

    let (compiled_ports, mut diagnostics) = compile_all_ports(
        inputs,
        &parsed_list,
        &id_to_idx,
        &alias_to_id,
        &topo,
        &ref_index,
        &mut assets,
        &mut cross_links,
        &mut port_runtimes,
        &mut observed,
    )?;
    diagnostics.extend(map_diagnostics.iter().cloned());

    let manifest = assemble_manifest(
        inputs,
        &parsed_list,
        &id_to_idx,
        alias_to_id,
        &topo,
        &ref_index,
        &compiled_ports,
        cross_links,
        &port_runtimes,
        map_diagnostics,
    )?;

    Ok(CompileOutput {
        manifest,
        ports: compiled_ports,
        assets,
        diagnostics,
        observed,
    })
}

/// Choose a Port's id (F-1..F-3), recording `SCOP-I202` / `SCOP-I203` on its AST.
fn resolve_port_id(
    fm: &PortFrontmatter,
    fm_span: Span,
    source_path: &RelPath,
    ast: &mut PortAst,
) -> PortId {
    let implicit = derive_implicit_id(source_path);
    match &fm.id {
        Some(explicit) if is_valid_port_id(explicit) => explicit.clone(),
        Some(explicit) => {
            ast.diagnostics.push(identity_diag(
                "SCOP-I202",
                SeverityIR::Error,
                format!("invalid Port id `{explicit}`; falling back to implicit id `{implicit}`"),
                &implicit,
                source_path,
                fm_span,
                Some("ids must match ^[a-z0-9]+(-[a-z0-9]+)*$ and be at most 64 chars"),
            ));
            implicit
        }
        None => {
            ast.diagnostics.push(identity_diag(
                "SCOP-I203",
                SeverityIR::Hint,
                format!("Port uses implicit id `{implicit}` derived from its path"),
                &implicit,
                source_path,
                fm_span,
                Some("add `id:` to the frontmatter so renaming the file keeps links stable"),
            ));
            implicit
        }
    }
}

/// Register frontmatter aliases (F-2), recording `SCOP-I204` for collisions.
fn register_aliases(
    parsed_list: &mut [ParsedPort],
    id_to_idx: &BTreeMap<PortId, usize>,
    alias_to_id: &mut BTreeMap<String, PortId>,
) {
    // Pass 2 — aliases (F-2): must not collide with any id or an earlier alias
    // (earlier = sorted map-relative path order, so the outcome is deterministic).
    for port in parsed_list.iter_mut() {
        for alias in &port.frontmatter.aliases {
            let clash = if id_to_idx.contains_key(alias) {
                Some(format!("the Port id `{alias}`"))
            } else {
                alias_to_id
                    .get(alias)
                    .map(|owner| format!("an alias of Port `{owner}`"))
            };
            if let Some(what) = clash {
                port.ast.diagnostics.push(identity_diag(
                    "SCOP-I204",
                    SeverityIR::Error,
                    format!("alias `{alias}` collides with {what}; alias ignored"),
                    &port.id,
                    &port.source_path,
                    port.frontmatter_span,
                    None,
                ));
            } else {
                alias_to_id.insert(alias.clone(), port.id.clone());
            }
        }
    }
}

struct ParsedMap {
    ports: Vec<ParsedPort>,
    id_to_idx: BTreeMap<PortId, usize>,
    alias_to_id: BTreeMap<String, PortId>,
    /// Identity diagnostics not attributable to a surviving Port (e.g. `SCOP-I201`).
    diagnostics: Vec<DiagnosticIR>,
}

fn parse_all_ports(inputs: &CompileInputs<'_>) -> Result<ParsedMap, CompileError> {
    let md_files = inputs.map_files.list_markdown_files()?;
    let raw_asts: Vec<Result<(RelPath, PortAst), CompileError>> = md_files
        .par_iter()
        .map(|rel| {
            let bytes = inputs.map_files.read(rel)?;
            Ok((rel.clone(), parse_port(&bytes, rel)))
        })
        .collect();

    let mut parsed_list = Vec::with_capacity(raw_asts.len());
    let mut id_to_idx: BTreeMap<PortId, usize> = BTreeMap::new();
    let mut alias_to_id: BTreeMap<String, PortId> = BTreeMap::new();
    let mut map_diagnostics: Vec<DiagnosticIR> = Vec::new();

    // Pass 1 — ids (F-1..F-3). Files arrive sorted, so "first path wins" is deterministic.
    for item in raw_asts {
        let (source_path, mut ast) = item?;
        let (fm, fm_span) = ast.frontmatter.as_ref().map_or_else(
            || (PortFrontmatter::default(), Span::default()),
            |(f, s)| (f.clone(), *s),
        );

        let id = resolve_port_id(&fm, fm_span, &source_path, &mut ast);
        for key in fm.unknown.keys() {
            ast.diagnostics.push(identity_diag(
                "SCOP-P108",
                SeverityIR::Warning,
                format!("unknown frontmatter key `{key}`; ignored"),
                &id,
                &source_path,
                fm_span,
                Some("known keys: id, title, summary, parent, order, emphasis, group, aliases, links, tags, kind"),
            ));
        }

        if let Some(&first_idx) = id_to_idx.get(&id) {
            let first: &ParsedPort = &parsed_list[first_idx];
            let mut d = identity_diag(
                "SCOP-I201",
                SeverityIR::Error,
                format!(
                    "duplicate Port id `{id}`: `{source_path}` is ignored, `{}` keeps the id",
                    first.source_path
                ),
                &id,
                &source_path,
                fm_span,
                Some("give one of the Ports a different `id:`"),
            );
            d.related
                .push(map_span(&first.source_path, first.frontmatter_span));
            map_diagnostics.push(d);
            continue;
        }

        let title_text = extract_title(&fm, &ast, &id);
        let title_inlines = vec![InlineIR::Text {
            text: title_text.clone(),
        }];
        let summary_inlines = fm
            .summary
            .as_ref()
            .map(|s| vec![InlineIR::Text { text: s.clone() }]);
        let portal_targets = collect_portal_targets(&ast.blocks);

        let idx = parsed_list.len();
        id_to_idx.insert(id.clone(), idx);
        parsed_list.push(ParsedPort {
            id,
            source_path,
            frontmatter: fm,
            frontmatter_span: fm_span,
            ast,
            title_text,
            title_inlines,
            summary_inlines,
            portal_targets,
        });
    }

    register_aliases(&mut parsed_list, &id_to_idx, &mut alias_to_id);

    Ok(ParsedMap {
        ports: parsed_list,
        id_to_idx,
        alias_to_id,
        diagnostics: map_diagnostics,
    })
}

// TODO(engine step): split; allowed only to unblock CI.
#[allow(clippy::too_many_lines)]
#[allow(clippy::too_many_arguments)]
fn compile_all_ports(
    inputs: &CompileInputs<'_>,
    parsed_list: &[ParsedPort],
    id_to_idx: &BTreeMap<PortId, usize>,
    alias_to_id: &BTreeMap<String, PortId>,
    topo: &Topology,
    ref_index: &ReferenceIndex,
    assets: &mut AssetTable,
    cross_links: &mut Vec<CrossLinkIR>,
    port_runtimes: &mut BTreeMap<PortId, Vec<RuntimeKindIR>>,
    observed: &mut BTreeMap<String, LockAnchor>,
) -> Result<(BTreeMap<PortId, PortIR>, Vec<DiagnosticIR>), CompileError> {
    let title_map: BTreeMap<PortId, String> = parsed_list
        .iter()
        .map(|p| (p.id.clone(), p.title_text.clone()))
        .collect();
    let summary_map: BTreeMap<PortId, Option<Vec<InlineIR>>> = parsed_list
        .iter()
        .map(|p| (p.id.clone(), p.summary_inlines.clone()))
        .collect();

    let group_map: BTreeMap<PortId, Option<String>> = parsed_list
        .iter()
        .map(|p| (p.id.clone(), p.frontmatter.group.clone()))
        .collect();
    let mut compiled_ports: BTreeMap<PortId, PortIR> = BTreeMap::new();
    let mut all_diagnostics: Vec<DiagnosticIR> = Vec::new();

    for p in parsed_list {
        let children_of_p = topo.children.get(&p.id).cloned().unwrap_or_default();
        let (footnote_numbers, footnote_defs) = number_footnotes(&p.ast.blocks);
        let mut ctx = EngineRenderCtx {
            port_id: &p.id,
            source_path: &p.source_path,
            config: inputs.config,
            map_files: inputs.map_files,
            source: inputs.source,
            registry: inputs.registry,
            id_to_idx,
            alias_to_id,
            title_map: &title_map,
            summary_map: &summary_map,
            canonical_children: &children_of_p,
            ref_index,
            assets,
            used_runtimes: BTreeSet::new(),
            pending_edges: Vec::new(),
            footnotes: Vec::new(),
            footnote_numbers,
            footnote_defs,
            diagnostics: p.ast.diagnostics.clone(),
            lock: inputs.lock,
            observed: Vec::new(),
        };

        // Frontmatter cross-links (T-5)
        for link in &p.frontmatter.links {
            if let Some(target_id) = resolve_target_id(&link.to, id_to_idx, alias_to_id) {
                if target_id == p.id {
                    ctx.diagnostics.push(DiagnosticIR {
                        code: "SCOP-R410".to_owned(),
                        severity: SeverityIR::Hint,
                        message: format!("self-link on Port `{}` dropped", p.id),
                        port: Some(p.id.clone()),
                        block: None,
                        span: Some(map_span(&p.source_path, p.frontmatter_span)),
                        help: None,
                        related: Vec::new(),
                    });
                } else {
                    cross_links.push(CrossLinkIR {
                        from: p.id.clone(),
                        to: target_id,
                        link_type: link.link_type.into(),
                        label: link.label.clone(),
                        origin: LinkOriginIR::Frontmatter,
                    });
                }
            } else {
                ctx.diagnostics.push(DiagnosticIR {
                    code: "SCOP-R401".to_owned(),
                    severity: SeverityIR::Error,
                    message: format!("frontmatter link references unknown Port `{}`", link.to),
                    port: Some(p.id.clone()),
                    block: None,
                    span: Some(map_span(&p.source_path, p.frontmatter_span)),
                    help: None,
                    related: Vec::new(),
                });
            }
        }

        let mut blocks = ctx.compile_blocks(&p.ast.blocks);

        // Emit edges collected from inline roles & anchor `:implements:`
        for (block_id, edge) in &ctx.pending_edges {
            match edge {
                PendingEdge::CrossLink {
                    to,
                    link_type,
                    label,
                    is_inline_role,
                } => {
                    let origin = if *is_inline_role {
                        LinkOriginIR::InlineRole {
                            block: block_id.clone(),
                        }
                    } else {
                        LinkOriginIR::Frontmatter
                    };
                    cross_links.push(CrossLinkIR {
                        from: p.id.clone(),
                        to: to.clone(),
                        link_type: *link_type,
                        label: label.clone(),
                        origin,
                    });
                }
                PendingEdge::Implements {
                    anchor_key,
                    label,
                    span,
                } => {
                    if let Some(lbl_ir) = ref_index.labels.get(label) {
                        if lbl_ir.port != p.id {
                            cross_links.push(CrossLinkIR {
                                from: p.id.clone(),
                                to: lbl_ir.port.clone(),
                                link_type: LinkTypeIR::Implements,
                                label: Some(label.clone()),
                                origin: LinkOriginIR::Implements {
                                    anchor: anchor_key.clone(),
                                    label: label.clone(),
                                },
                            });
                        }
                    } else {
                        ctx.diagnostics.push(DiagnosticIR {
                            code: "SCOP-R402".to_owned(),
                            severity: SeverityIR::Error,
                            message: format!(
                                "anchor `{anchor_key}` `:implements:` unknown label `{label}`"
                            ),
                            port: Some(p.id.clone()),
                            block: Some(block_id.clone()),
                            span: Some(map_span(&p.source_path, *span)),
                            help: None,
                            related: Vec::new(),
                        });
                    }
                }
            }
        }

        // T-6: a portal whose target has another canonical parent renders as a teleport card.
        for (raw, span) in &p.portal_targets {
            if let Some(target) = resolve_target_id(raw, id_to_idx, alias_to_id)
                && target != p.id
                && !children_of_p.contains(&target)
            {
                ctx.report(
                    "SCOP-T306",
                    SeverityIR::Hint,
                    format!(
                        "portal to `{target}` is shown as a teleport card: its canonical parent is not `{}`",
                        p.id
                    ),
                    *span,
                    Some("use {port} or frontmatter `links:` for lateral relations"),
                );
            }
        }

        let auto_children = append_auto_child_portals(
            p,
            &children_of_p,
            &topo.orphans,
            &title_map,
            &summary_map,
            &group_map,
            &mut blocks,
        );
        // §5.3 step 8: a child placed only via `parent:` gets an auto card at the end.
        for child_id in auto_children {
            let child = &parsed_list[id_to_idx[&child_id]];
            ctx.diagnostics.push(DiagnosticIR {
                code: "SCOP-T307".to_owned(),
                severity: SeverityIR::Hint,
                message: format!(
                    "child Port `{child_id}` has no `{{portal}}` in `{}`; an auto card is appended",
                    p.id
                ),
                port: Some(p.id.clone()),
                block: None,
                span: Some(map_span(&child.source_path, child.frontmatter_span)),
                help: Some(
                    "place a `{portal}` in the parent to control where the card appears".to_owned(),
                ),
                related: Vec::new(),
            });
        }
        blocks = merge_adjacent_portal_grids(blocks);

        // Emit TeleportCard cross-links (T-6) after merging, so `block` names a grid
        // that still exists in the shard.
        for blk in &blocks {
            if let BlockKindIR::PortalGrid { cards } = &blk.kind {
                for card in cards {
                    if let PortalKindIR::Teleport { link_type } = card.kind {
                        cross_links.push(CrossLinkIR {
                            from: p.id.clone(),
                            to: card.target.clone(),
                            link_type,
                            label: None,
                            origin: LinkOriginIR::TeleportCard {
                                block: blk.id.clone(),
                            },
                        });
                    }
                }
            }
        }

        for d in &mut ctx.diagnostics {
            if d.port.is_none() {
                d.port = Some(p.id.clone());
            }
        }
        all_diagnostics.extend(ctx.diagnostics.iter().cloned());
        observed.extend(ctx.observed.into_iter().map(|a| (a.key.clone(), a)));

        let rts: Vec<RuntimeKindIR> = ctx.used_runtimes.into_iter().collect();
        port_runtimes.insert(p.id.clone(), rts);

        let mut shard = PortIR {
            ir_version: IR_VERSION.to_owned(),
            id: p.id.clone(),
            content_hash: String::new(),
            title: p.title_inlines.clone(),
            blocks,
            bibliography: Vec::new(),
            footnotes: {
                let mut f = ctx.footnotes;
                f.sort_by_key(|f| f.n);
                f
            },
            diagnostics: ctx.diagnostics,
            source_path: p.source_path.clone(),
        };
        shard.content_hash = compute_json_hash(&shard)?;
        compiled_ports.insert(p.id.clone(), shard);
    }

    Ok((compiled_ports, all_diagnostics))
}

fn append_auto_child_portals(
    p: &ParsedPort,
    children_of_p: &[PortId],
    orphans: &BTreeSet<PortId>,
    title_map: &BTreeMap<PortId, String>,
    summary_map: &BTreeMap<PortId, Option<Vec<InlineIR>>>,
    group_map: &BTreeMap<PortId, Option<String>>,
    blocks: &mut Vec<BlockIR>,
) -> Vec<PortId> {
    let placed_targets: BTreeSet<PortId> = blocks
        .iter()
        .filter_map(|b| match &b.kind {
            BlockKindIR::PortalGrid { cards } => Some(cards),
            _ => None,
        })
        .flatten()
        .map(|c| c.target.clone())
        .collect();

    let mut auto_cards = Vec::new();
    for child_id in children_of_p {
        if !placed_targets.contains(child_id) {
            let c_title = title_map
                .get(child_id)
                .cloned()
                .unwrap_or_else(|| child_id.clone());
            let c_summary = summary_map.get(child_id).cloned().flatten();
            let group = if orphans.contains(child_id) {
                Some(UNPLACED_GROUP.to_owned())
            } else {
                group_map.get(child_id).cloned().flatten()
            };
            auto_cards.push(PortalIR {
                target: child_id.clone(),
                kind: PortalKindIR::Child,
                title: vec![InlineIR::Text { text: c_title }],
                summary: c_summary,
                teaser: None,
                emphasis: EmphasisIR::Normal,
                group,
                auto: true,
            });
        }
    }
    let placed_by_parent_only: Vec<PortId> = auto_cards
        .iter()
        .filter(|c| !orphans.contains(&c.target))
        .map(|c| c.target.clone())
        .collect();
    if !auto_cards.is_empty() {
        let bid = make_block_id("portal_grid", &format!("auto:{}", p.id), 1);
        blocks.push(BlockIR {
            id: bid,
            kind: BlockKindIR::PortalGrid { cards: auto_cards },
        });
    }
    placed_by_parent_only
}

// TODO(engine step): split; allowed only to unblock CI.
#[allow(clippy::too_many_lines)]
#[allow(clippy::too_many_arguments)]
fn assemble_manifest(
    inputs: &CompileInputs<'_>,
    parsed_list: &[ParsedPort],
    id_to_idx: &BTreeMap<PortId, usize>,
    alias_to_id: BTreeMap<String, PortId>,
    topo: &Topology,
    ref_index: &ReferenceIndex,
    compiled_ports: &BTreeMap<PortId, PortIR>,
    mut cross_links: Vec<CrossLinkIR>,
    port_runtimes: &BTreeMap<PortId, Vec<RuntimeKindIR>>,
    map_diagnostics: Vec<DiagnosticIR>,
) -> Result<MapIR, CompileError> {
    let mut port_summaries = Vec::with_capacity(topo.preorder.len());
    let mut total_diag_counts = DiagnosticCountsIR::default();
    let mut all_used_runtimes = BTreeSet::new();

    for d in &map_diagnostics {
        match d.severity {
            SeverityIR::Error => total_diag_counts.error += 1,
            SeverityIR::Warning => total_diag_counts.warning += 1,
            SeverityIR::Info => total_diag_counts.info += 1,
            SeverityIR::Hint => total_diag_counts.hint += 1,
        }
    }

    for (preorder_idx, pid) in topo.preorder.iter().enumerate() {
        let p = &parsed_list[id_to_idx[pid]];
        let shard = &compiled_ports[pid];
        let shard_json = serde_json::to_vec(shard)?;
        let dcounts = count_diagnostics(&shard.diagnostics);
        total_diag_counts.error += dcounts.error;
        total_diag_counts.warning += dcounts.warning;
        total_diag_counts.info += dcounts.info;
        total_diag_counts.hint += dcounts.hint;

        let rts = port_runtimes.get(pid).cloned().unwrap_or_default();
        all_used_runtimes.extend(rts.iter().copied());

        port_summaries.push(PortSummaryIR {
            id: pid.clone(),
            title: p.title_text.clone(),
            summary: p.summary_inlines.clone(),
            parent: topo.parent.get(pid).cloned().flatten(),
            children: topo.children.get(pid).cloned().unwrap_or_default(),
            depth: topo.depth.get(pid).copied().unwrap_or(0),
            preorder: u32::try_from(preorder_idx).unwrap_or(u32::MAX),
            emphasis: p
                .frontmatter
                .emphasis
                .map_or(EmphasisIR::Normal, Into::into),
            group: p.frontmatter.group.clone(),
            tags: p.frontmatter.tags.clone(),
            shard_hash: shard.content_hash.clone(),
            shard_bytes: u64::try_from(shard_json.len()).unwrap_or(u64::MAX),
            drift: summarize_port_drift(shard),
            diagnostics: dcounts,
            runtimes: rts,
            source_path: p.source_path.clone(),
        });
    }

    let preorder_lookup: BTreeMap<&str, usize> = topo
        .preorder
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    cross_links.sort_by_key(|cl| {
        (
            preorder_lookup
                .get(cl.from.as_str())
                .copied()
                .unwrap_or(usize::MAX),
            preorder_lookup
                .get(cl.to.as_str())
                .copied()
                .unwrap_or(usize::MAX),
            cl.link_type,
        )
    });

    let mut aliases: Vec<scopic_ir::AliasIR> = alias_to_id
        .into_iter()
        .filter(|(a, _)| !id_to_idx.contains_key(a))
        .map(|(alias, port)| scopic_ir::AliasIR { alias, port })
        .collect();
    aliases.sort_by(|a, b| a.alias.cmp(&b.alias));

    let runtimes: Vec<RuntimeRefIR> = all_used_runtimes
        .into_iter()
        .map(|kind| RuntimeRefIR {
            kind,
            assets: Vec::new(),
        })
        .collect();

    let mut manifest = MapIR {
        ir_version: IR_VERSION.to_owned(),
        content_hash: String::new(),
        generator: GeneratorIR {
            name: "scopic".to_owned(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
        },
        map: MapMetaIR {
            title: inputs.config.map.title.clone(),
            description: inputs.config.map.description.clone(),
            namespace: inputs.config.map.namespace.clone(),
            root: inputs.config.map.root.clone(),
            format_version: inputs.config.format_version,
            numbering: inputs.config.math.numbering.into(),
            math_macros: inputs
                .config
                .math
                .macros
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
            show_drift: inputs.config.drift.show_in_bundle,
        },
        target: TargetIR {
            mode: TargetModeIR::InRepo,
            remote: inputs.source.identity().remote.clone(),
            revision: inputs.source.identity().revision.clone(),
            pinned_revision: inputs.config.target.revision.clone(),
            dirty: inputs.source.identity().dirty,
            license: inputs.source.identity().license.clone(),
        },
        dev_rev: None,
        ports: port_summaries,
        cross_links,
        trails: Vec::new(),
        labels: ref_index.label_list.clone(),
        aliases,
        runtimes,
        diagnostics: total_diag_counts,
        map_diagnostics,
        search: None,
        overlays: None,
        federation: None,
    };
    manifest.content_hash = compute_json_hash(&manifest)?;
    Ok(manifest)
}

fn extract_title(fm: &PortFrontmatter, ast: &PortAst, fallback_id: &str) -> String {
    if let Some(t) = &fm.title
        && !t.trim().is_empty()
    {
        return t.trim().to_owned();
    }
    for b in &ast.blocks {
        if let Block::Heading {
            level: 1, inlines, ..
        } = &b.value
        {
            let plain = flatten_ast_inlines(inlines);
            if !plain.trim().is_empty() {
                return plain.trim().to_owned();
            }
        }
    }
    fallback_id.to_owned()
}

pub(crate) fn flatten_ast_inlines(inlines: &[Node<Inline>]) -> String {
    let mut out = String::new();
    for node in inlines {
        match &node.value {
            Inline::Text(t) | Inline::Code(t) | Inline::Math(t) => out.push_str(t),
            Inline::Emph(inner)
            | Inline::Strong(inner)
            | Inline::Strike(inner)
            | Inline::Link {
                children: inner, ..
            } => {
                out.push_str(&flatten_ast_inlines(inner));
            }
            Inline::SoftBreak | Inline::HardBreak => out.push(' '),
            _ => {}
        }
    }
    out
}

fn collect_portal_targets(blocks: &[Node<Block>]) -> Vec<(String, Span)> {
    let mut targets = Vec::new();
    for b in blocks {
        if let Block::Directive(d) = &b.value
            && d.name == "portal"
            && let Some(arg) = &d.argument
        {
            let trimmed = arg.trim();
            if !trimmed.is_empty() {
                targets.push((trimmed.to_owned(), b.span));
            }
        }
    }
    targets
}

fn merge_adjacent_portal_grids(blocks: Vec<BlockIR>) -> Vec<BlockIR> {
    let mut out: Vec<BlockIR> = Vec::with_capacity(blocks.len());
    for blk in blocks {
        if let BlockKindIR::PortalGrid { cards } = blk.kind {
            if let Some(last) = out.last_mut()
                && let BlockKindIR::PortalGrid { cards: prev_cards } = &mut last.kind
            {
                prev_cards.extend(cards);
                continue;
            }
            out.push(BlockIR {
                id: blk.id,
                kind: BlockKindIR::PortalGrid { cards },
            });
        } else {
            out.push(blk);
        }
    }
    out
}

fn slugify(text: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = true;
    for ch in text.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() {
            out.push(lower);
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "section".to_owned()
    } else {
        out
    }
}

fn compute_json_hash<T: serde::Serialize>(val: &T) -> Result<Hash128, CompileError> {
    let bytes = serde_json::to_vec(val)?;
    Ok(hash128(&bytes))
}

fn count_diagnostics(diags: &[DiagnosticIR]) -> DiagnosticCountsIR {
    let mut counts = DiagnosticCountsIR::default();
    for d in diags {
        match d.severity {
            SeverityIR::Error => counts.error += 1,
            SeverityIR::Warning => counts.warning += 1,
            SeverityIR::Info => counts.info += 1,
            SeverityIR::Hint => counts.hint += 1,
        }
    }
    counts
}

fn summarize_port_drift(port: &PortIR) -> DriftSummaryIR {
    let mut sum = DriftSummaryIR::default();
    for b in &port.blocks {
        if let BlockKindIR::Anchor(a) = &b.kind {
            match a.drift.state {
                DriftStateIR::Fresh => sum.fresh += 1,
                DriftStateIR::Moved => sum.moved += 1,
                DriftStateIR::Changed => sum.changed += 1,
                DriftStateIR::Broken => sum.broken += 1,
            }
        }
    }
    sum
}

/// `:context:` upper bound (§6.5.2).
const MAX_ANCHOR_CONTEXT: u32 = 10;

struct EngineRenderCtx<'a> {
    port_id: &'a PortId,
    source_path: &'a RelPath,
    config: &'a MapConfig,
    map_files: &'a dyn scopic_source::MapFileSystem,
    source: &'a dyn SourceProvider,
    registry: &'a scopic_plugin_api::Registry,
    id_to_idx: &'a BTreeMap<PortId, usize>,
    alias_to_id: &'a BTreeMap<String, PortId>,
    title_map: &'a BTreeMap<PortId, String>,
    summary_map: &'a BTreeMap<PortId, Option<Vec<InlineIR>>>,
    canonical_children: &'a [PortId],
    ref_index: &'a ReferenceIndex,
    assets: &'a mut AssetTable,
    used_runtimes: BTreeSet<RuntimeKindIR>,
    pending_edges: Vec<(String, PendingEdge)>,
    footnotes: Vec<FootnoteIR>,
    /// Footnote label → display number, in order of first reference (§4.4 `FootnoteIR`).
    footnote_numbers: BTreeMap<String, u32>,
    footnote_defs: BTreeSet<String>,
    diagnostics: Vec<DiagnosticIR>,
    /// Baselines (§3.5).
    lock: Option<&'a LockFile>,
    /// Current resolutions of this Port's anchors, as lock entries.
    observed: Vec<LockAnchor>,
}

impl<'a> EngineRenderCtx<'a> {
    fn resolve_s1_anchor(
        &mut self,
        target: &AnchorTargetIR,
        name: &str,
        opts: &AnchorOpts,
        span: Span,
    ) -> AnchorIR {
        let key = format!("{}/{name}", self.port_id);
        match target {
            AnchorTargetIR::Symbol { .. } => {
                self.resolve_symbol_anchor(target, &key, name, opts, span)
            }
            AnchorTargetIR::File { .. } | AnchorTargetIR::Region { .. } => {
                self.resolve_lines_anchor(target, &key, name, opts, span)
            }
        }
    }

    /// The extractor for an anchor: the `:lang:` override if given, else by file.
    fn anchor_extractor(
        &self,
        file: &RelPath,
        opts: &AnchorOpts,
    ) -> Option<&'a dyn scopic_plugin_api::Extractor> {
        let registry = self.registry;
        match opts.lang.as_deref() {
            Some(lang) => registry.extractor_for_lang(lang),
            None => registry.extractor_for(file, &self.config.sources.languages),
        }
    }

    fn resolve_symbol_anchor(
        &mut self,
        target: &AnchorTargetIR,
        key: &str,
        name: &str,
        opts: &AnchorOpts,
        span: Span,
    ) -> AnchorIR {
        let AnchorTargetIR::Symbol { file, path } = target else {
            unreachable!("only symbol anchors resolve here");
        };
        let Ok(bytes) = self.source.read(file) else {
            self.push_anchor_error(
                "SCOP-A501",
                format!("target file `{file}` not found for anchor `{name}`"),
                span,
            );
            return broken_anchor(key.to_owned(), name, target.clone());
        };
        let Some(ext) = self.anchor_extractor(file, opts) else {
            self.push_anchor_error(
                "SCOP-A506",
                format!("no symbol extractor registered for `{file}`"),
                span,
            );
            return broken_anchor(key.to_owned(), name, target.clone());
        };

        let src_file = SourceFile {
            path: file.clone(),
            content_hash: hash128(&bytes),
            bytes,
        };
        let opts = NormalizeOpts {
            ignore_comments: self.config.drift.ignore_comments,
        };
        let Ok(file_syms) = ext.extract(&src_file, &opts) else {
            self.push_anchor_error(
                "SCOP-A501",
                format!("failed to parse `{file}` for anchor `{name}`"),
                span,
            );
            return broken_anchor(key.to_owned(), name, target.clone());
        };

        let Some(rec) = self.pick_symbol(&file_syms.symbols, ext, path, file, span) else {
            return broken_anchor(key.to_owned(), name, target.clone());
        };

        let lines = ext.highlight(&src_file, rec.lines);
        let sig_lines = rec
            .signature_end_line
            .saturating_sub(rec.lines.0)
            .saturating_add(1);

        let record = LockAnchor {
            key: key.to_owned(),
            target: target_string(target),
            kind: AnchorKind::Symbol,
            lang: Some(ext.id().to_owned()),
            file: file.clone(),
            path: Some(rec.qualified.clone()),
            body_hash: Some(rec.body_hash.clone()),
            normalizer: NORMALIZER_VERSION,
            lines: [rec.lines.0, rec.lines.1],
            region_hash: None,
            acked_rev: None,
        };
        let mut anchor = fresh_anchor(
            key.to_owned(),
            name,
            target.clone(),
            CodeSliceIR {
                file: file.clone(),
                lang: Some(ext.id().to_owned()),
                start_line: rec.lines.0,
                end_line: rec.lines.1,
                symbol_kind: Some(rec.kind),
                qualified_path: Some(rec.qualified.clone()),
                signature_lines: Some(sig_lines),
                lines,
                emphasize: Vec::new(),
                stale: false,
            },
        );
        self.apply_baseline(&mut anchor, record, span);
        anchor
    }

    /// Compare a resolved anchor with `scop.lock` (§7.4): unbaselined → `SCOP-A504`
    /// (severity per `[drift].unbaselined`), different hash → Changed + `SCOP-A502`.
    fn apply_baseline(&mut self, anchor: &mut AnchorIR, record: LockAnchor, span: Span) {
        let lock = self.lock;
        let base = lock.and_then(|l| l.anchors.get(&record.key));
        match compare_with_baseline(&record, base) {
            Baseline::Unbaselined => {
                let severity = match self.config.drift.unbaselined.as_str() {
                    "ignore" => None,
                    "error" => Some(SeverityIR::Error),
                    _ => Some(SeverityIR::Warning),
                };
                if let Some(severity) = severity {
                    self.push_anchor_diag(
                        "SCOP-A504",
                        severity,
                        format!("anchor `{}` has no baseline in scop.lock", record.key),
                        span,
                        Some("run `scopic check --baseline` and commit scop.lock"),
                        Vec::new(),
                    );
                }
            }
            Baseline::Fresh => anchor.drift.baselined = true,
            Baseline::Changed => {
                anchor.drift.baselined = true;
                anchor.drift.state = DriftStateIR::Changed;
                let related = vec![SourceSpanIR {
                    file: record.file.clone(),
                    origin: SpanOriginIR::Target,
                    line: record.lines[0],
                    col: 1,
                    end_line: record.lines[1],
                    end_col: 1,
                }];
                self.push_anchor_diag(
                    "SCOP-A502",
                    SeverityIR::Warning,
                    format!(
                        "anchor `{}` changed since it was acknowledged (`{}`)",
                        record.key, record.target
                    ),
                    span,
                    Some(
                        "review the code and the prose, then run `scopic check --ack <anchor-key>`",
                    ),
                    related,
                );
            }
        }
        self.observed.push(record);
    }

    /// Match an anchor path in one file's symbols, reporting A501/A505/A512 (§7.3).
    fn pick_symbol<'s>(
        &mut self,
        symbols: &'s [scopic_plugin_api::SymbolRecord],
        ext: &dyn scopic_plugin_api::Extractor,
        path: &str,
        file: &RelPath,
        span: Span,
    ) -> Option<&'s scopic_plugin_api::SymbolRecord> {
        let (base, ordinal) = split_ordinal(path);
        let segments = ext.split_path(base);
        match match_symbol(symbols, &segments, ext.case_sensitive(), ordinal) {
            SymbolMatch::Unique(rec) => Some(rec),
            SymbolMatch::Positional(rec) => {
                self.push_anchor_diag(
                    "SCOP-A512",
                    SeverityIR::Hint,
                    format!("anchor `{path}` picks a match by position (`~N`)"),
                    span,
                    Some("positional anchors are fragile: reordering the code changes the target"),
                    Vec::new(),
                );
                Some(rec)
            }
            SymbolMatch::Ambiguous(candidates) => {
                let list: Vec<String> = candidates
                    .iter()
                    .map(|c| format!("{file}:{} {}", c.lines.0, c.qualified))
                    .collect();
                let related = candidates
                    .iter()
                    .map(|c| SourceSpanIR {
                        file: file.clone(),
                        origin: SpanOriginIR::Target,
                        line: c.lines.0,
                        col: 1,
                        end_line: c.lines.1,
                        end_col: 1,
                    })
                    .collect();
                self.push_anchor_diag(
                    "SCOP-A505",
                    SeverityIR::Error,
                    format!("anchor `{path}` is ambiguous: {}", list.join("; ")),
                    span,
                    Some("qualify the path further, or pick one with `~N` (1-based, source order)"),
                    related,
                );
                None
            }
            SymbolMatch::OrdinalOutOfRange {
                ordinal,
                candidates,
            } => {
                self.push_anchor_error(
                    "SCOP-A501",
                    format!("`{path}`: `~{ordinal}` but only {candidates} match(es) in `{file}`"),
                    span,
                );
                None
            }
            SymbolMatch::NotFound => {
                self.push_anchor_error(
                    "SCOP-A501",
                    format!("symbol `{path}` not found in `{file}`"),
                    span,
                );
                None
            }
        }
    }

    /// File and region anchors (§6.5.2): whole file, or `L<start>-L<end>` plus
    /// `:context:` lines, highlighted through the file's (or `:lang:`) extractor.
    fn resolve_lines_anchor(
        &mut self,
        target: &AnchorTargetIR,
        key: &str,
        name: &str,
        opts: &AnchorOpts,
        span: Span,
    ) -> AnchorIR {
        let (file, region) = match target {
            AnchorTargetIR::File { file } => (file, None),
            AnchorTargetIR::Region { file, start, end } => (file, Some((*start, *end))),
            AnchorTargetIR::Symbol { .. } => unreachable!("symbol anchors resolve elsewhere"),
        };
        let Ok(bytes) = self.source.read(file) else {
            self.push_anchor_error("SCOP-A501", format!("target file `{file}` not found"), span);
            return broken_anchor(key.to_owned(), name, target.clone());
        };
        let text = String::from_utf8_lossy(&bytes);
        let total = u32::try_from(text.lines().count()).unwrap_or(u32::MAX);
        let (start_line, end_line) = match region {
            None => (1, total.max(1)),
            Some((start, end)) => {
                if start == 0 || end < start || end > total {
                    self.push_anchor_error(
                        "SCOP-A509",
                        format!(
                            "region `L{start}-L{end}` of anchor `{name}` is outside `{file}` \
                             ({total} lines)"
                        ),
                        span,
                    );
                    return broken_anchor(key.to_owned(), name, target.clone());
                }
                let context = opts.context.min(MAX_ANCHOR_CONTEXT);
                (
                    start.saturating_sub(context).max(1),
                    end.saturating_add(context).min(total),
                )
            }
        };
        let ext = self.anchor_extractor(file, opts);
        let all = match ext {
            Some(ext) => ext.highlight_text(&text),
            None => scopic_plugin_api::plain_lines(&text),
        };
        let lines: Vec<HlLineIR> = all
            .into_iter()
            .skip(start_line.saturating_sub(1) as usize)
            .take(end_line.saturating_sub(start_line) as usize + 1)
            .collect();
        let lang = ext.map(|e| e.id().to_owned()).or_else(|| opts.lang.clone());
        let (base_start, base_end) = region.unwrap_or((1, total.max(1)));
        let region_text: Vec<&str> = text
            .lines()
            .skip(base_start.saturating_sub(1) as usize)
            .take(base_end.saturating_sub(base_start) as usize + 1)
            .collect();
        let record = LockAnchor {
            key: key.to_owned(),
            target: target_string(target),
            kind: if region.is_some() {
                AnchorKind::Region
            } else {
                AnchorKind::File
            },
            lang: lang.clone(),
            file: file.clone(),
            path: None,
            body_hash: None,
            normalizer: NORMALIZER_VERSION,
            lines: [base_start, base_end],
            region_hash: Some(region_hash(&region_text.join("\n"))),
            acked_rev: None,
        };

        let mut anchor = fresh_anchor(
            key.to_owned(),
            name,
            target.clone(),
            CodeSliceIR {
                file: file.clone(),
                lang,
                start_line,
                end_line,
                symbol_kind: None,
                qualified_path: None,
                signature_lines: None,
                lines,
                emphasize: Vec::new(),
                stale: false,
            },
        );
        self.apply_baseline(&mut anchor, record, span);
        anchor
    }

    /// Record a `SCOP-P107` warning for a link whose scheme is not allowed (§14.4)
    /// and return its index into this Port's diagnostics.
    fn push_disallowed_link(&mut self, href: &str, span: Span) -> u32 {
        let idx = u32::try_from(self.diagnostics.len()).unwrap_or(u32::MAX);
        self.diagnostics.push(DiagnosticIR {
            code: "SCOP-P107".to_owned(),
            severity: SeverityIR::Warning,
            message: format!("link target `{href}` is not allowed; rendered as plain text"),
            port: Some(self.port_id.clone()),
            block: None,
            span: Some(SourceSpanIR {
                file: self.source_path.clone(),
                origin: SpanOriginIR::Map,
                line: span.line,
                col: span.col,
                end_line: span.end_line,
                end_col: span.end_col,
            }),
            help: Some(
                "only http(s)://, mailto: and #fragment links are allowed; use {port} for Port links"
                    .to_owned(),
            ),
            related: Vec::new(),
        });
        idx
    }

    fn push_anchor_error(&mut self, code: &str, message: String, span: Span) {
        self.push_anchor_diag(code, SeverityIR::Error, message, span, None, Vec::new());
    }

    fn push_anchor_diag(
        &mut self,
        code: &str,
        severity: SeverityIR,
        message: String,
        span: Span,
        help: Option<&str>,
        related: Vec<SourceSpanIR>,
    ) {
        self.diagnostics.push(DiagnosticIR {
            code: code.to_owned(),
            severity,
            message,
            port: Some(self.port_id.clone()),
            block: None,
            span: Some(SourceSpanIR {
                file: self.source_path.clone(),
                origin: SpanOriginIR::Map,
                line: span.line,
                col: span.col,
                end_line: span.end_line,
                end_col: span.end_col,
            }),
            help: help.map(str::to_owned),
            related,
        });
    }
}

/// Assign footnote numbers: referenced labels in order of first reference, then
/// unreferenced definitions in document order. Returns `(label → n, defined labels)`.
fn number_footnotes(blocks: &[Node<Block>]) -> (BTreeMap<String, u32>, BTreeSet<String>) {
    fn walk_inlines(inl: &[Node<Inline>], refs: &mut Vec<String>) {
        for n in inl {
            match &n.value {
                Inline::FootnoteRef(l) => refs.push(l.clone()),
                Inline::Emph(c) | Inline::Strong(c) | Inline::Strike(c) => walk_inlines(c, refs),
                Inline::Link { children, .. } => walk_inlines(children, refs),
                _ => {}
            }
        }
    }
    fn walk(blocks: &[Node<Block>], refs: &mut Vec<String>, defs: &mut Vec<String>) {
        for b in blocks {
            match &b.value {
                Block::Heading { inlines, .. } | Block::Paragraph(inlines) => {
                    walk_inlines(inlines, refs);
                }
                Block::List { items, .. } => {
                    for it in items {
                        walk(it, refs, defs);
                    }
                }
                Block::Table { head, rows, .. } => {
                    for c in head.iter().chain(rows.iter().flatten()) {
                        walk_inlines(c, refs);
                    }
                }
                Block::BlockQuote(ch) => walk(ch, refs, defs),
                Block::Directive(d) => {
                    if let scopic_myst::DirectiveBody::Parsed(ch) = &d.body {
                        walk(ch, refs, defs);
                    }
                }
                Block::FootnoteDef { label, blocks } => {
                    defs.push(label.clone());
                    walk(blocks, refs, defs);
                }
                _ => {}
            }
        }
    }
    let (mut refs, mut defs) = (Vec::new(), Vec::new());
    walk(blocks, &mut refs, &mut defs);
    let defined: BTreeSet<String> = defs.iter().cloned().collect();
    let mut numbers = BTreeMap::new();
    // Undefined references (`SCOP-R402`) take no number, so visible numbering has no gaps.
    for label in refs
        .into_iter()
        .filter(|l| defined.contains(l))
        .chain(defs.iter().cloned())
    {
        let next = u32::try_from(numbers.len() + 1).unwrap_or(u32::MAX);
        numbers.entry(label).or_insert(next);
    }
    (numbers, defined)
}

/// End (exclusive) of the inline HTML run starting at `start`: an opening tag plus
/// everything up to its matching close. Stray, void or self-closing tags stand alone.
fn html_run_end(inlines: &[Node<Inline>], start: usize) -> usize {
    let mut depth: i32 = 0;
    for (i, n) in inlines.iter().enumerate().skip(start) {
        if let Inline::Html(raw) = &n.value {
            depth += html_tag_depth_delta(raw);
        }
        if depth <= 0 {
            return i + 1;
        }
    }
    inlines.len()
}

fn html_tag_depth_delta(raw: &str) -> i32 {
    const VOID: &[&str] = &[
        "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source",
        "track", "wbr",
    ];
    let t = raw.trim();
    if t.starts_with("<!--") || t.ends_with("/>") {
        return 0;
    }
    if t.starts_with("</") {
        return -1;
    }
    let name = t
        .trim_start_matches('<')
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase();
    i32::from(!name.is_empty() && !VOID.contains(&name.as_str()))
}

/// Re-serialise an inline run to HTML so it can be sanitised as one fragment.
/// Markdown inside the run keeps its basic formatting; other constructs become text.
fn serialize_inline_run(nodes: &[Node<Inline>]) -> String {
    fn esc(t: &str) -> String {
        t.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }
    let mut out = String::new();
    for n in nodes {
        match &n.value {
            Inline::Html(raw) => out.push_str(raw),
            Inline::Text(t) => out.push_str(&esc(t)),
            Inline::Code(c) => {
                out.push_str("<code>");
                out.push_str(&esc(c));
                out.push_str("</code>");
            }
            Inline::Emph(c) => {
                out.push_str("<em>");
                out.push_str(&serialize_inline_run(c));
                out.push_str("</em>");
            }
            Inline::Strong(c) => {
                out.push_str("<strong>");
                out.push_str(&serialize_inline_run(c));
                out.push_str("</strong>");
            }
            Inline::Strike(c) => {
                out.push_str("<del>");
                out.push_str(&serialize_inline_run(c));
                out.push_str("</del>");
            }
            Inline::SoftBreak => out.push('\n'),
            Inline::HardBreak => out.push_str("<br>"),
            _ => out.push_str(&esc(&flatten_ast_inlines(std::slice::from_ref(n)))),
        }
    }
    out
}

/// True if sanitising dropped an element or attribute (`SCOP-P106`), as opposed to
/// merely re-serialising the same markup (quoting, explicit closing tags).
fn removed_markup(raw: &str, sanitized: &str) -> bool {
    let after = markup_names(sanitized);
    markup_names(raw).iter().any(|name| !after.contains(name))
}

/// Element (`<name`) and attribute (`@name`) names that occur in an HTML fragment.
fn markup_names(html: &str) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let mut rest = html;
    while let Some(lt) = rest.find('<') {
        rest = &rest[lt + 1..];
        let Some(gt) = rest.find('>') else { break };
        let tag = rest[..gt].trim_start_matches('/');
        rest = &rest[gt + 1..];
        if tag.starts_with('!') {
            continue;
        }
        let mut parts = tag.split(|c: char| c.is_whitespace() || c == '/');
        if let Some(el) = parts.next().filter(|n| !n.is_empty()) {
            names.insert(format!("<{}", el.to_ascii_lowercase()));
        }
        for attr in parts {
            let key = attr.split('=').next().unwrap_or("").trim();
            if !key.is_empty()
                && key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == ':')
            {
                names.insert(format!("@{}", key.to_ascii_lowercase()));
            }
        }
    }
    names
}

/// MyST directives outside the declared subset (§6.3): warn + raw fallback, not an error.
const UNSUPPORTED_MYST_DIRECTIVES: &[(&str, &str)] = &[
    (
        "include",
        "inline the content, or split it into its own Port",
    ),
    ("literalinclude", "use `{anchor}` to show live code"),
    ("code-cell", "notebook cells are planned for v1.x"),
    ("glue", "notebook outputs are planned for v1.x"),
    (
        "toctree",
        "navigation in ScOpic comes from `{portal}` cards",
    ),
    ("list-table", "use a Markdown pipe table"),
    ("csv-table", "use a Markdown pipe table"),
    ("dropdown", "use an admonition such as `{note}`"),
    ("tab-set", "not supported in v0.x"),
    ("tab-item", "not supported in v0.x"),
    ("card", "use `{portal}` for navigation cards"),
    ("grid", "layout is computed (D-08)"),
    ("margin", "not supported in v0.x"),
    ("sidebar", "not supported in v0.x"),
    ("epigraph", "use a block quote"),
    (
        "raw",
        "raw HTML is sanitised; see `[content].allow_raw_html`",
    ),
];

/// Link allowlist (§14.4, S-3): only `http://`, `https://`, `mailto:` and in-page
/// `#` fragments (including `#/<port>` routes). Everything else — `javascript:`,
/// `data:`, `vbscript:`, relative file paths — is rejected.
#[must_use]
pub fn is_allowed_link_href(href: &str) -> bool {
    let h = href.trim();
    if h.is_empty() || h.chars().any(char::is_control) {
        return false;
    }
    let lower = h.to_ascii_lowercase();
    lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("mailto:")
        || h.starts_with('#')
}

#[allow(clippy::too_many_arguments)]
fn identity_diag(
    code: &str,
    severity: SeverityIR,
    message: String,
    port: &PortId,
    file: &RelPath,
    span: Span,
    help: Option<&str>,
) -> DiagnosticIR {
    DiagnosticIR {
        code: code.to_owned(),
        severity,
        message,
        port: Some(port.clone()),
        block: None,
        span: Some(map_span(file, span)),
        help: help.map(str::to_owned),
        related: Vec::new(),
    }
}

/// Convert a map-file [`Span`] into an IR source span (G-5: every diagnostic gets a location).
fn map_span(file: &RelPath, span: Span) -> SourceSpanIR {
    SourceSpanIR {
        file: file.clone(),
        origin: SpanOriginIR::Map,
        line: span.line.max(1),
        col: span.col.max(1),
        end_line: span.end_line.max(1),
        end_col: span.end_col.max(1),
    }
}

/// The `{anchor}` argument in canonical form (lock `target`).
fn target_string(target: &AnchorTargetIR) -> String {
    match target {
        AnchorTargetIR::Symbol { file, path } => format!("{file}#{path}"),
        AnchorTargetIR::Region { file, start, end } => format!("{file}:L{start}-L{end}"),
        AnchorTargetIR::File { file } => file.clone(),
    }
}

fn fresh_anchor(key: String, name: &str, target: AnchorTargetIR, slice: CodeSliceIR) -> AnchorIR {
    AnchorIR {
        key,
        name: name.to_owned(),
        target,
        caption: None,
        implements: Vec::new(),
        collapse: CollapseIR::Full,
        slice: Some(slice),
        drift: DriftIR {
            state: DriftStateIR::Fresh,
            baselined: false,
            relocated_to: None,
            candidates: Vec::new(),
        },
    }
}

fn broken_anchor(key: String, name: &str, target: AnchorTargetIR) -> AnchorIR {
    AnchorIR {
        key,
        name: name.to_owned(),
        target,
        caption: None,
        implements: Vec::new(),
        collapse: CollapseIR::Full,
        slice: None,
        drift: DriftIR {
            state: DriftStateIR::Broken,
            baselined: false,
            relocated_to: None,
            candidates: Vec::new(),
        },
    }
}

impl RenderCtx for EngineRenderCtx<'_> {
    fn port_id(&self) -> &PortId {
        self.port_id
    }

    fn config(&self) -> &MapConfig {
        self.config
    }

    fn resolve_path(&self, raw: &str) -> Result<ResolvedPath, String> {
        let trimmed = raw.trim();
        if trimmed.starts_with("./") || trimmed.starts_with("../") {
            let parent_dir = Path::new(self.source_path)
                .parent()
                .and_then(|p| p.to_str())
                .unwrap_or("");
            let combined = if parent_dir.is_empty() {
                trimmed.to_owned()
            } else {
                format!("{parent_dir}/{trimmed}")
            };
            let norm = normalize_rel_path(&combined).map_err(|e| e.to_string())?;
            Ok(ResolvedPath {
                base: PathBase::MapDir,
                path: norm,
            })
        } else {
            let norm = normalize_rel_path(trimmed).map_err(|e| e.to_string())?;
            Ok(ResolvedPath {
                base: PathBase::TargetRoot,
                path: norm,
            })
        }
    }

    fn read_file(&self, path: &ResolvedPath) -> Result<Arc<[u8]>, String> {
        match path.base {
            PathBase::MapDir => self.map_files.read(&path.path).map_err(|e| e.to_string()),
            PathBase::TargetRoot => self.source.read(&path.path).map_err(|e| e.to_string()),
        }
    }

    fn add_asset(&mut self, bytes: Arc<[u8]>, mime: &str, ext: &str) -> AssetRefIR {
        self.assets.insert(bytes, mime, ext)
    }

    fn require_runtime(&mut self, kind: RuntimeKindIR) {
        self.used_runtimes.insert(kind);
    }

    fn resolve_port(&self, id_or_alias: &str) -> Option<PortId> {
        resolve_target_id(id_or_alias, self.id_to_idx, self.alias_to_id)
    }

    fn port_title(&self, id: &PortId) -> Option<String> {
        self.title_map.get(id).cloned()
    }

    fn port_summary(&self, id: &PortId) -> Option<Vec<InlineIR>> {
        self.summary_map.get(id).cloned().flatten()
    }

    fn is_canonical_child(&self, child: &PortId) -> bool {
        self.canonical_children.contains(child)
    }

    fn resolve_label(&self, label: &str) -> Option<LabelRefIR> {
        self.ref_index.to_label_ref(label)
    }

    fn label_display_text(&self, label: &str) -> Option<String> {
        self.ref_index.display_text(label)
    }

    fn claim_label_number(&mut self, label: Option<&str>) -> Option<String> {
        label.and_then(|l| {
            self.ref_index
                .labels
                .get(l)
                .and_then(|ir| ir.number.clone())
        })
    }

    fn implementations_for(&self, label: &str) -> Vec<AnchorRefIR> {
        self.ref_index
            .implementations
            .get(label)
            .cloned()
            .unwrap_or_default()
    }

    fn resolve_symbol(&self, raw_target: &str) -> (Option<SymbolLocIR>, Option<AnchorRefIR>) {
        let Some((file_part, sym_part)) = raw_target.split_once('#') else {
            return (None, None);
        };
        let Ok(norm_file) = normalize_rel_path(file_part) else {
            return (None, None);
        };
        let Ok(bytes) = self.source.read(&norm_file) else {
            return (None, None);
        };
        let Some(ext) = self
            .registry
            .extractor_for(&norm_file, &self.config.sources.languages)
        else {
            return (None, None);
        };
        let src_file = SourceFile {
            path: norm_file.clone(),
            content_hash: hash128(&bytes),
            bytes,
        };
        let opts = NormalizeOpts {
            ignore_comments: self.config.drift.ignore_comments,
        };
        let Ok(file_syms) = ext.extract(&src_file, &opts) else {
            return (None, None);
        };
        let (base, ordinal) = split_ordinal(sym_part);
        let matched = match match_symbol(
            &file_syms.symbols,
            &ext.split_path(base),
            ext.case_sensitive(),
            ordinal,
        ) {
            SymbolMatch::Unique(rec) | SymbolMatch::Positional(rec) => Some(rec),
            _ => None,
        };
        let loc = matched.map(|rec| SymbolLocIR {
            file: norm_file,
            path: rec.qualified.clone(),
            start_line: rec.lines.0,
        });
        (loc, None)
    }

    fn resolve_anchor(
        &mut self,
        target: &AnchorTargetIR,
        name: &str,
        opts: &AnchorOpts,
        span: Span,
    ) -> AnchorIR {
        self.resolve_s1_anchor(target, name, opts, span)
    }

    fn highlight_code(&self, lang: Option<&str>, code: &str) -> Vec<HlLineIR> {
        match lang.and_then(|l| self.registry.extractor_for_lang(l)) {
            Some(ext) => ext.highlight_text(code),
            None => scopic_plugin_api::plain_lines(code),
        }
    }

    fn register_edge(&mut self, edge: PendingEdge) {
        self.pending_edges.push((String::new(), edge));
    }

    // TODO(engine step): split; allowed only to unblock CI.
    #[allow(clippy::too_many_lines)]
    fn compile_blocks(&mut self, blocks: &[Node<Block>]) -> Vec<BlockIR> {
        let mut out = Vec::with_capacity(blocks.len());
        let mut seen_ids: BTreeMap<String, usize> = BTreeMap::new();
        let mut seen_slugs: BTreeMap<String, usize> = BTreeMap::new();

        for node in blocks {
            let seed = node.value.content_key();
            let base_id = make_block_id("blk", &seed, 1);
            let occ = seen_ids.entry(base_id).or_insert(0);
            *occ += 1;
            let id = make_block_id("blk", &seed, *occ);

            let edge_start = self.pending_edges.len();

            let kind = match &node.value {
                Block::Heading {
                    level,
                    inlines,
                    target,
                } => {
                    let plain = flatten_ast_inlines(inlines);
                    let base_slug = slugify(&plain);
                    let count = seen_slugs.entry(base_slug.clone()).or_insert(0);
                    let slug = if *count == 0 {
                        base_slug
                    } else {
                        format!("{base_slug}-{count}")
                    };
                    *count += 1;
                    BlockKindIR::Heading {
                        level: *level,
                        slug,
                        inlines: self.compile_inlines(inlines),
                        label: target.clone(),
                    }
                }
                Block::Paragraph(inlines) => BlockKindIR::Paragraph {
                    inlines: self.compile_inlines(inlines),
                },
                Block::List {
                    ordered,
                    start,
                    items,
                } => BlockKindIR::List {
                    ordered: *ordered,
                    start: *start,
                    items: items.iter().map(|it| self.compile_blocks(it)).collect(),
                },
                Block::Table { align, head, rows } => BlockKindIR::Table {
                    align: align.iter().copied().map(map_align_ir).collect(),
                    head: head.iter().map(|c| self.compile_inlines(c)).collect(),
                    rows: rows
                        .iter()
                        .map(|r| r.iter().map(|c| self.compile_inlines(c)).collect())
                        .collect(),
                },
                Block::BlockQuote(children) => BlockKindIR::BlockQuote {
                    children: self.compile_blocks(children),
                },
                Block::ThematicBreak => BlockKindIR::ThematicBreak,
                Block::Code { lang, text } => BlockKindIR::Code {
                    lang: lang.clone(),
                    lines: self.highlight_code(lang.as_deref(), text),
                    emphasize: Vec::new(),
                    caption: None,
                    outputs: Vec::new(),
                },
                Block::Math { tex, label } => {
                    self.used_runtimes.insert(RuntimeKindIR::Katex);
                    let number = self.claim_label_number(label.as_deref());
                    let implemented_by = if let Some(l) = label.as_deref() {
                        self.implementations_for(l)
                    } else {
                        Vec::new()
                    };
                    BlockKindIR::Math {
                        tex: tex.clone(),
                        label: label.clone(),
                        number,
                        implemented_by,
                        terms: Vec::new(),
                    }
                }
                Block::Directive(dir) => self.compile_directive_block(dir, node.span),
                Block::Html(raw) => BlockKindIR::Html {
                    sanitized: self.sanitize_html(raw, node.span),
                },
                Block::FootnoteDef {
                    label,
                    blocks: fn_blks,
                } => {
                    let n = self.footnote_numbers.get(label).copied().unwrap_or(0);
                    let compiled = self.compile_blocks(fn_blks);
                    self.footnotes.push(FootnoteIR {
                        n,
                        blocks: compiled,
                    });
                    continue;
                }
            };

            for (bid, _) in &mut self.pending_edges[edge_start..] {
                bid.clone_from(&id);
            }

            out.push(BlockIR { id, kind });
        }
        out
    }

    fn compile_inlines(&mut self, inlines: &[Node<Inline>]) -> Vec<InlineIR> {
        let mut out = Vec::with_capacity(inlines.len());
        let mut i = 0;
        while i < inlines.len() {
            if matches!(inlines[i].value, Inline::Html(_)) {
                // Sanitise an inline element together with its content and closing tag;
                // tag-by-tag sanitising would drop or auto-close them (§6.7).
                let end = html_run_end(inlines, i);
                let html = serialize_inline_run(&inlines[i..end]);
                let sanitized = self.sanitize_html(&html, inlines[i].span);
                out.push(InlineIR::Html { sanitized });
                i = end;
                continue;
            }
            out.push(self.compile_inline(&inlines[i]));
            i += 1;
        }
        out
    }

    fn sanitize_html(&mut self, raw: &str, span: Span) -> String {
        let sanitized = if self.config.content.allow_raw_html {
            let mut builder = ammonia::Builder::default();
            builder.add_tags(&[
                "div",
                "span",
                "section",
                "article",
                "header",
                "footer",
                "figure",
                "figcaption",
                "details",
                "summary",
                "svg",
                "path",
                "g",
                "circle",
                "rect",
                "line",
                "text",
            ]);
            builder.add_generic_attributes(&["class", "id", "style", "role", "aria-label"]);
            builder.clean(raw).to_string()
        } else {
            ammonia::clean(raw)
        };
        if removed_markup(raw, &sanitized) {
            self.diagnostics.push(DiagnosticIR {
                code: "SCOP-P106".to_owned(),
                severity: SeverityIR::Info,
                message: "raw HTML sanitized".to_owned(),
                port: Some(self.port_id.clone()),
                block: None,
                span: Some(SourceSpanIR {
                    file: self.source_path.clone(),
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
        sanitized
    }

    fn diag(&mut self, diagnostic: DiagnosticIR) -> u32 {
        let idx = u32::try_from(self.diagnostics.len()).unwrap_or(u32::MAX);
        self.diagnostics.push(diagnostic);
        idx
    }

    fn source_path(&self) -> &RelPath {
        self.source_path
    }
}

const fn map_align_ir(a: Align) -> AlignIR {
    match a {
        Align::None => AlignIR::None,
        Align::Left => AlignIR::Left,
        Align::Center => AlignIR::Center,
        Align::Right => AlignIR::Right,
    }
}

impl EngineRenderCtx<'_> {
    fn compile_inline(&mut self, n: &Node<Inline>) -> InlineIR {
        match &n.value {
            Inline::Text(t) => InlineIR::Text { text: t.clone() },
            Inline::Emph(inner) => InlineIR::Emph {
                children: self.compile_inlines(inner),
            },
            Inline::Strong(inner) => InlineIR::Strong {
                children: self.compile_inlines(inner),
            },
            Inline::Strike(inner) => InlineIR::Strike {
                children: self.compile_inlines(inner),
            },
            Inline::Code(c) => InlineIR::Code { text: c.clone() },
            Inline::Math(tex) => {
                self.used_runtimes.insert(RuntimeKindIR::Katex);
                InlineIR::Math { tex: tex.clone() }
            }
            Inline::Link {
                href,
                title,
                children,
            } => {
                if is_allowed_link_href(href) {
                    InlineIR::Link {
                        href: href.trim().to_owned(),
                        title: title.clone(),
                        children: self.compile_inlines(children),
                    }
                } else {
                    let diagnostic = self.push_disallowed_link(href, n.span);
                    InlineIR::Unresolved {
                        text: flatten_ast_inlines(children),
                        diagnostic,
                    }
                }
            }
            Inline::Image { src, alt } => {
                if let Ok(resolved) = self.resolve_path(src)
                    && let Ok(bytes) = self.read_file(&resolved)
                {
                    let ext = Path::new(&resolved.path)
                        .extension()
                        .and_then(|e| e.to_str())
                        .map_or_else(|| "bin".to_owned(), str::to_ascii_lowercase);
                    let asset = self.add_asset(bytes, "application/octet-stream", &ext);
                    InlineIR::Image {
                        asset,
                        alt: alt.clone(),
                    }
                } else {
                    InlineIR::Text { text: alt.clone() }
                }
            }
            Inline::Role { name, content } => self.compile_role(name, content, n.span),
            Inline::Cite { keys, bracketed } => InlineIR::Cite {
                rendered: format!("[{}]", keys.join(", ")),
                keys: keys.clone(),
                mode: if *bracketed {
                    scopic_ir::CiteModeIR::Parenthetical
                } else {
                    scopic_ir::CiteModeIR::Narrative
                },
            },
            Inline::FootnoteRef(label) => self.compile_footnote_ref(label, n.span),
            Inline::SoftBreak => InlineIR::SoftBreak,
            Inline::HardBreak => InlineIR::HardBreak,
            Inline::Html(raw) => InlineIR::Html {
                sanitized: self.sanitize_html(raw, n.span),
            },
        }
    }

    /// `[^label]` → the number assigned by first reference (see `number_footnotes`).
    fn compile_footnote_ref(&mut self, label: &str, span: Span) -> InlineIR {
        if self.footnote_defs.contains(label)
            && let Some(&n) = self.footnote_numbers.get(label)
        {
            return InlineIR::FootnoteRef { n };
        }
        let diagnostic = self.report(
            "SCOP-R402",
            SeverityIR::Error,
            format!("footnote `[^{label}]` has no definition"),
            span,
            Some("add a matching `[^label]: text` definition in this Port"),
        );
        InlineIR::Unresolved {
            text: format!("[^{label}]"),
            diagnostic,
        }
    }

    /// Compile an inline role; unknown roles are `SCOP-P105` (§6.3) and fall back to code.
    fn compile_role(&mut self, name: &str, content: &str, span: Span) -> InlineIR {
        if let Some(role_ren) = self.registry.role(name) {
            match role_ren.compile(self, content, span) {
                Ok(ir) => ir,
                Err(err) => {
                    let diagnostic =
                        self.report(err.code(), SeverityIR::Error, err.to_string(), span, None);
                    InlineIR::Unresolved {
                        text: content.to_owned(),
                        diagnostic,
                    }
                }
            }
        } else {
            self.report(
                "SCOP-P105",
                SeverityIR::Warning,
                format!("role `{{{name}}}` is not supported; shown as code"),
                span,
                Some("supported roles: eq, ref, port, sym, math, sub, sup"),
            );
            InlineIR::Code {
                text: content.to_owned(),
            }
        }
    }

    /// Record a diagnostic on this Port at `span` and return its index.
    fn report(
        &mut self,
        code: &str,
        severity: SeverityIR,
        message: String,
        span: Span,
        help: Option<&str>,
    ) -> u32 {
        let idx = u32::try_from(self.diagnostics.len()).unwrap_or(u32::MAX);
        self.diagnostics.push(DiagnosticIR {
            code: code.to_owned(),
            severity,
            message,
            port: Some(self.port_id.clone()),
            block: None,
            span: Some(map_span(self.source_path, span)),
            help: help.map(str::to_owned),
            related: Vec::new(),
        });
        idx
    }

    fn compile_directive_block(
        &mut self,
        dir: &scopic_myst::DirectiveNode,
        span: Span,
    ) -> BlockKindIR {
        let Some(renderer) = self.registry.renderer(&dir.name) else {
            return self.compile_unknown_directive(dir, span);
        };

        // §6.4: unknown options are reported once and never reach the renderer.
        let filtered;
        let node = if let Some(known) = renderer.known_options() {
            let (keep, unknown): (Vec<_>, Vec<_>) = dir
                .options
                .iter()
                .cloned()
                .partition(|(k, _, _)| known.contains(&k.as_str()));
            for (k, _, opt_span) in &unknown {
                self.report(
                    "SCOP-P103",
                    SeverityIR::Warning,
                    format!("unknown option `:{k}:` for `{{{}}}`; ignored", dir.name),
                    *opt_span,
                    Some(&format!("valid options: {}", known.join(", "))),
                );
            }
            filtered = scopic_myst::DirectiveNode {
                options: keep,
                ..dir.clone()
            };
            &filtered
        } else {
            dir
        };

        match renderer.compile(self, node, span) {
            Ok(kind) => kind,
            Err(err) => {
                let diagnostic =
                    self.report(err.code(), SeverityIR::Error, err.to_string(), span, None);
                BlockKindIR::Error { diagnostic }
            }
        }
    }

    /// `SCOP-P105` (MyST construct outside the declared subset → raw fallback) or
    /// `SCOP-P102` (not a known MyST directive at all → error placeholder), §6.3.
    fn compile_unknown_directive(
        &mut self,
        dir: &scopic_myst::DirectiveNode,
        span: Span,
    ) -> BlockKindIR {
        if let Some((_, help)) = UNSUPPORTED_MYST_DIRECTIVES
            .iter()
            .find(|(name, _)| *name == dir.name)
        {
            self.report(
                "SCOP-P105",
                SeverityIR::Warning,
                format!(
                    "MyST directive `{{{}}}` is not in ScOpic's supported subset; shown as raw text",
                    dir.name
                ),
                span,
                Some(help),
            );
            let raw = match &dir.body {
                scopic_myst::DirectiveBody::Raw(text) => text.as_str(),
                _ => "",
            };
            return BlockKindIR::Code {
                lang: None,
                lines: raw
                    .lines()
                    .map(|l| HlLineIR(vec![(0, l.to_owned())]))
                    .collect(),
                emphasize: Vec::new(),
                caption: None,
                outputs: Vec::new(),
            };
        }
        let diagnostic = self.report(
            "SCOP-P102",
            SeverityIR::Error,
            format!("unknown directive `{{{}}}`", dir.name),
            span,
            None,
        );
        BlockKindIR::Error { diagnostic }
    }
}
