//! `scopic-ir` — The versioned JSON Intermediate Representation contract (H-06).

pub mod dev;
pub mod manifest;
pub mod port;
pub mod primitives;
pub mod validate;

pub use dev::{ClientMsg, ServerMsg};
pub use manifest::*;
pub use port::*;
pub use primitives::*;
pub use validate::{InvariantViolation, validate};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn mk_port(id: &str, hash: &str) -> PortIR {
        PortIR {
            ir_version: IR_VERSION.to_owned(),
            id: id.to_owned(),
            content_hash: hash.to_owned(),
            title: vec![InlineIR::Text {
                text: id.to_owned(),
            }],
            blocks: vec![],
            bibliography: vec![],
            footnotes: vec![],
            diagnostics: vec![],
            source_path: format!("{id}.md"),
        }
    }

    fn mk_summary(
        id: &str,
        parent: Option<&str>,
        children: Vec<&str>,
        preorder: u32,
        hash: &str,
    ) -> PortSummaryIR {
        PortSummaryIR {
            id: id.to_owned(),
            title: id.to_owned(),
            summary: None,
            parent: parent.map(str::to_owned),
            children: children.into_iter().map(str::to_owned).collect(),
            depth: u32::from(parent.is_some()),
            preorder,
            emphasis: EmphasisIR::Normal,
            group: None,
            tags: vec![],
            shard_hash: hash.to_owned(),
            shard_bytes: 128,
            drift: DriftSummaryIR::default(),
            diagnostics: DiagnosticCountsIR::default(),
            runtimes: vec![],
            source_path: format!("{id}.md"),
        }
    }

    fn sample_map() -> (MapIR, BTreeMap<PortId, PortIR>) {
        let h1 = "11111111111111111111111111111111";
        let h2 = "22222222222222222222222222222222";
        let manifest = MapIR {
            ir_version: IR_VERSION.to_owned(),
            content_hash: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".to_owned(),
            generator: GeneratorIR {
                name: "scopic".to_owned(),
                version: "0.1.0".to_owned(),
            },
            map: MapMetaIR {
                title: "Demo".to_owned(),
                description: None,
                namespace: None,
                root: "index".to_owned(),
                format_version: 1,
                numbering: NumberingIR::Map,
                math_macros: vec![],
                show_drift: true,
            },
            target: TargetIR {
                mode: TargetModeIR::InRepo,
                remote: None,
                revision: None,
                pinned_revision: None,
                dirty: false,
                license: None,
            },
            dev_rev: None,
            ports: vec![
                mk_summary("index", None, vec!["solver"], 0, h1),
                mk_summary("solver", Some("index"), vec![], 1, h2),
            ],
            cross_links: vec![],
            trails: vec![],
            labels: vec![],
            aliases: vec![],
            runtimes: vec![],
            diagnostics: DiagnosticCountsIR::default(),
            map_diagnostics: vec![],
            search: None,
            overlays: None,
            federation: None,
        };

        let mut ports = BTreeMap::new();
        ports.insert("index".to_owned(), mk_port("index", h1));
        ports.insert("solver".to_owned(), mk_port("solver", h2));
        (manifest, ports)
    }

    #[test]
    fn valid_ir_passes_invariants() {
        let (manifest, ports) = sample_map();
        assert!(validate(&manifest, &ports, true).is_ok());
    }

    #[test]
    fn detects_shard_hash_mismatch_and_dev_rev() {
        let (mut manifest, ports) = sample_map();
        manifest.dev_rev = Some(1);
        manifest.ports[1].shard_hash = "00000000000000000000000000000000".to_owned();
        let errs = validate(&manifest, &ports, true).expect_err("must detect invariant errors");
        assert_eq!(errs.len(), 2);
    }
}
