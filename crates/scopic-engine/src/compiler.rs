use crate::error::CompileError;
use crate::{CompileInputs, CompileOutput};
use rayon::prelude::*;
use scopic_config::{MapConfig, PortFrontmatter, derive_implicit_id, is_valid_port_id};
use scopic_ir::{
    AnchorIR, AnchorTargetIR, BlockIR, BlockKindIR, CodeSliceIR, CollapseIR, DiagnosticCountsIR,
    DiagnosticIR, DriftIR, DriftStateIR, DriftSummaryIR, EmphasisIR, GeneratorIR, Hash128,
    HlLineIR, IR_VERSION, InlineIR, MapIR, MapMetaIR, PortIR, PortId, PortSummaryIR, PortalIR,
    PortalKindIR, RelPath, SeverityIR, SourceSpanIR, SpanOriginIR, TargetIR, TargetModeIR,
};
use scopic_myst::{Block, Inline, Node, PortAst, Span, parse_port};
use scopic_plugin_api::{NormalizeOpts, RenderCtx, SourceFile};
use scopic_source::{SourceProvider, hash128};
use std::collections::{BTreeMap, BTreeSet};

struct ParsedPort {
    id: PortId,
    source_path: RelPath,
    frontmatter: PortFrontmatter,
    ast: PortAst,
    title_text: String,
    title_inlines: Vec<InlineIR>,
    summary_inlines: Option<Vec<InlineIR>>,
    portal_targets: Vec<String>,
}

struct Topology {
    parent: BTreeMap<PortId, Option<PortId>>,
    children: BTreeMap<PortId, Vec<PortId>>,
    preorder: Vec<PortId>,
    depth: BTreeMap<PortId, u32>,
}

pub(crate) fn run_compile(inputs: &CompileInputs<'_>) -> Result<CompileOutput, CompileError> {
    let ParsedMap {
        ports: parsed_list,
        id_to_idx,
        alias_to_id,
    } = parse_all_ports(inputs)?;
    let topo = resolve_topology(inputs.config, &parsed_list, &id_to_idx, &alias_to_id)?;
    let (compiled_ports, diagnostics) =
        compile_all_ports(inputs, &parsed_list, &id_to_idx, &alias_to_id, &topo)?;
    let manifest = assemble_manifest(
        inputs,
        &parsed_list,
        &id_to_idx,
        alias_to_id,
        &topo,
        &compiled_ports,
    )?;

    Ok(CompileOutput {
        manifest,
        ports: compiled_ports,
        diagnostics,
    })
}

struct ParsedMap {
    ports: Vec<ParsedPort>,
    id_to_idx: BTreeMap<PortId, usize>,
    alias_to_id: BTreeMap<String, PortId>,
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

