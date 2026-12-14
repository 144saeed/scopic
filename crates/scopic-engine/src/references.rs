use crate::topology::Topology;
use scopic_config::NumberingMode;
use scopic_ir::{
    AnchorRefIR, AssetRefIR, DiagnosticIR, Hash128, LabelIR, LabelKindIR, LabelRefIR, PortId,
    RelPath, RuntimeKindIR, SeverityIR, SourceSpanIR, SpanOriginIR,
};
use scopic_myst::{Block, DirectiveBody, Node, PortAst, Span};
use scopic_source::hash128;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct AssetEntry {
    pub bytes: Arc<[u8]>,
    pub mime: String,
    pub ext: String,
}

#[derive(Clone, Default, Debug)]
pub struct AssetTable {
    pub entries: BTreeMap<Hash128, AssetEntry>,
}

impl AssetTable {
    pub fn insert(&mut self, bytes: Arc<[u8]>, mime: &str, ext: &str) -> AssetRefIR {
        let hash = hash128(&bytes);
        let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        self.entries
            .entry(hash.clone())
            .or_insert_with(|| AssetEntry {
                bytes,
                mime: mime.to_owned(),
                ext: ext.to_owned(),
            });
        AssetRefIR {
            hash,
            mime: mime.to_owned(),
            bytes: size,
            ext: ext.to_owned(),
        }
    }
}

#[derive(Default, Debug)]
pub struct ReferenceIndex {
    pub labels: BTreeMap<String, LabelIR>,
    pub label_list: Vec<LabelIR>,
    pub implementations: BTreeMap<String, Vec<AnchorRefIR>>,
    pub used_runtimes: BTreeSet<RuntimeKindIR>,
}

pub struct PortAstRef<'a> {
    pub id: &'a PortId,
    pub source_path: &'a RelPath,
    pub ast: &'a PortAst,
}

/// Pre-scan Ports in containment preorder to build global label numbering and
/// bidirectional `:implements:` bindings (§5.6, §5.7, P3).
pub fn build_reference_index(
    topo: &Topology,
    ports_by_id: &BTreeMap<PortId, PortAstRef<'_>>,
    numbering: NumberingMode,
    diagnostics: &mut Vec<DiagnosticIR>,
) -> ReferenceIndex {
    let mut index = ReferenceIndex::default();
    let mut global_eq_counter = 0u32;
    let mut global_fig_counter = 0u32;

    for (preorder_idx, pid) in topo.preorder.iter().enumerate() {
        let Some(p) = ports_by_id.get(pid) else {
            continue;
        };
        let mut port_eq_counter = 0u32;
        let mut port_fig_counter = 0u32;
        let port_num_prefix = u32::try_from(preorder_idx + 1).unwrap_or(1);

        scan_blocks_for_refs(
            p,
            &p.ast.blocks,
            numbering,
            port_num_prefix,
            &mut global_eq_counter,
            &mut global_fig_counter,
            &mut port_eq_counter,
            &mut port_fig_counter,
            &mut index,
            diagnostics,
        );
    }

    index.label_list = index.labels.values().cloned().collect();
    index
}

