use crate::error::CompileError;
use scopic_config::MapConfig;
use scopic_ir::{DiagnosticIR, PortId, RelPath, SeverityIR, SourceSpanIR, SpanOriginIR};
use scopic_myst::Span;
use std::collections::{BTreeMap, BTreeSet};

pub struct PortTopologyInput {
    pub id: PortId,
    pub source_path: RelPath,
    pub explicit_parent: Option<String>,
    pub explicit_parent_span: Span,
    pub portal_targets: Vec<(String, Span)>,
    /// Sort keys for auto cards (§5.3 step 8): `(group, order, title, id)`.
    pub group: Option<String>,
    pub order: Option<i32>,
    pub title: String,
}

pub struct Topology {
    pub parent: BTreeMap<PortId, Option<PortId>>,
    pub children: BTreeMap<PortId, Vec<PortId>>,
    pub orphans: BTreeSet<PortId>,
    pub preorder: Vec<PortId>,
    pub depth: BTreeMap<PortId, u32>,
}

fn push_topo_diag(
    diags: &mut Vec<DiagnosticIR>,
    code: &str,
    severity: SeverityIR,
    message: String,
    port: &PortId,
    file: &RelPath,
    span: Span,
) {
    diags.push(DiagnosticIR {
        code: code.to_owned(),
        severity,
        message,
        port: Some(port.clone()),
        block: None,
        span: Some(SourceSpanIR {
            file: file.clone(),
            origin: SpanOriginIR::Map,
            // A Port whose frontmatter failed to parse has no span; point at its start.
            line: span.line.max(1),
            col: span.col.max(1),
            end_line: span.end_line.max(span.line.max(1)),
            end_col: span.end_col.max(1),
        }),
        help: None,
        related: Vec::new(),
    });
}