    for item in raw_asts {
        let (source_path, ast) = item?;
        let fm = ast.frontmatter.as_ref().map_or_default(|(f, _)| f.clone());

        let implicit = derive_implicit_id(&source_path);
        let id = match &fm.id {
            Some(explicit) if is_valid_port_id(explicit) => explicit.clone(),
            _ => implicit,
        };
        if id_to_idx.contains_key(&id) {
            return Err(CompileError::DuplicatePortId(id));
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

        for alias in &fm.aliases {
            alias_to_id.insert(alias.clone(), id.clone());
        }

        let idx = parsed_list.len();
        id_to_idx.insert(id.clone(), idx);
        parsed_list.push(ParsedPort {
            id,
            source_path,
            frontmatter: fm,
            ast,
            title_text,
            title_inlines,
            summary_inlines,
            portal_targets,
        });
    }

    Ok(ParsedMap {
        ports: parsed_list,
        id_to_idx,
        alias_to_id,
    })
}

fn compile_all_ports(
    inputs: &CompileInputs<'_>,
    parsed_list: &[ParsedPort],
    id_to_idx: &BTreeMap<PortId, usize>,
    alias_to_id: &BTreeMap<String, PortId>,
    topo: &Topology,
) -> Result<(BTreeMap<PortId, PortIR>, Vec<DiagnosticIR>), CompileError> {
    let title_map: BTreeMap<PortId, String> = parsed_list
        .iter()
        .map(|p| (p.id.clone(), p.title_text.clone()))
        .collect();
    let summary_map: BTreeMap<PortId, Option<Vec<InlineIR>>> = parsed_list
        .iter()
        .map(|p| (p.id.clone(), p.summary_inlines.clone()))
        .collect();

    let mut compiled_ports: BTreeMap<PortId, PortIR> = BTreeMap::new();
    let mut all_diagnostics: Vec<DiagnosticIR> = Vec::new();

    for p in parsed_list {
        let children_of_p = topo.children.get(&p.id).cloned().unwrap_or_default();
        let mut ctx = EngineRenderCtx {
            port_id: &p.id,
            source_path: &p.source_path,
            config: inputs.config,
            source: inputs.source,
            registry: inputs.registry,
            id_to_idx,
            alias_to_id,
            title_map: &title_map,
            summary_map: &summary_map,
            canonical_children: &children_of_p,
            diagnostics: p.ast.diagnostics.clone(),
        };

        let mut blocks = ctx.compile_blocks(&p.ast.blocks);
        append_auto_child_portals(p, &children_of_p, &title_map, &summary_map, &mut blocks);
        blocks = merge_adjacent_portal_grids(blocks);

        for d in &mut ctx.diagnostics {
            if d.port.is_none() {
                d.port = Some(p.id.clone());
            }
        }
        all_diagnostics.extend(ctx.diagnostics.iter().cloned());

        let mut shard = PortIR {
            ir_version: IR_VERSION.to_owned(),
            id: p.id.clone(),
            content_hash: String::new(),
            title: p.title_inlines.clone(),
            blocks,
            bibliography: Vec::new(),
            footnotes: Vec::new(),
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
    title_map: &BTreeMap<PortId, String>,
    summary_map: &BTreeMap<PortId, Option<Vec<InlineIR>>>,
    blocks: &mut Vec<BlockIR>,
) {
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
            auto_cards.push(PortalIR {
                target: child_id.clone(),
                kind: PortalKindIR::Child,
                title: vec![InlineIR::Text { text: c_title }],
                summary: c_summary,
                teaser: None,
                emphasis: EmphasisIR::Normal,
                group: None,
                auto: true,
            });
        }
    }
    if !auto_cards.is_empty() {
        let bid = make_block_id("portal_grid", &format!("auto:{}", p.id), 1);
        blocks.push(BlockIR {
            id: bid,
            kind: BlockKindIR::PortalGrid { cards: auto_cards },
        });
    }
}

fn assemble_manifest(
    inputs: &CompileInputs<'_>,
    parsed_list: &[ParsedPort],
    id_to_idx: &BTreeMap<PortId, usize>,
    alias_to_id: BTreeMap<String, PortId>,
    topo: &Topology,
    compiled_ports: &BTreeMap<PortId, PortIR>,
) -> Result<MapIR, CompileError> {
    let mut port_summaries = Vec::with_capacity(topo.preorder.len());
    let mut total_diag_counts = DiagnosticCountsIR::default();

    for (preorder_idx, pid) in topo.preorder.iter().enumerate() {
        let p = &parsed_list[id_to_idx[pid]];
        let shard = &compiled_ports[pid];
        let shard_json = serde_json::to_vec(shard)?;
        let dcounts = count_diagnostics(&shard.diagnostics);
        total_diag_counts.error += dcounts.error;
        total_diag_counts.warning += dcounts.warning;
        total_diag_counts.info += dcounts.info;
        total_diag_counts.hint += dcounts.hint;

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
            runtimes: Vec::new(),
            source_path: p.source_path.clone(),
        });
    }

    let mut aliases: Vec<scopic_ir::AliasIR> = alias_to_id
        .into_iter()
        .filter(|(a, _)| !id_to_idx.contains_key(a))
        .map(|(alias, port)| scopic_ir::AliasIR { alias, port })
        .collect();
    aliases.sort_by(|a, b| a.alias.cmp(&b.alias));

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
        cross_links: Vec::new(),
        trails: Vec::new(),
        labels: Vec::new(),
        aliases,
        runtimes: Vec::new(),
        diagnostics: total_diag_counts,
        map_diagnostics: Vec::new(),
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