// TODO(engine step): split; allowed only to unblock CI.
#[allow(clippy::too_many_lines)]
#[allow(clippy::too_many_arguments)]
fn scan_blocks_for_refs(
    p: &PortAstRef<'_>,
    blocks: &[Node<Block>],
    numbering: NumberingMode,
    port_prefix: u32,
    global_eq: &mut u32,
    global_fig: &mut u32,
    port_eq: &mut u32,
    port_fig: &mut u32,
    index: &mut ReferenceIndex,
    diagnostics: &mut Vec<DiagnosticIR>,
) {
    let mut seen_block_ids: BTreeMap<String, usize> = BTreeMap::new();

    for node in blocks {
        let seed = format!("{:?}", node.value);
        let base_id = make_block_id("blk", &seed, 1);
        let occ = seen_block_ids.entry(base_id).or_insert(0);
        *occ += 1;
        let block_id = make_block_id("blk", &seed, *occ);

        match &node.value {
            Block::Math { label, .. } => {
                index.used_runtimes.insert(RuntimeKindIR::Katex);
                if let Some(lbl) = label {
                    let num = next_number(numbering, port_prefix, global_eq, port_eq);
                    register_label(
                        index,
                        diagnostics,
                        p,
                        node.span,
                        LabelIR {
                            label: lbl.clone(),
                            kind: LabelKindIR::Equation,
                            port: p.id.clone(),
                            block: block_id,
                            number: Some(num),
                        },
                    );
                }
            }
            Block::Heading {
                inlines, target, ..
            } => {
                if inlines_have_math(inlines) {
                    index.used_runtimes.insert(RuntimeKindIR::Katex);
                }
                if let Some(lbl) = target {
                    register_label(
                        index,
                        diagnostics,
                        p,
                        node.span,
                        LabelIR {
                            label: lbl.clone(),
                            kind: LabelKindIR::Heading,
                            port: p.id.clone(),
                            block: block_id,
                            number: None,
                        },
                    );
                }
            }
            Block::Paragraph(inlines) => {
                if inlines_have_math(inlines) {
                    index.used_runtimes.insert(RuntimeKindIR::Katex);
                }
            }
            Block::Directive(dir) => {
                if dir.name == "math" {
                    index.used_runtimes.insert(RuntimeKindIR::Katex);
                    let mut lbl = dir.target.clone();
                    let mut tag_override = None;
                    for (k, v, _) in &dir.options {
                        if matches!(k.as_str(), "label" | "name") && !v.is_empty() {
                            lbl = Some(v.clone());
                        } else if k == "tag" && !v.is_empty() {
                            tag_override = Some(v.clone());
                        }
                    }
                    if let Some(l) = lbl {
                        let num = tag_override.unwrap_or_else(|| {
                            next_number(numbering, port_prefix, global_eq, port_eq)
                        });
                        register_label(
                            index,
                            diagnostics,
                            p,
                            node.span,
                            LabelIR {
                                label: l,
                                kind: LabelKindIR::Equation,
                                port: p.id.clone(),
                                block: block_id,
                                number: Some(num),
                            },
                        );
                    }
                } else if matches!(dir.name.as_str(), "figure" | "image") {
                    let mut lbl = dir.target.clone();
                    for (k, v, _) in &dir.options {
                        if matches!(k.as_str(), "name" | "label") && !v.is_empty() {
                            lbl = Some(v.clone());
                        }
                    }
                    if let Some(l) = lbl {
                        let num = if dir.name == "figure" {
                            Some(next_number(numbering, port_prefix, global_fig, port_fig))
                        } else {
                            None
                        };
                        register_label(
                            index,
                            diagnostics,
                            p,
                            node.span,
                            LabelIR {
                                label: l,
                                kind: LabelKindIR::Figure,
                                port: p.id.clone(),
                                block: block_id,
                                number: num,
                            },
                        );
                    }
                } else if dir.name == "anchor" {
                    let default_name = dir
                        .argument
                        .as_deref()
                        .and_then(|a| a.split('#').nth(1))
                        .and_then(|s| s.rsplit(['.', ':']).find(|part| !part.is_empty()))
                        .unwrap_or("anchor")
                        .to_owned();
                    let mut name = default_name;
                    let mut impl_labels = Vec::new();
                    for (k, v, _) in &dir.options {
                        if k == "name" && !v.is_empty() {
                            name.clone_from(v);
                        } else if k == "implements" && !v.is_empty() {
                            for raw in v.split(',') {
                                let trimmed = raw.trim();
                                if !trimmed.is_empty() {
                                    impl_labels.push(trimmed.to_owned());
                                }
                            }
                        }
                    }
                    let key = format!("{}/{name}", p.id);
                    for lbl in impl_labels {
                        index
                            .implementations
                            .entry(lbl)
                            .or_default()
                            .push(AnchorRefIR {
                                port: p.id.clone(),
                                key: key.clone(),
                                block: block_id.clone(),
                            });
                    }
                } else if let DirectiveBody::Parsed(inner) = &dir.body {
                    scan_blocks_for_refs(
                        p,
                        inner,
                        numbering,
                        port_prefix,
                        global_eq,
                        global_fig,
                        port_eq,
                        port_fig,
                        index,
                        diagnostics,
                    );
                }
            }
            Block::List { items, .. } => {
                for item in items {
                    scan_blocks_for_refs(
                        p,
                        item,
                        numbering,
                        port_prefix,
                        global_eq,
                        global_fig,
                        port_eq,
                        port_fig,
                        index,
                        diagnostics,
                    );
                }
            }
            Block::BlockQuote(children)
            | Block::FootnoteDef {
                blocks: children, ..
            } => {
                scan_blocks_for_refs(
                    p,
                    children,
                    numbering,
                    port_prefix,
                    global_eq,
                    global_fig,
                    port_eq,
                    port_fig,
                    index,
                    diagnostics,
                );
            }
            _ => {}
        }
    }
}

fn next_number(
    mode: NumberingMode,
    port_prefix: u32,
    global_counter: &mut u32,
    port_counter: &mut u32,
) -> String {
    *global_counter += 1;
    *port_counter += 1;
    match mode {
        NumberingMode::Map => global_counter.to_string(),
        NumberingMode::Port => format!("{port_prefix}.{port_counter}"),
    }
}

fn register_label(
    index: &mut ReferenceIndex,
    diagnostics: &mut Vec<DiagnosticIR>,
    p: &PortAstRef<'_>,
    span: Span,
    entry: LabelIR,
) {
    if index.labels.contains_key(&entry.label) {
        diagnostics.push(DiagnosticIR {
            code: "SCOP-R403".to_owned(),
            severity: SeverityIR::Error,
            message: format!("duplicate label `{}` (first definition wins)", entry.label),
            port: Some(p.id.clone()),
            block: Some(entry.block),
            span: Some(SourceSpanIR {
                file: p.source_path.clone(),
                origin: SpanOriginIR::Map,
                line: span.line,
                col: span.col,
                end_line: span.end_line,
                end_col: span.end_col,
            }),
            help: None,
            related: Vec::new(),
        });
        return;
    }
    index.labels.insert(entry.label.clone(), entry);
}

fn inlines_have_math(inlines: &[Node<scopic_myst::Inline>]) -> bool {
    inlines.iter().any(|n| match &n.value {
        scopic_myst::Inline::Math(_) => true,
        scopic_myst::Inline::Role { name, .. } if name == "math" => true,
        scopic_myst::Inline::Emph(c)
        | scopic_myst::Inline::Strong(c)
        | scopic_myst::Inline::Strike(c)
        | scopic_myst::Inline::Link { children: c, .. } => inlines_have_math(c),
        _ => false,
    })
}

#[must_use]
pub fn make_block_id(tag: &str, seed: &str, occurrence: usize) -> String {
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

impl ReferenceIndex {
    #[must_use]
    pub fn to_label_ref(&self, label: &str) -> Option<LabelRefIR> {
        self.labels.get(label).map(|l| LabelRefIR {
            label: l.label.clone(),
            port: l.port.clone(),
            block: l.block.clone(),
            number: l.number.clone(),
        })
    }
}
