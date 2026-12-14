use crate::manifest::MapIR;
use crate::port::PortIR;
use crate::primitives::PortId;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct InvariantViolation {
    pub rule: &'static str,
    pub message: String,
}

impl fmt::Display for InvariantViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.rule, self.message)
    }
}

/// Validate all structural IR invariants (§4.10).
///
/// # Errors
/// Returns all detected [`InvariantViolation`] items if any invariant fails.
pub fn validate(
    manifest: &MapIR,
    ports: &BTreeMap<PortId, PortIR>,
    is_build_mode: bool,
) -> Result<(), Vec<InvariantViolation>> {
    let mut errors = Vec::new();
    validate_ids_and_root(manifest, &mut errors);
    validate_tree_bijection(manifest, &mut errors);
    validate_references(manifest, &mut errors);
    validate_order_and_shards(manifest, ports, is_build_mode, &mut errors);

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn validate_ids_and_root(manifest: &MapIR, errors: &mut Vec<InvariantViolation>) {
    let mut seen_ids = BTreeSet::new();
    for p in &manifest.ports {
        if !seen_ids.insert(p.id.as_str()) {
            errors.push(InvariantViolation {
                rule: "IR-INV-1",
                message: format!("duplicate PortId in manifest: '{}'", p.id),
            });
        }
    }
    for a in &manifest.aliases {
        if seen_ids.contains(a.alias.as_str()) {
            errors.push(InvariantViolation {
                rule: "IR-INV-1",
                message: format!("alias '{}' collides with an existing PortId", a.alias),
            });
        }
    }

    let roots: Vec<&str> = manifest
        .ports
        .iter()
        .filter(|p| p.parent.is_none())
        .map(|p| p.id.as_str())
        .collect();
    if roots.len() != 1 || roots[0] != manifest.map.root {
        errors.push(InvariantViolation {
            rule: "IR-INV-2",
            message: format!(
                "expected single root '{}', found {:?}",
                manifest.map.root, roots
            ),
        });
    }
}

fn validate_tree_bijection(manifest: &MapIR, errors: &mut Vec<InvariantViolation>) {
    let by_id: BTreeMap<&str, _> = manifest.ports.iter().map(|p| (p.id.as_str(), p)).collect();

    for p in &manifest.ports {
        if let Some(parent_id) = &p.parent {
            match by_id.get(parent_id.as_str()) {
                None => errors.push(InvariantViolation {
                    rule: "IR-INV-3",
                    message: format!("port '{}' references missing parent '{}'", p.id, parent_id),
                }),
                Some(parent_sum) if !parent_sum.children.contains(&p.id) => {
                    errors.push(InvariantViolation {
                        rule: "IR-INV-3",
                        message: format!(
                            "port '{}' claims parent '{}', but parent omits it",
                            p.id, parent_id
                        ),
                    });
                }
                Some(_) => {}
            }
        }
        for child_id in &p.children {
            match by_id.get(child_id.as_str()) {
                None => errors.push(InvariantViolation {
                    rule: "IR-INV-3",
                    message: format!("port '{}' lists missing child '{}'", p.id, child_id),
                }),
                Some(child_sum) if child_sum.parent.as_deref() != Some(p.id.as_str()) => {
                    errors.push(InvariantViolation {
                        rule: "IR-INV-3",
                        message: format!(
                            "port '{}' lists child '{}', whose parent is {:?}",
                            p.id, child_id, child_sum.parent
                        ),
                    });
                }
                Some(_) => {}
            }
        }
    }
}

fn validate_order_and_shards(
    manifest: &MapIR,
    ports: &BTreeMap<PortId, PortIR>,
    is_build_mode: bool,
    errors: &mut Vec<InvariantViolation>,
) {
    for (expected, p) in manifest.ports.iter().enumerate() {
        if let Ok(expected_u32) = u32::try_from(expected)
            && p.preorder != expected_u32
        {
            errors.push(InvariantViolation {
                rule: "IR-INV-4",
                message: format!(
                    "port '{}' has preorder {}, expected {}",
                    p.id, p.preorder, expected_u32
                ),
            });
        }
        match ports.get(&p.id) {
            None => errors.push(InvariantViolation {
                rule: "IR-INV-6",
                message: format!("missing PortIR shard for '{}'", p.id),
            }),
            Some(shard) if shard.content_hash != p.shard_hash => {
                errors.push(InvariantViolation {
                    rule: "IR-INV-6",
                    message: format!(
                        "shard_hash mismatch for '{}': manifest={}, shard={}",
                        p.id, p.shard_hash, shard.content_hash
                    ),
                });
            }
            Some(_) => {}
        }
    }

    if is_build_mode && manifest.dev_rev.is_some() {
        errors.push(InvariantViolation {
            rule: "IR-INV-8",
            message: "dev_rev must be None in Build mode".to_owned(),
        });
    }
}

fn validate_references(manifest: &MapIR, errors: &mut Vec<InvariantViolation>) {
    let valid_ports: BTreeSet<&str> = manifest.ports.iter().map(|p| p.id.as_str()).collect();

    for link in &manifest.cross_links {
        if !valid_ports.contains(link.from.as_str()) {
            errors.push(InvariantViolation {
                rule: "IR-INV-5",
                message: format!("cross_link references unknown source port '{}'", link.from),
            });
        }
        if !valid_ports.contains(link.to.as_str()) {
            errors.push(InvariantViolation {
                rule: "IR-INV-5",
                message: format!("cross_link references unknown target port '{}'", link.to),
            });
        }
    }

    let mut seen_labels = BTreeSet::new();
    for lbl in &manifest.labels {
        if !seen_labels.insert(lbl.label.as_str()) {
            errors.push(InvariantViolation {
                rule: "IR-INV-5",
                message: format!("duplicate label '{}' in manifest", lbl.label),
            });
        }
        if !valid_ports.contains(lbl.port.as_str()) {
            errors.push(InvariantViolation {
                rule: "IR-INV-5",
                message: format!(
                    "label '{}' references unknown port '{}'",
                    lbl.label, lbl.port
                ),
            });
        }
    }
}