#[must_use]
pub fn resolve_target_id(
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

/// Group of the auto cards that keep orphans reachable (§5.3 step 6).
pub const UNPLACED_GROUP: &str = "Unplaced";

/// Resolve the strict containment tree according to Topology Rules T-1..T-7 (§5.3).
///
/// # Errors
/// Returns [`CompileError::MissingRootPort`] if the configured root Port does not exist (T-1).
pub fn resolve_topology(
    config: &MapConfig,
    inputs: &[PortTopologyInput],
    id_to_idx: &BTreeMap<PortId, usize>,
    alias_to_id: &BTreeMap<String, PortId>,
    diagnostics: &mut Vec<DiagnosticIR>,
) -> Result<Topology, CompileError> {
    let root_id = &config.map.root;
    if !id_to_idx.contains_key(root_id) {
        return Err(CompileError::MissingRootPort(root_id.clone()));
    }
    let by_id: BTreeMap<&str, &PortTopologyInput> =
        inputs.iter().map(|p| (p.id.as_str(), p)).collect();

    // Steps 1–3: root, explicit parent, portal inference.
    let (mut parent, mut unresolved) =
        assign_parents(root_id, inputs, id_to_idx, alias_to_id, diagnostics);
    // Step 5: cycles (T-3).
    break_cycles(
        root_id,
        inputs,
        &by_id,
        &mut parent,
        &mut unresolved,
        diagnostics,
    );

    // Step 6: orphans (T-4) hang off the root as "Unplaced" auto cards.
    for orphan_id in &unresolved {
        if let Some(p_in) = by_id.get(orphan_id.as_str()) {
            push_topo_diag(
                diagnostics,
                "SCOP-T304",
                SeverityIR::Error,
                format!("orphan Port `{orphan_id}` is unreachable from root `{root_id}`"),
                orphan_id,
                &p_in.source_path,
                p_in.explicit_parent_span,
            );
        }
    }

    // Step 8: child ordering.
    let children = order_children(inputs, &parent, &unresolved, id_to_idx, alias_to_id);
    // Step 9: preorder and depth.
    let (preorder, depth) = containment_preorder(root_id, &children);

    Ok(Topology {
        parent,
        children,
        orphans: unresolved,
        preorder,
        depth,
    })
}

type ParentMap = BTreeMap<PortId, Option<PortId>>;

/// §5.3 steps 1–3. Ports without a resolvable parent are attached to the root and
/// returned as unresolved.
fn assign_parents(
    root_id: &PortId,
    inputs: &[PortTopologyInput],
    id_to_idx: &BTreeMap<PortId, usize>,
    alias_to_id: &BTreeMap<String, PortId>,
    diagnostics: &mut Vec<DiagnosticIR>,
) -> (ParentMap, BTreeSet<PortId>) {
    // Portal sources per target Port
    let mut portal_sources: BTreeMap<PortId, BTreeSet<PortId>> = BTreeMap::new();
    for p in inputs {
        for (raw_t, _) in &p.portal_targets {
            if let Some(tid) = resolve_target_id(raw_t, id_to_idx, alias_to_id)
                && tid != p.id
            {
                portal_sources.entry(tid).or_default().insert(p.id.clone());
            }
        }
    }

    let mut parent: ParentMap = BTreeMap::new();
    let mut unresolved: BTreeSet<PortId> = BTreeSet::new();
    parent.insert(root_id.clone(), None);

    for p in inputs {
        if &p.id == root_id {
            // T-1: the root's `parent:` is ignored.
            if p.explicit_parent.is_some() {
                push_topo_diag(
                    diagnostics,
                    "SCOP-T302",
                    SeverityIR::Warning,
                    format!("root Port `{root_id}` declares `parent:`, which is ignored"),
                    root_id,
                    &p.source_path,
                    p.explicit_parent_span,
                );
            }
            continue;
        }
        if let Some(exp) = &p.explicit_parent {
            match resolve_target_id(exp, id_to_idx, alias_to_id) {
                Some(pid) if pid != p.id => {
                    parent.insert(p.id.clone(), Some(pid));
                    continue;
                }
                _ => push_topo_diag(
                    diagnostics,
                    "SCOP-T308",
                    SeverityIR::Error,
                    format!("Port `{}` declares unknown or self parent `{exp}`", p.id),
                    &p.id,
                    &p.source_path,
                    p.explicit_parent_span,
                ),
            }
        }

        match portal_sources.get(&p.id) {
            Some(srcs) if srcs.len() == 1 => {
                parent.insert(p.id.clone(), srcs.first().cloned());
            }
            Some(srcs) if srcs.len() > 1 => {
                let list: Vec<&str> = srcs.iter().map(String::as_str).collect();
                push_topo_diag(
                    diagnostics,
                    "SCOP-T305",
                    SeverityIR::Error,
                    format!(
                        "ambiguous canonical parent for `{}` (portals from: {}); add explicit `parent:`",
                        p.id,
                        list.join(", ")
                    ),
                    &p.id,
                    &p.source_path,
                    p.explicit_parent_span,
                );
                parent.insert(p.id.clone(), srcs.first().cloned());
            }
            _ => {
                unresolved.insert(p.id.clone());
                parent.insert(p.id.clone(), Some(root_id.clone()));
            }
        }
    }
    (parent, unresolved)
}

/// §5.3 step 5: for each cycle, cut the edge whose child id is smallest **among the
/// Ports on the cycle** (not on the path leading into it) and report the cycle path.
fn break_cycles(
    root_id: &PortId,
    inputs: &[PortTopologyInput],
    by_id: &BTreeMap<&str, &PortTopologyInput>,
    parent: &mut ParentMap,
    unresolved: &mut BTreeSet<PortId>,
    diagnostics: &mut Vec<DiagnosticIR>,
) {
    for start in inputs {
        let mut path: Vec<PortId> = Vec::new();
        let mut on_path: BTreeMap<PortId, usize> = BTreeMap::new();
        let mut curr = start.id.clone();
        while let Some(Some(par)) = parent.get(&curr) {
            if let Some(&pos) = on_path.get(&curr) {
                let cycle = &path[pos..];
                let Some(cut_child) = cycle.iter().min().cloned() else {
                    break;
                };
                // Report the cycle starting at the cut Port, following parent pointers.
                let at = cycle.iter().position(|c| *c == cut_child).unwrap_or(0);
                let mut shown: Vec<&str> = cycle[at..]
                    .iter()
                    .chain(&cycle[..at])
                    .map(String::as_str)
                    .collect();
                shown.push(cut_child.as_str());
                if let Some(p_in) = by_id.get(cut_child.as_str()) {
                    push_topo_diag(
                        diagnostics,
                        "SCOP-T303",
                        SeverityIR::Error,
                        format!(
                            "containment cycle {} (child → parent); `{cut_child}` is detached",
                            shown.join(" → ")
                        ),
                        &cut_child,
                        &p_in.source_path,
                        p_in.explicit_parent_span,
                    );
                }
                unresolved.insert(cut_child.clone());
                parent.insert(cut_child, Some(root_id.clone()));
                break;
            }
            on_path.insert(curr.clone(), path.len());
            path.push(curr.clone());
            curr.clone_from(par);
        }
    }
}

/// §5.3 step 8: portal children in document order, then auto children ordered by
/// `(group, order, title, id)`. A missing `group`/`order` sorts after present ones;
/// orphans use the [`UNPLACED_GROUP`].
fn order_children(
    inputs: &[PortTopologyInput],
    parent: &ParentMap,
    orphans: &BTreeSet<PortId>,
    id_to_idx: &BTreeMap<PortId, usize>,
    alias_to_id: &BTreeMap<String, PortId>,
) -> BTreeMap<PortId, Vec<PortId>> {
    let is_child_of =
        |child: &PortId, par: &PortId| parent.get(child).and_then(Option::as_ref) == Some(par);
    let mut children = BTreeMap::new();
    for p in inputs {
        let mut ordered = Vec::new();
        let mut seen = BTreeSet::new();
        for (raw_t, _) in &p.portal_targets {
            if let Some(tid) = resolve_target_id(raw_t, id_to_idx, alias_to_id)
                && is_child_of(&tid, &p.id)
                && seen.insert(tid.clone())
            {
                ordered.push(tid);
            }
        }
        let mut auto: Vec<&PortTopologyInput> = inputs
            .iter()
            .filter(|c| is_child_of(&c.id, &p.id) && !seen.contains(&c.id))
            .collect();
        auto.sort_by_cached_key(|c| {
            let group = if orphans.contains(&c.id) {
                Some(UNPLACED_GROUP.to_owned())
            } else {
                c.group.clone()
            };
            (
                group.is_none(),
                group,
                c.order.is_none(),
                c.order,
                c.title.clone(),
                c.id.clone(),
            )
        });
        ordered.extend(auto.into_iter().map(|c| c.id.clone()));
        children.insert(p.id.clone(), ordered);
    }
    children
}

/// §5.3 step 9: DFS from the root over `children`.
fn containment_preorder(
    root_id: &PortId,
    children: &BTreeMap<PortId, Vec<PortId>>,
) -> (Vec<PortId>, BTreeMap<PortId, u32>) {
    let mut preorder = Vec::with_capacity(children.len());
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
    (preorder, depth)
}
