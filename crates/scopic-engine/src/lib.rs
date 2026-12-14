//! `scopic-engine` — Pure Map Compiler (§1.3, §5, H-01).

pub mod compiler;
pub mod error;
pub mod references;
pub mod topology;

pub use error::CompileError;
pub use references::{AssetEntry, AssetTable};

use scopic_config::MapConfig;
use scopic_ir::{DiagnosticIR, MapIR, PortIR, PortId};
use scopic_plugin_api::Registry;
use scopic_source::{MapFileSystem, SourceProvider};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompileMode {
    Dev,
    Build,
    Check,
}

pub struct CompileInputs<'a> {
    pub config: &'a MapConfig,
    pub map_files: &'a dyn MapFileSystem,
    pub source: &'a dyn SourceProvider,
    pub registry: &'a Registry,
    pub mode: CompileMode,
}

#[derive(Clone, Debug)]
pub struct CompileOutput {
    pub manifest: MapIR,
    pub ports: BTreeMap<PortId, PortIR>,
    pub assets: AssetTable,
    pub diagnostics: Vec<DiagnosticIR>,
}

/// Pure compilation function turning `(config, map_files, source, registry)` into IR (H-01).
///
/// # Errors
/// Returns [`CompileError`]
///
/// # Panics
/// Panics in debug builds if compiled IR violates structural invariants. on fatal topology/config errors (such as missing root Port).
pub fn compile(inputs: &CompileInputs<'_>) -> Result<CompileOutput, CompileError> {
    let out = compiler::run_compile(inputs)?;

    #[cfg(debug_assertions)]
    if let Err(violations) =
        scopic_ir::validate(&out.manifest, &out.ports, inputs.mode == CompileMode::Build)
    {
        panic!("IR invariant violation(s): {violations:?}");
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use scopic_ir::{BlockKindIR, InlineIR};
    use scopic_source::MemoryFiles;

    fn test_registry() -> Registry {
        let mut b = Registry::builder();
        scopic_symbols::register_builtins(&mut b);
        scopic_render::register_builtins(&mut b);
        b.build()
    }

    #[test]
    fn compiles_two_port_map_with_rust_and_python_anchors() {
        let cfg = MapConfig::from_toml_str(
            r#"
                format_version = 1
                [map]
                title = "Walking Skeleton"
                "#,
        )
        .expect("config");

        let mut map_fs = MemoryFiles::new();
        map_fs
            .insert(
                "index.md",
                b"---
id: index
title: Overview
---

# Overview

```{portal} solver
:summary: Core solver
```
",
            )
            .expect("insert index");
        map_fs
            .insert(
                "solver.md",
                b"---
id: solver
title: Solver
---

```{anchor} src/lib.rs#step
```

```{anchor} py/run.py#driver
```
",
            )
            .expect("insert solver");

        let mut repo_fs = MemoryFiles::new();
        repo_fs
            .insert(
                "src/lib.rs",
                b"pub fn step(x: f64) -> f64 { x * 2.0 }
",
            )
            .expect("insert rs");
        repo_fs
            .insert(
                "py/run.py",
                b"def driver():
    return 42
",
            )
            .expect("insert py");

        let reg = test_registry();
        let out = compile(&CompileInputs {
            config: &cfg,
            map_files: &map_fs,
            source: &repo_fs,
            registry: &reg,
            mode: CompileMode::Build,
        })
        .expect("compile succeeds");

        assert_eq!(out.manifest.ports.len(), 2);
        assert_eq!(out.manifest.ports[0].id, "index");
        assert_eq!(out.manifest.ports[0].children, vec!["solver"]);
        assert_eq!(out.manifest.ports[1].id, "solver");
        assert_eq!(out.manifest.ports[1].parent.as_deref(), Some("index"));

        let solver_port = &out.ports["solver"];
        assert_eq!(solver_port.blocks.len(), 2);
        match &solver_port.blocks[0].kind {
            BlockKindIR::Anchor(a) => {
                assert_eq!(a.name, "step");
                let slice = a.slice.as_ref().expect("rust slice resolved");
                assert_eq!(slice.lang.as_deref(), Some("rust"));
                assert_eq!(
                    slice.lines[0].0[0].1,
                    "pub fn step(x: f64) -> f64 { x * 2.0 }"
                );
            }
            other => panic!("expected Anchor block, got {other:?}"),
        }
        match &solver_port.blocks[1].kind {
            BlockKindIR::Anchor(a) => {
                assert_eq!(a.name, "driver");
                let slice = a.slice.as_ref().expect("python slice resolved");
                assert_eq!(slice.lang.as_deref(), Some("python"));
            }
            other => panic!("expected Anchor block, got {other:?}"),
        }
    }

    fn compile_single_port(body: &str) -> CompileOutput {
        let cfg = MapConfig::from_toml_str(
            r#"
                format_version = 1
                [map]
                title = "T"
                "#,
        )
        .expect("config");
        let mut map_fs = MemoryFiles::new();
        map_fs
            .insert("index.md", format!("---\nid: index\n---\n\n{body}"))
            .expect("insert");
        let repo_fs = MemoryFiles::new();
        let reg = test_registry();
        compile(&CompileInputs {
            config: &cfg,
            map_files: &map_fs,
            source: &repo_fs,
            registry: &reg,
            mode: CompileMode::Build,
        })
        .expect("compile")
    }

    fn block_ids(out: &CompileOutput) -> Vec<String> {
        out.ports["index"]
            .blocks
            .iter()
            .map(|b| b.id.clone())
            .collect()
    }

    #[test]
    fn block_ids_are_independent_of_position() {
        let base = compile_single_port("# Title\n\nAlpha para.\n\nBeta para.\n");
        // Blank lines added above shift every span but must not change any id (§5.4).
        let shifted = compile_single_port("\n\n\n# Title\n\nAlpha para.\n\nBeta para.\n");
        assert_eq!(block_ids(&base), block_ids(&shifted));

        // Editing one paragraph changes only that block's id.
        let edited = compile_single_port("# Title\n\nAlpha EDITED.\n\nBeta para.\n");
        let (a, b) = (block_ids(&base), block_ids(&edited));
        assert_eq!(a.len(), 3);
        assert_eq!(a[0], b[0]);
        assert_ne!(a[1], b[1]);
        assert_eq!(a[2], b[2]);
    }

    #[test]
    fn duplicate_blocks_get_occurrence_suffix() {
        let out = compile_single_port("Same.\n\nSame.\n");
        let ids = block_ids(&out);
        assert_eq!(ids.len(), 2);
        assert_eq!(ids[1], format!("{}~2", ids[0]));
    }

    #[test]
    fn disallowed_link_schemes_become_unresolved_with_p107() {
        let out = compile_single_port(
            "[ok](https://example.org) [bad](javascript:alert(1)) [rel](other.md) [frag](#/index)\n",
        );
        let port = &out.ports["index"];
        let BlockKindIR::Paragraph { inlines } = &port.blocks[0].kind else {
            panic!("expected paragraph");
        };
        let links: Vec<&str> = inlines
            .iter()
            .filter_map(|i| match i {
                InlineIR::Link { href, .. } => Some(href.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(links, vec!["https://example.org", "#/index"]);
        let unresolved: Vec<(&str, u32)> = inlines
            .iter()
            .filter_map(|i| match i {
                InlineIR::Unresolved { text, diagnostic } => Some((text.as_str(), *diagnostic)),
                _ => None,
            })
            .collect();
        assert_eq!(unresolved.len(), 2);
        for (text, idx) in unresolved {
            let d = &port.diagnostics[idx as usize];
            assert_eq!(d.code, "SCOP-P107");
            assert!(d.message.contains(if text == "bad" {
                "javascript:"
            } else {
                "other.md"
            }));
        }
    }

    #[test]
    fn link_allowlist_rules() {
        use crate::compiler::is_allowed_link_href as ok;
        assert!(ok("https://x.org"));
        assert!(ok("HTTP://x.org"));
        assert!(ok("mailto:a@b.c"));
        assert!(ok("#/solver"));
        assert!(ok("  https://x.org  "));
        assert!(!ok("javascript:alert(1)"));
        assert!(!ok("JaVaScRiPt:alert(1)"));
        assert!(!ok(" javascript:alert(1)"));
        assert!(!ok("java\tscript:alert(1)"));
        assert!(!ok("data:text/html,<script>"));
        assert!(!ok("vbscript:x"));
        assert!(!ok("//evil.example"));
        assert!(!ok("other.md"));
        assert!(!ok(""));
    }

    fn compile_files(files: &[(&str, &str)]) -> CompileOutput {
        let cfg = MapConfig::from_toml_str(
            r#"
                format_version = 1
                [map]
                title = "T"
                "#,
        )
        .expect("config");
        let mut map_fs = MemoryFiles::new();
        for (path, body) in files {
            map_fs.insert(path, body).expect("insert");
        }
        let repo_fs = MemoryFiles::new();
        let reg = test_registry();
        compile(&CompileInputs {
            config: &cfg,
            map_files: &map_fs,
            source: &repo_fs,
            registry: &reg,
            mode: CompileMode::Build,
        })
        .expect("compile must not fail on identity errors (AP-8)")
    }

    fn codes(out: &CompileOutput) -> Vec<String> {
        out.diagnostics.iter().map(|d| d.code.clone()).collect()
    }

    #[test]
    fn duplicate_port_id_is_a_diagnostic_not_a_fatal_error() {
        let out = compile_files(&[
            ("index.md", "---\nid: index\n---\n# Root\n"),
            ("a.md", "---\nid: dup\n---\n# A\n"),
            ("b.md", "---\nid: dup\n---\n# B\n"),
        ]);
        let i201: Vec<_> = out
            .diagnostics
            .iter()
            .filter(|d| d.code == "SCOP-I201")
            .collect();
        assert_eq!(i201.len(), 1);
        let d = i201[0];
        assert_eq!(d.span.as_ref().map(|s| s.file.as_str()), Some("b.md"));
        assert_eq!(d.related[0].file, "a.md");
        // First path (sorted) keeps the id; the map still compiles.
        let dup = out
            .manifest
            .ports
            .iter()
            .find(|p| p.id == "dup")
            .expect("dup kept");
        assert_eq!(dup.source_path, "a.md");
    }

    #[test]
    fn invalid_and_implicit_ids_are_reported() {
        let out = compile_files(&[
            ("index.md", "---\nid: index\n---\n# Root\n"),
            ("Bad_Name.md", "---\nid: Bad_Name\n---\n# X\n"),
            ("plain.md", "# Plain\n"),
        ]);
        let c = codes(&out);
        assert!(c.contains(&"SCOP-I202".to_owned()), "{c:?}");
        assert!(c.contains(&"SCOP-I203".to_owned()), "{c:?}");
        assert!(out.manifest.ports.iter().any(|p| p.id == "bad-name"));
        assert!(out.manifest.ports.iter().any(|p| p.id == "plain"));
    }

    #[test]
    fn alias_colliding_with_id_or_alias_is_dropped_with_i204() {
        let out = compile_files(&[
            ("index.md", "---\nid: index\naliases: [home]\n---\n# Root\n"),
            (
                "a.md",
                "---\nid: a\naliases: [index, home, old-a]\n---\n# A\n",
            ),
        ]);
        let i204 = codes(&out).iter().filter(|c| *c == "SCOP-I204").count();
        assert_eq!(i204, 2);
        let aliases: Vec<(&str, &str)> = out
            .manifest
            .aliases
            .iter()
            .map(|a| (a.alias.as_str(), a.port.as_str()))
            .collect();
        // Files are processed in sorted path order: `a.md` claims `home` before `index.md`.
        assert_eq!(aliases, vec![("home", "a"), ("old-a", "a")]);
    }

    #[test]
    fn unresolved_role_points_at_its_own_diagnostic() {
        // The implicit-id hint is diagnostic #0, so a hard-coded 0 would be wrong.
        let out = compile_files(&[(
            "index.md",
            "# Root\n\nSee {port}`nowhere` and {eq}`missing`.\n",
        )]);
        let port = &out.ports["index"];
        let BlockKindIR::Paragraph { inlines } = &port.blocks[1].kind else {
            panic!("expected paragraph");
        };
        let mut seen = Vec::new();
        for i in inlines {
            if let InlineIR::Unresolved { diagnostic, .. } = i {
                seen.push(port.diagnostics[*diagnostic as usize].code.clone());
            }
        }
        assert_eq!(seen, vec!["SCOP-R401", "SCOP-R402"]);
    }

    #[test]
    fn implements_unknown_label_has_a_source_span() {
        let mut map_fs = MemoryFiles::new();
        map_fs
            .insert(
                "index.md",
                "---\nid: index\n---\n\n```{anchor} src/lib.rs#step\n:implements: eq-none\n```\n",
            )
            .expect("insert");
        let mut repo_fs = MemoryFiles::new();
        repo_fs
            .insert("src/lib.rs", "pub fn step() {}\n")
            .expect("insert");
        let cfg =
            MapConfig::from_toml_str("format_version = 1\n[map]\ntitle = \"T\"\n").expect("cfg");
        let reg = test_registry();
        let out = compile(&CompileInputs {
            config: &cfg,
            map_files: &map_fs,
            source: &repo_fs,
            registry: &reg,
            mode: CompileMode::Build,
        })
        .expect("compile");
        let d = out
            .diagnostics
            .iter()
            .find(|d| d.code == "SCOP-R402")
            .expect("R402");
        let span = d.span.as_ref().expect("R402 must carry a span (G-5)");
        assert_eq!(span.file, "index.md");
        assert_eq!(span.line, 5);
    }
}