fn flatten_ast_inlines(inlines: &[Node<Inline>]) -> String {
    let mut out = String::new();
    for node in inlines {
        match &node.value {
            Inline::Text(t) | Inline::Code(t) => out.push_str(t),
            Inline::Emph(inner) | Inline::Strong(inner) => {
                out.push_str(&flatten_ast_inlines(inner));
            }
            Inline::SoftBreak | Inline::HardBreak => out.push(' '),
        }
    }
    out
}

fn collect_portal_targets(blocks: &[Node<Block>]) -> Vec<String> {
    let mut targets = Vec::new();
    for b in blocks {
        if let Block::Directive(d) = &b.value
            && d.name == "portal"
            && let Some(arg) = &d.argument
        {
            let trimmed = arg.trim();
            if !trimmed.is_empty() {
                targets.push(trimmed.to_owned());
            }
        }
    }
    targets
}

fn resolve_target_id(
    raw: &str,
    id_to_idx: &BTreeMap<PortId, usize>,
    alias_to_id: &BTreeMap<String, PortId>,
) -> Option<PortId> {
    if id_to_idx.contains_key(raw) {
        Some(raw.to_owned())
    } else {
        alias_to_id.get(raw).cloned()
    }
}

fn resolve_topology(
    config: &MapConfig,
    parsed: &[ParsedPort],
    id_to_idx: &BTreeMap<PortId, usize>,
    alias_to_id: &BTreeMap<String, PortId>,
) -> Result<Topology, CompileError> {
    let root_id = &config.map.root;
    if !id_to_idx.contains_key(root_id) {
        return Err(CompileError::MissingRootPort(root_id.clone()));
    }

    let mut portal_sources: BTreeMap<PortId, BTreeSet<PortId>> = BTreeMap::new();
    for p in parsed {
        for raw_t in &p.portal_targets {
            if let Some(tid) = resolve_target_id(raw_t, id_to_idx, alias_to_id)
                && tid != p.id
            {
                portal_sources.entry(tid).or_default().insert(p.id.clone());
            }
        }
    }

    let mut parent: BTreeMap<PortId, Option<PortId>> = BTreeMap::new();
    let mut children: BTreeMap<PortId, Vec<PortId>> = BTreeMap::new();
    for p in parsed {
        children.insert(p.id.clone(), Vec::new());
    }
    parent.insert(root_id.clone(), None);

    for p in parsed {
        if &p.id == root_id {
            continue;
        }
        let chosen = if let Some(exp) = &p.frontmatter.parent
            && let Some(pid) = resolve_target_id(exp, id_to_idx, alias_to_id)
            && pid != p.id
        {
            Some(pid)
        } else if let Some(srcs) = portal_sources.get(&p.id) {
            srcs.iter().next().cloned()
        } else {
            Some(root_id.clone())
        };
        parent.insert(p.id.clone(), chosen);
    }

    for p in parsed {
        let mut ordered = Vec::new();
        let mut seen = BTreeSet::new();
        for raw_t in &p.portal_targets {
            if let Some(tid) = resolve_target_id(raw_t, id_to_idx, alias_to_id)
                && parent.get(&tid).and_then(Option::as_ref) == Some(&p.id)
                && seen.insert(tid.clone())
            {
                ordered.push(tid);
            }
        }
        let mut rest: Vec<PortId> = parsed
            .iter()
            .filter(|cand| {
                parent.get(&cand.id).and_then(Option::as_ref) == Some(&p.id)
                    && !seen.contains(&cand.id)
            })
            .map(|cand| cand.id.clone())
            .collect();
        rest.sort();
        ordered.extend(rest);
        children.insert(p.id.clone(), ordered);
    }

    let mut preorder = Vec::with_capacity(parsed.len());
    let mut depth = BTreeMap::new();
    let mut stack = vec![(root_id.clone(), 0u32)];
    while let Some((curr, d)) = stack.pop() {
        if depth.contains_key(&curr) {
            continue;
        }
        depth.insert(curr.clone(), d);
        preorder.push(curr.clone());
        if let Some(ch) = children.get(&curr) {
            for c in ch.iter().rev() {
                stack.push((c.clone(), d + 1));
            }
        }
    }

    Ok(Topology {
        parent,
        children,
        preorder,
        depth,
    })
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

fn make_block_id(tag: &str, seed: &str, occurrence: usize) -> String {
    let mut hasher = blake3::Hasher::new();
    hasher.update(tag.as_bytes());
    hasher.update(b":");
    hasher.update(seed.as_bytes());
    let hex = hasher.finalize().to_hex();
    let short = &hex.as_str()[..8];
    if occurrence <= 1 {
        format!("b-{short}")
    } else {
        format!("b-{short}~{occurrence}")
    }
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

struct EngineRenderCtx<'a> {
    port_id: &'a PortId,
    source_path: &'a RelPath,
    config: &'a MapConfig,
    source: &'a dyn SourceProvider,
    registry: &'a scopic_plugin_api::Registry,
    id_to_idx: &'a BTreeMap<PortId, usize>,
    alias_to_id: &'a BTreeMap<String, PortId>,
    title_map: &'a BTreeMap<PortId, String>,
    summary_map: &'a BTreeMap<PortId, Option<Vec<InlineIR>>>,
    canonical_children: &'a [PortId],
    diagnostics: Vec<DiagnosticIR>,
}

impl EngineRenderCtx<'_> {
    fn resolve_s1_anchor(&mut self, target: &AnchorTargetIR, name: &str, span: Span) -> AnchorIR {
        let key = format!("{}/{name}", self.port_id);
        match target {
            AnchorTargetIR::Symbol { file, path } => {
                self.resolve_symbol_anchor(target, &key, name, file, path, span)
            }
            AnchorTargetIR::File { file } => {
                self.resolve_file_anchor(target, &key, name, file, span)
            }
            AnchorTargetIR::Region { file, start, end } => broken_anchor(
                key,
                name,
                AnchorTargetIR::Region {
                    file: file.clone(),
                    start: *start,
                    end: *end,
                },
            ),
        }
    }

    fn resolve_symbol_anchor(
        &mut self,
        target: &AnchorTargetIR,
        key: &str,
        name: &str,
        file: &RelPath,
        path: &str,
        span: Span,
    ) -> AnchorIR {
        let Ok(bytes) = self.source.read(file) else {
            self.push_anchor_error(
                "SCOP-A501",
                format!("target file `{file}` not found for anchor `{name}`"),
                span,
            );
            return broken_anchor(key.to_owned(), name, target.clone());
        };
        let Some(ext) = self
            .registry
            .extractor_for(file, &self.config.sources.languages)
        else {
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

        let norm_query = ext.split_path(path).join(".");
        let matched = file_syms.symbols.iter().find(|s| {
            s.qualified == norm_query
                || s.qualified
                    .strip_suffix(&norm_query)
                    .is_some_and(|prefix| prefix.ends_with('.'))
        });

        let Some(rec) = matched else {
            self.push_anchor_error(
                "SCOP-A501",
                format!("symbol `{path}` not found in `{file}`"),
                span,
            );
            return broken_anchor(key.to_owned(), name, target.clone());
        };

        let lines = ext.highlight(&src_file, rec.lines);
        let sig_lines = rec
            .signature_end_line
            .saturating_sub(rec.lines.0)
            .saturating_add(1);

        fresh_anchor(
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
        )
    }

    fn resolve_file_anchor(
        &mut self,
        target: &AnchorTargetIR,
        key: &str,
        name: &str,
        file: &RelPath,
        span: Span,
    ) -> AnchorIR {
        let Ok(bytes) = self.source.read(file) else {
            self.push_anchor_error("SCOP-A501", format!("target file `{file}` not found"), span);
            return broken_anchor(key.to_owned(), name, target.clone());
        };
        let text = String::from_utf8_lossy(&bytes);
        let lines: Vec<HlLineIR> = text
            .lines()
            .map(|l| HlLineIR(vec![(0, l.to_owned())]))
            .collect();
        let end_line = u32::try_from(lines.len().max(1)).unwrap_or(u32::MAX);

        fresh_anchor(
            key.to_owned(),
            name,
            target.clone(),
            CodeSliceIR {
                file: file.clone(),
                lang: None,
                start_line: 1,
                end_line,
                symbol_kind: None,
                qualified_path: None,
                signature_lines: None,
                lines,
                emphasize: Vec::new(),
                stale: false,
            },
        )
    }

    fn push_anchor_error(&mut self, code: &str, message: String, span: Span) {
        self.diagnostics.push(DiagnosticIR {
            code: code.to_owned(),
            severity: SeverityIR::Error,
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
            help: None,
            related: Vec::new(),
        });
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

    fn resolve_anchor(&mut self, target: &AnchorTargetIR, name: &str, span: Span) -> AnchorIR {
        self.resolve_s1_anchor(target, name, span)
    }

    fn compile_blocks(&mut self, blocks: &[Node<Block>]) -> Vec<BlockIR> {
        let mut out = Vec::with_capacity(blocks.len());
        let mut seen_ids: BTreeMap<String, usize> = BTreeMap::new();
        let mut seen_slugs: BTreeMap<String, usize> = BTreeMap::new();

        for node in blocks {
            let kind = match &node.value {
                Block::Heading { level, inlines, .. } => {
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
                        label: None,
                    }
                }
                Block::Paragraph(inlines) => BlockKindIR::Paragraph {
                    inlines: self.compile_inlines(inlines),
                },
                Block::Directive(dir) => self.compile_directive_block(dir, node.span),
                Block::Code { .. } | Block::ThematicBreak => continue,
            };

            let seed = format!("{:?}", node.value);
            let base_id = make_block_id("blk", &seed, 1);
            let occ = seen_ids.entry(base_id).or_insert(0);
            *occ += 1;
            let id = make_block_id("blk", &seed, *occ);

            out.push(BlockIR { id, kind });
        }
        out
    }

    fn compile_inlines(&mut self, inlines: &[Node<Inline>]) -> Vec<InlineIR> {
        inlines
            .iter()
            .map(|n| match &n.value {
                Inline::Text(t) => InlineIR::Text { text: t.clone() },
                Inline::Code(c) => InlineIR::Code { text: c.clone() },
                Inline::Emph(inner) => InlineIR::Emph {
                    children: self.compile_inlines(inner),
                },
                Inline::Strong(inner) => InlineIR::Strong {
                    children: self.compile_inlines(inner),
                },
                Inline::SoftBreak | Inline::HardBreak => InlineIR::Text {
                    text: " ".to_owned(),
                },
            })
            .collect()
    }

    fn diag(&mut self, diagnostic: DiagnosticIR) {
        self.diagnostics.push(diagnostic);
    }

    fn source_path(&self) -> &RelPath {
        self.source_path
    }
}

impl EngineRenderCtx<'_> {
    fn compile_directive_block(
        &mut self,
        dir: &scopic_myst::DirectiveNode,
        span: Span,
    ) -> BlockKindIR {
        if let Some(renderer) = self.registry.renderer(&dir.name) {
            match renderer.compile(self, dir, span) {
                Ok(k) => k,
                Err(err) => {
                    let diag_idx = u32::try_from(self.diagnostics.len()).unwrap_or(0);
                    self.diagnostics.push(DiagnosticIR {
                        code: "SCOP-P104".to_owned(),
                        severity: SeverityIR::Error,
                        message: err.to_string(),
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
                    BlockKindIR::Error {
                        diagnostic: diag_idx,
                    }
                }
            }
        } else {
            let diag_idx = u32::try_from(self.diagnostics.len()).unwrap_or(0);
            self.diagnostics.push(DiagnosticIR {
                code: "SCOP-P102".to_owned(),
                severity: SeverityIR::Error,
                message: format!("unknown directive `{{{}}}`", dir.name),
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
            BlockKindIR::Error {
                diagnostic: diag_idx,
            }
        }
    }
}
