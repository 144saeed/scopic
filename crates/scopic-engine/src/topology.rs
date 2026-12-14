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
            line: span.line,
            col: span.col,
            end_line: span.end_line,
            end_col: span.end_col,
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

/// Resolve the strict containment tree according to Topology Rules T-1..T-7 (§5.3).
///
/// # Errors
/// Returns [`CompileError::MissingRootPort`] if the configured root Port does not exist (T-1).
// TODO(topology step): split; allowed only to unblock CI.
#[allow(clippy::too_many_lines)]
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

    // Collect portal sources per target Port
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

    let mut parent: BTreeMap<PortId, Option<PortId>> = BTreeMap::new();
    let mut unresolved: BTreeSet<PortId> = BTreeSet::new();
    parent.insert(root_id.clone(), None);

    // Step 1: Root parent warning (T-1)
    if let Some(root_in) = by_id.get(root_id.as_str())
        && root_in.explicit_parent.is_some()
    {
        push_topo_diag(
            diagnostics,
            "SCOP-T302",
            SeverityIR::Warning,
            format!("root Port `{root_id}` declares `parent:`, which is ignored"),
            root_id,
            &root_in.source_path,
            root_in.explicit_parent_span,
        );
    }

    // Steps 2 & 3: Explicit parent > unique portal source > unresolved
    for p in inputs {
        if &p.id == root_id {
            continue;
        }
        if let Some(exp) = &p.explicit_parent {
            match resolve_target_id(exp, id_to_idx, alias_to_id) {
                Some(pid) if pid != p.id => {
                    parent.insert(p.id.clone(), Some(pid));
                    continue;
                }
                _ => {
                    push_topo_diag(
                        diagnostics,
                        "SCOP-T308",
                        SeverityIR::Error,
                        format!("Port `{}` declares unknown or self parent `{exp}`", p.id),
                        &p.id,
                        &p.source_path,
                        p.explicit_parent_span,
                    );
                }
            }
        }

        match portal_sources.get(&p.id) {
            Some(srcs) if srcs.len() == 1 => {
                let only = srcs.iter().next().cloned();
                parent.insert(p.id.clone(), only);
            }
            Some(srcs) if srcs.len() > 1 => {
                let chosen = srcs.iter().next().cloned();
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
                parent.insert(p.id.clone(), chosen);
            }
            _ => {
                unresolved.insert(p.id.clone());
                parent.insert(p.id.clone(), Some(root_id.clone()));
            }
        }
    }

    // Step 5: Cycle detection (T-3)
    let all_ids: Vec<PortId> = inputs.iter().map(|p| p.id.clone()).collect();
    for start in &all_ids {
        let mut visited = BTreeSet::new();
        let mut curr = start.clone();
        while let Some(Some(par)) = parent.get(&curr) {
            if !visited.insert(curr.clone()) {
                // Break cycle at lexicographically smallest child id in visited set
                if let Some(cut_child) = visited.iter().next().cloned() {
                    if let Some(p_in) = by_id.get(cut_child.as_str()) {
                        push_topo_diag(
                            diagnostics,
                            "SCOP-T303",
                            SeverityIR::Error,
                            format!("containment cycle detected involving Port `{cut_child}`"),
                            &cut_child,
                            &p_in.source_path,
                            p_in.explicit_parent_span,
                        );
                    }
                    unresolved.insert(cut_child.clone());
                    parent.insert(cut_child, Some(root_id.clone()));
                }
                break;
            }
            curr.clone_from(par);
        }
    }

    // Step 6: Report orphans (T-4)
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

    // Step 8: Child ordering (portal order first, then deterministic sorted auto children)
    let mut children: BTreeMap<PortId, Vec<PortId>> = BTreeMap::new();
    for p in inputs {
        let mut ordered = Vec::new();
        let mut seen = BTreeSet::new();
        for (raw_t, _) in &p.portal_targets {
            if let Some(tid) = resolve_target_id(raw_t, id_to_idx, alias_to_id)
                && parent.get(&tid).and_then(Option::as_ref) == Some(&p.id)
                && seen.insert(tid.clone())
            {
                ordered.push(tid);
            }
        }
        let mut rest: Vec<PortId> = inputs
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

    // Step 9: Containment preorder & depth
    let mut preorder = Vec::with_capacity(inputs.len());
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
        orphans: unresolved,
        preorder,
        depth,
    })
}
