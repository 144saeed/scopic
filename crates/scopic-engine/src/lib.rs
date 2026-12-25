//! `scopic-engine` — Pure Map Compiler (§1.3, §5, H-01).

pub mod cache;
pub mod compiler;
pub mod error;
pub mod references;
pub mod topology;

pub use cache::{CacheStats, CompileCache};
pub use error::CompileError;
pub use references::{AssetEntry, AssetTable};

use scopic_config::MapConfig;
use scopic_drift::{LockAnchor, LockFile};
use scopic_ir::{DiagnosticIR, MapIR, PortIR, PortId};
use scopic_plugin_api::Registry;
use scopic_source::{MapFileSystem, SourceProvider};
use std::collections::{BTreeMap, BTreeSet};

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
    /// Parsed `scop.lock` (§3.5); `None` → every anchor is unbaselined.
    pub lock: Option<&'a LockFile>,
    /// Memoisation across compiles (`serve`, §10.4); `None` for one-shot commands.
    pub cache: Option<&'a CompileCache>,
}

#[derive(Clone, Debug)]
pub struct CompileOutput {
    pub manifest: MapIR,
    pub ports: BTreeMap<PortId, PortIR>,
    pub assets: AssetTable,
    pub diagnostics: Vec<DiagnosticIR>,
    /// What every resolved anchor resolves to now, as lock entries keyed by anchor
    /// key — the input for `check --baseline/--ack` (§7.7). Broken anchors are absent.
    pub observed: BTreeMap<String, LockAnchor>,
    /// Moved anchors with a suggested new `{anchor}` argument (`check --fix-moved`).
    pub relocations: Vec<Relocation>,
    /// Key of every `{anchor}` in the map, broken ones included: a lock entry whose
    /// key is not here belongs to an anchor that no longer exists (`check --baseline`).
    pub anchor_keys: BTreeSet<String>,
    /// Keys of anchors that resolve at S1 and have no applicable baseline (`serve`
    /// auto-baseline, §7.7).
    pub unbaselined: Vec<String>,
    /// Ports without a frontmatter `id`: map-relative file → implicit id (`--fix-ids`).
    pub implicit_ids: BTreeMap<String, PortId>,
}

/// A Moved anchor (same code as its baseline, found elsewhere, §7.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Relocation {
    /// `<port-id>/<anchor-name>`.
    pub key: String,
    /// Map-relative Port file holding the `{anchor}` directive.
    pub port_file: String,
    /// 1-based line of the directive's opening fence.
    pub line: u32,
    /// The argument as resolved (`file#path`, `file:L1-L9`).
    pub from: String,
    /// The argument that resolves at S1 now.
    pub to: String,
}

/// Pure compilation function turning `(config, map_files, source, registry)` into IR (H-01).
///
/// # Errors
/// Returns [`CompileError`]
///
/// # Panics
/// Panics in debug builds if compiled IR violates structural invariants. on fatal topology/config errors (such as missing root Port).
pub fn compile(inputs: &CompileInputs<'_>) -> Result<CompileOutput, CompileError> {
    let out = compiler::run_compile(inputs);
    if let Some(cache) = inputs.cache {
        cache.end_compile();
    }
    let out = out?;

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
    use scopic_ir::{
        BlockKindIR, DiagnosticIR, DiagramSourceIR, InlineIR, LinkOriginIR, PlotKindIR,
        PortalKindIR, RuntimeKindIR, SandboxTokenIR, SeverityIR,
    };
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
            lock: None,
            cache: None,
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
                let joined: String = slice.lines[0].0.iter().map(|(_, t)| t.as_str()).collect();
                assert_eq!(joined, "pub fn step(x: f64) -> f64 { x * 2.0 }");
                assert_eq!(slice.lines[0].0[0], (1, "pub".to_owned()), "keyword class");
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
            lock: None,
            cache: None,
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
        compile_with_config("format_version = 1\n[map]\ntitle = \"T\"\n", files)
    }

    fn compile_with_config(toml: &str, files: &[(&str, &str)]) -> CompileOutput {
        compile_with_sources(toml, files, &[])
    }

    /// Tests without a `scop.lock` that are not about baselines.
    const UNLOCKED_TOML: &str =
        "format_version = 1\n[map]\ntitle = \"T\"\n[drift]\nunbaselined = \"ignore\"\n";

    fn compile_with_sources(
        toml: &str,
        files: &[(&str, &str)],
        sources: &[(&str, &str)],
    ) -> CompileOutput {
        compile_locked(toml, files, sources, None)
    }

    fn compile_locked(
        toml: &str,
        files: &[(&str, &str)],
        sources: &[(&str, &str)],
        lock: Option<&LockFile>,
    ) -> CompileOutput {
        compile_cached(toml, files, sources, lock, None)
    }

    fn compile_cached(
        toml: &str,
        files: &[(&str, &str)],
        sources: &[(&str, &str)],
        lock: Option<&LockFile>,
        cache: Option<&CompileCache>,
    ) -> CompileOutput {
        let cfg = MapConfig::from_toml_str(toml).expect("config");
        let mut map_fs = MemoryFiles::new();
        for (path, body) in files {
            map_fs.insert(path, body).expect("insert");
        }
        let mut repo_fs = MemoryFiles::new();
        for (path, body) in sources {
            repo_fs.insert(path, body).expect("insert source");
        }
        let reg = test_registry();
        compile(&CompileInputs {
            config: &cfg,
            map_files: &map_fs,
            source: &repo_fs,
            registry: &reg,
            mode: CompileMode::Build,
            lock,
            cache,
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
            lock: None,
            cache: None,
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

    fn diag<'a>(out: &'a CompileOutput, code: &str) -> Vec<&'a DiagnosticIR> {
        out.diagnostics.iter().filter(|d| d.code == code).collect()
    }

    #[test]
    fn unknown_directive_option_is_p103_with_its_line() {
        let out = compile_files(&[(
            "index.md",
            "---\nid: index\n---\n\n```{note}\n:title: T\n:colour: red\nBody.\n```\n",
        )]);
        let p103 = diag(&out, "SCOP-P103");
        assert_eq!(p103.len(), 1, "{:?}", out.diagnostics);
        assert!(p103[0].message.contains(":colour:"));
        assert_eq!(p103[0].span.as_ref().map(|s| s.line), Some(5));
        // The note itself still renders.
        assert!(matches!(
            out.ports["index"].blocks[0].kind,
            BlockKindIR::Admonition { .. }
        ));
    }

    #[test]
    fn renderer_errors_carry_catalogue_codes_once() {
        let out = compile_files(&[(
            "index.md",
            "---\nid: index\n---\n\n```{portal} nowhere\n```\n\n```{figure} ./missing.png\n```\n",
        )]);
        let port = &out.ports["index"];
        let codes_in_blocks: Vec<&str> = port
            .blocks
            .iter()
            .filter_map(|b| match b.kind {
                BlockKindIR::Error { diagnostic } => {
                    Some(port.diagnostics[diagnostic as usize].code.as_str())
                }
                _ => None,
            })
            .collect();
        assert_eq!(codes_in_blocks, vec!["SCOP-R401", "SCOP-P107"]);
        assert_eq!(diag(&out, "SCOP-P104").len(), 0, "{:?}", out.diagnostics);
        assert_eq!(
            diag(&out, "SCOP-P107").len(),
            1,
            "P107 must not be duplicated"
        );
    }

    #[test]
    fn unsupported_myst_is_p105_fallback_but_unknown_directive_is_p102() {
        let out = compile_files(&[(
            "index.md",
            "---\nid: index\n---\n\n```{include} other.md\nraw body\n```\n\n```{bogus}\n```\n\nAn {abbr}`HTML` role.\n",
        )]);
        let port = &out.ports["index"];
        assert!(matches!(port.blocks[0].kind, BlockKindIR::Code { .. }));
        assert!(matches!(port.blocks[1].kind, BlockKindIR::Error { .. }));
        assert_eq!(diag(&out, "SCOP-P105").len(), 2, "{:?}", out.diagnostics);
        assert_eq!(diag(&out, "SCOP-P102").len(), 1);
        assert!(
            diag(&out, "SCOP-P105")
                .iter()
                .all(|d| d.severity == SeverityIR::Warning)
        );
    }

    #[test]
    fn unknown_frontmatter_and_config_keys_warn() {
        let out = compile_with_config(
            "format_version = 1\n[map]\ntitle = \"T\"\n[serve]\nport = 1\n[mystery]\nx = 1\n",
            &[(
                "index.md",
                "---\nid: index\ncolour: red\nexecution: {}\n---\n# R\n",
            )],
        );
        let p108: Vec<&str> = diag(&out, "SCOP-P108")
            .iter()
            .map(|d| d.message.as_str())
            .collect();
        assert_eq!(p108.len(), 2, "{p108:?}");
        let c003 = diag(&out, "SCOP-C003");
        assert_eq!(c003.len(), 1, "[serve] is spec-defined and must not warn");
        assert!(c003[0].message.contains("mystery"));
    }

    #[test]
    fn teleport_portal_and_parent_only_child_get_topology_hints() {
        let out = compile_files(&[
            (
                "index.md",
                "---\nid: index\n---\n\n```{portal} a\n```\n\n```{portal} b\n```\n",
            ),
            ("a.md", "---\nid: a\n---\n# A\n"),
            ("b.md", "---\nid: b\nparent: a\n---\n# B\n"),
        ]);
        let t306 = diag(&out, "SCOP-T306");
        assert_eq!(t306.len(), 1);
        assert_eq!(t306[0].port.as_deref(), Some("index"));
        let t307 = diag(&out, "SCOP-T307");
        assert_eq!(t307.len(), 1);
        assert_eq!(t307[0].port.as_deref(), Some("a"));
        assert_eq!(t307[0].span.as_ref().map(|s| s.file.as_str()), Some("b.md"));
    }

    #[test]
    fn footnotes_are_numbered_by_first_reference() {
        let out = compile_files(&[(
            "index.md",
            "---\nid: index\n---\n\nSee[^b] and[^a] and again[^b].\n\n[^a]: Alpha.\n[^b]: Beta.\n[^c]: Unused.\n",
        )]);
        let port = &out.ports["index"];
        let BlockKindIR::Paragraph { inlines } = &port.blocks[0].kind else {
            panic!("expected paragraph");
        };
        let refs: Vec<u32> = inlines
            .iter()
            .filter_map(|i| match i {
                InlineIR::FootnoteRef { n } => Some(*n),
                _ => None,
            })
            .collect();
        assert_eq!(refs, vec![1, 2, 1], "b is cited first, so b = 1");
        let defs: Vec<(u32, String)> = port
            .footnotes
            .iter()
            .map(|f| {
                let BlockKindIR::Paragraph { inlines } = &f.blocks[0].kind else {
                    panic!("footnote paragraph");
                };
                let InlineIR::Text { text } = &inlines[0] else {
                    panic!("text");
                };
                (f.n, text.clone())
            })
            .collect();
        assert_eq!(
            defs,
            vec![
                (1, "Beta.".to_owned()),
                (2, "Alpha.".to_owned()),
                (3, "Unused.".to_owned())
            ]
        );
    }

    /// §6.5.5: SVG is sanitised into an asset; Mermaid stays source and pulls in its
    /// runtime; dot/d2 without opt-in fall back to code with `SCOP-B604`.
    #[test]
    fn diagrams_sanitise_svg_require_mermaid_and_gate_external_tools() {
        let port = "---\nid: index\n---\n\n\
            ```{diagram} ./flow.svg\n:caption: The *flow*\n:name: fig-flow\n```\n\n\
            :::{diagram}\n:lang: mermaid\ngraph TD\n  A --> B\n:::\n\n\
            ```{diagram} ./seq.mmd\n```\n\n\
            ```{diagram}\n:lang: dot\ndigraph { a -> b }\n```\n\n\
            ```{diagram} ./notes.txt\n```\n";
        let out = compile_files(&[
            ("index.md", port),
            (
                "flow.svg",
                r#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script><rect width="9" height="9"/></svg>"#,
            ),
            ("seq.mmd", "sequenceDiagram\n  A->>B: hi\n"),
        ]);
        let blocks = &out.ports["index"].blocks;
        let BlockKindIR::Diagram {
            source: DiagramSourceIR::Svg { asset },
            caption,
            label,
            ..
        } = &blocks[0].kind
        else {
            panic!("svg diagram: {:?}", blocks[0].kind);
        };
        let svg = String::from_utf8_lossy(&out.assets.entries[&asset.hash].bytes).into_owned();
        assert!(svg.contains("<rect") && !svg.contains("script"), "{svg}");
        assert!(caption.is_some());
        assert_eq!(label.as_deref(), Some("fig-flow"));

        let mermaid: Vec<&str> = blocks
            .iter()
            .filter_map(|b| match &b.kind {
                BlockKindIR::Diagram {
                    source: DiagramSourceIR::Mermaid { code },
                    ..
                } => Some(code.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            mermaid,
            ["graph TD\n  A --> B", "sequenceDiagram\n  A->>B: hi"]
        );
        assert!(
            summary(&out, "index")
                .runtimes
                .contains(&RuntimeKindIR::Mermaid)
        );
        assert!(
            out.manifest
                .runtimes
                .iter()
                .any(|r| r.kind == RuntimeKindIR::Mermaid)
        );

        assert!(matches!(
            &blocks[3].kind,
            BlockKindIR::Code { lang: Some(l), .. } if l == "dot"
        ));
        let b604 = diag(&out, "SCOP-B604");
        assert_eq!(b604.len(), 1, "{b604:?}");
        assert!(b604[0].message.contains("diagram_tools"));
        assert!(
            matches!(&blocks[4].kind, BlockKindIR::Error { .. }),
            "unknown type"
        );
    }

    /// §6.5.3, §11.6: plots are JSON assets; the map ships one Plotly bundle (the
    /// largest any plot needs); `:validates:` adds a cross-link; bad files are B607.
    #[test]
    fn plots_pick_one_plotly_bundle_per_map_and_validate() {
        let big = format!("{{\"data\": [], \"pad\": \"{}\"}}", "x".repeat(5 << 20));
        let out = compile_files(&[
            (
                "index.md",
                "---\nid: index\n---\n\n```{plot} ./line.json\n:validates: other\n:height: 300px\n```\n\n\
                 ```{plot} ./vl.json\n:caption: A *bar* chart\n```\n\n\
                 ```{plot} ./broken.json\n```\n\n```{plot} ./big.json\n```\n\n\
                 ```{plot} ./line.json\n:height: 10px;color:red\n```\n",
            ),
            (
                "other.md",
                "---\nid: other\nparent: index\n---\n\n```{plot} ./heat.json\n```\n",
            ),
            (
                "line.json",
                r#"{"data": [{"x": [1, 2], "y": [3, 4]}, {"type": "bar", "y": [1]}]}"#,
            ),
            (
                "heat.json",
                r#"{"data": [{"type": "heatmap", "z": [[1, 2]]}], "layout": {}}"#,
            ),
            (
                "vl.json",
                r#"{"$schema": "https://vega.github.io/schema/vega-lite/v6.json", "mark": "bar"}"#,
            ),
            ("broken.json", "{ not json"),
            ("big.json", &big),
        ]);
        let blocks = &out.ports["index"].blocks;
        let BlockKindIR::Plot {
            asset,
            plot_kind,
            runtime,
            height,
            ..
        } = &blocks[0].kind
        else {
            panic!("plot: {:?}", blocks[0].kind);
        };
        assert_eq!(
            (*plot_kind, *runtime, height.as_str()),
            (PlotKindIR::Plotly, RuntimeKindIR::PlotlyBasic, "300px")
        );
        assert_eq!(out.assets.entries[&asset.hash].mime, "application/json");
        assert!(matches!(
            &blocks[1].kind,
            BlockKindIR::Plot { plot_kind: PlotKindIR::VegaLite, runtime: RuntimeKindIR::Vega, height, .. }
                if height == "420px"
        ));
        assert_eq!(diag(&out, "SCOP-B607").len(), 2, "broken and too big");
        assert!(matches!(&blocks[2].kind, BlockKindIR::Error { .. }));
        assert!(matches!(&blocks[3].kind, BlockKindIR::Error { .. }));
        assert!(
            matches!(&blocks[4].kind, BlockKindIR::Error { .. }),
            "CSS injection"
        );

        let kinds: Vec<RuntimeKindIR> = out.manifest.runtimes.iter().map(|r| r.kind).collect();
        assert_eq!(kinds, [RuntimeKindIR::PlotlyCartesian, RuntimeKindIR::Vega]);
        assert_eq!(summary(&out, "index").runtimes, kinds);
        assert_eq!(
            summary(&out, "other").runtimes,
            [RuntimeKindIR::PlotlyCartesian]
        );

        let validates: Vec<_> = out
            .manifest
            .cross_links
            .iter()
            .filter(|l| l.link_type == scopic_ir::LinkTypeIR::Validates)
            .collect();
        assert_eq!(validates.len(), 1);
        assert_eq!(
            (validates[0].from.as_str(), validates[0].to.as_str()),
            ("index", "other")
        );
        assert!(matches!(
            validates[0].origin,
            LinkOriginIR::Validates { .. }
        ));
    }

    /// §6.5.4, §14.4: embeds keep `allow-scripts`, may add popups/downloads only, and
    /// warn about network resources (B608) and inline handlers (B610).
    #[test]
    fn embeds_are_sandboxed_and_warn_about_network_and_handlers() {
        let out = compile_files(&[
            (
                "index.md",
                "---\nid: index\n---\n\n```{embed} ./demo.html\n:allow: popups, downloads\n:caption: Demo\n```\n\n\
                 ```{embed} ./demo.html\n:allow: same-origin\n```\n\n```{embed} ./net.html\n```\n",
            ),
            (
                "demo.html",
                "<p>x</p>\r\n<script>\r\nlet a = 1;\r\n</script>\n",
            ),
            (
                "net.html",
                "<script src=\"https://cdn.example/x.js\"></script><button onclick=\"go()\">go</button>",
            ),
        ]);
        let blocks = &out.ports["index"].blocks;
        let BlockKindIR::Embed {
            asset,
            sandbox,
            height,
            ..
        } = &blocks[0].kind
        else {
            panic!("embed: {:?}", blocks[0].kind);
        };
        assert_eq!(
            sandbox,
            &[
                SandboxTokenIR::AllowScripts,
                SandboxTokenIR::AllowPopups,
                SandboxTokenIR::AllowDownloads
            ]
        );
        assert_eq!(height, "480px");
        let html = String::from_utf8_lossy(&out.assets.entries[&asset.hash].bytes).into_owned();
        assert!(
            !html.contains('\r'),
            "line endings normalised for CSP hashes"
        );
        assert!(
            matches!(&blocks[1].kind, BlockKindIR::Error { .. }),
            "same-origin refused"
        );
        assert_eq!(diag(&out, "SCOP-B608").len(), 1);
        assert_eq!(diag(&out, "SCOP-B610").len(), 1);
    }

    /// D-12 (§6.5.5a): diagram portals are containment edges (canonical parent, no
    /// auto card), carry cards, and report T309–T312.
    #[test]
    fn diagram_portals_are_containment_edges_with_checks() {
        let out = compile_files(&[
            (
                "index.md",
                "---\nid: index\n---\n\n\
                 :::{diagram}\n:lang: mermaid\n\
                 :portals: assemble -> asm, solve -> solver, ghost -> asm, ext -> nowhere, assemble -> solver\n\
                 flowchart LR\n  assemble[Assemble] --> solve((Solve))\n  solve --> ext\n  click solve \"https://x\"\n:::\n\n\
                 ```{diagram} ./arch.svg\n:portals: box-a -> asm\n```\n\n\
                 :::{diagram}\n:lang: mermaid\n:portals: A -> solver\nsequenceDiagram\n  A->>B: hi\n:::\n",
            ),
            ("asm.md", "---\nid: asm\ntitle: Assembly\n---\nK.\n"),
            ("solver.md", "---\nid: solver\ntitle: Solver\n---\nSolve.\n"),
            (
                "arch.svg",
                r#"<svg xmlns="http://www.w3.org/2000/svg"><g id="box-a"><rect width="9" height="9"/></g></svg>"#,
            ),
        ]);
        let blocks = &out.ports["index"].blocks;
        let BlockKindIR::Diagram {
            source: DiagramSourceIR::Mermaid { code },
            portals,
            ..
        } = &blocks[0].kind
        else {
            panic!("diagram: {:?}", blocks[0].kind);
        };
        let pairs: Vec<(&str, &str)> = portals
            .iter()
            .map(|p| (p.node.as_str(), p.card.target.as_str()))
            .collect();
        assert_eq!(pairs, [("assemble", "asm"), ("solve", "solver")]);
        assert!(portals.iter().all(|p| p.card.kind == PortalKindIR::Child));
        assert_eq!(
            portals[0].card.title,
            [InlineIR::Text {
                text: "Assembly".to_owned()
            }]
        );
        assert!(!code.contains("click"), "click lines are stripped");

        let BlockKindIR::Diagram {
            portals: svg_portals,
            ..
        } = &blocks[1].kind
        else {
            panic!("svg diagram");
        };
        assert_eq!(svg_portals.len(), 1);

        assert_eq!(
            diag(&out, "SCOP-T309").len(),
            2,
            "ghost node, duplicate node"
        );
        assert_eq!(diag(&out, "SCOP-T310").len(), 1, "unknown Port");
        assert_eq!(diag(&out, "SCOP-T311").len(), 1, "sequence diagram");
        assert_eq!(diag(&out, "SCOP-T312").len(), 1, "click line");
        assert!(
            diag(&out, "SCOP-T307").is_empty(),
            "children are placed: no auto cards"
        );
        assert!(
            !blocks
                .iter()
                .any(|b| matches!(&b.kind, BlockKindIR::PortalGrid { .. })),
            "no auto-card grid"
        );
        assert_eq!(summary(&out, "asm").parent.as_deref(), Some("index"));
        assert_eq!(summary(&out, "solver").parent.as_deref(), Some("index"));
    }

    #[test]
    fn html_block_is_sanitised_as_one_unit() {
        let out = compile_files(&[(
            "index.md",
            "---\nid: index\n---\n\n<div>\n<p>Hello <b>there</b></p>\n</div>\n",
        )]);
        let port = &out.ports["index"];
        assert_eq!(port.blocks.len(), 1, "{:?}", port.blocks);
        let BlockKindIR::Html { sanitized } = &port.blocks[0].kind else {
            panic!("expected one html block");
        };
        assert!(sanitized.starts_with("<div>") && sanitized.trim_end().ends_with("</div>"));
        assert!(sanitized.contains("<p>Hello <b>there</b></p>"));
        assert_eq!(diag(&out, "SCOP-P106").len(), 0, "nothing was removed");
    }

    #[test]
    fn inline_html_keeps_its_content_and_reports_only_real_removals() {
        let out = compile_files(&[(
            "index.md",
            "---\nid: index\n---\n\nA <abbr title=\"Rust\">rs *x*</abbr> and <b onclick=\"evil()\">bold</b>.\n",
        )]);
        let port = &out.ports["index"];
        let BlockKindIR::Paragraph { inlines } = &port.blocks[0].kind else {
            panic!("expected paragraph");
        };
        let html: Vec<&str> = inlines
            .iter()
            .filter_map(|i| match i {
                InlineIR::Html { sanitized } => Some(sanitized.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(
            html,
            vec![r#"<abbr title="Rust">rs <em>x</em></abbr>"#, "<b>bold</b>"]
        );
        let p106 = diag(&out, "SCOP-P106");
        assert_eq!(p106.len(), 1, "only the onclick removal is reported");
    }

    fn summary<'a>(out: &'a CompileOutput, id: &str) -> &'a scopic_ir::PortSummaryIR {
        out.manifest
            .ports
            .iter()
            .find(|p| p.id == id)
            .expect("port summary")
    }

    #[test]
    fn cycle_is_cut_on_the_cycle_not_on_the_path_into_it() {
        // `a` (smallest id) only leads into the cycle m → z → m; it must stay under `m`.
        let out = compile_files(&[
            ("index.md", "---\nid: index\n---\n# Root\n"),
            ("a.md", "---\nid: a\nparent: m\n---\n# A\n"),
            ("m.md", "---\nid: m\nparent: z\n---\n# M\n"),
            ("z.md", "---\nid: z\nparent: m\n---\n# Z\n"),
        ]);
        let t303 = diag(&out, "SCOP-T303");
        assert_eq!(t303.len(), 1, "{t303:?}");
        assert_eq!(t303[0].port.as_deref(), Some("m"));
        assert!(t303[0].message.contains("m → z → m"), "{}", t303[0].message);
        assert_eq!(summary(&out, "a").parent.as_deref(), Some("m"));
        assert_eq!(summary(&out, "m").parent.as_deref(), Some("index"));
        let t304 = diag(&out, "SCOP-T304");
        assert_eq!(t304.len(), 1);
        assert_eq!(t304[0].port.as_deref(), Some("m"));
    }

    #[test]
    fn auto_cards_are_ordered_by_group_order_title_id() {
        let out = compile_files(&[
            ("index.md", "---\nid: index\n---\n# Root\n"),
            ("x1.md", "---\nid: x1\ntitle: Beta\nparent: index\n---\n"),
            ("x2.md", "---\nid: x2\ntitle: Alpha\nparent: index\n---\n"),
            (
                "x3.md",
                "---\nid: x3\ntitle: Zulu\norder: 1\nparent: index\n---\n",
            ),
            (
                "x4.md",
                "---\nid: x4\ntitle: Omega\ngroup: G\nparent: index\n---\n",
            ),
        ]);
        let expected = ["x4", "x3", "x2", "x1"];
        assert_eq!(summary(&out, "index").children, expected);
        let cards: Vec<(&str, Option<&str>)> = out.ports["index"]
            .blocks
            .iter()
            .filter_map(|b| match &b.kind {
                BlockKindIR::PortalGrid { cards } => Some(cards),
                _ => None,
            })
            .flatten()
            .map(|c| (c.target.as_str(), c.group.as_deref()))
            .collect();
        assert_eq!(
            cards,
            vec![("x4", Some("G")), ("x3", None), ("x2", None), ("x1", None)]
        );
    }

    #[test]
    fn teleport_card_links_name_a_block_that_exists_after_grid_merge() {
        // Two adjacent portal grids merge into one; the teleport card sits in the second.
        let out = compile_files(&[
            (
                "index.md",
                "---\nid: index\n---\n\n```{portal} a\n```\n\n```{portal} b\n```\n",
            ),
            ("a.md", "---\nid: a\n---\n# A\n"),
            ("b.md", "---\nid: b\nparent: a\n---\n# B\n"),
        ]);
        let block_ids: Vec<&str> = out.ports["index"]
            .blocks
            .iter()
            .map(|b| b.id.as_str())
            .collect();
        let teleports: Vec<&str> = out
            .manifest
            .cross_links
            .iter()
            .filter_map(|l| match &l.origin {
                LinkOriginIR::TeleportCard { block } => Some(block.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(teleports.len(), 1);
        assert!(
            block_ids.contains(&teleports[0]),
            "{teleports:?} not in {block_ids:?}"
        );
    }

    #[test]
    fn undefined_footnote_is_r402_and_takes_no_number() {
        let out = compile_files(&[(
            "index.md",
            "---\nid: index\n---\n\nFirst[^missing] then[^a].\n\n[^a]: Alpha.\n",
        )]);
        let r402 = diag(&out, "SCOP-R402");
        assert_eq!(r402.len(), 1);
        assert_eq!(r402[0].span.as_ref().map(|s| (s.line, s.col)), Some((5, 6)));
        let BlockKindIR::Paragraph { inlines } = &out.ports["index"].blocks[0].kind else {
            panic!("paragraph");
        };
        assert!(
            inlines
                .iter()
                .any(|i| matches!(i, InlineIR::FootnoteRef { n: 1 }))
        );
        assert_eq!(out.ports["index"].footnotes[0].n, 1);
    }

    #[test]
    fn duplicate_anchor_name_in_a_port_is_a511() {
        // ruff after `scopic init`: `Args` from two files under one Port shared one
        // lock entry and stayed "unbaselined" (A504) forever.
        let out = compile_with_sources(
            "format_version = 1\n[map]\ntitle = \"T\"\n",
            &[(
                "index.md",
                "---\nid: index\n---\n\n```{anchor} src/a.rs#Args\n```\n\n```{anchor} src/b.rs#Args\n```\n\n```{anchor} src/b.rs#Args\n:name: b-args\n```\n",
            )],
            &[
                ("src/a.rs", "pub struct Args;\n"),
                ("src/b.rs", "pub struct Args;\n"),
            ],
        );
        let a511 = diag(&out, "SCOP-A511");
        assert_eq!(a511.len(), 1, "{:?}", out.diagnostics);
        assert_eq!(a511[0].severity, SeverityIR::Error);
        assert!(a511[0].message.contains("`Args`"));
        assert_eq!(a511[0].span.as_ref().map(|s| s.line), Some(8));
    }

    #[test]
    fn ambiguous_anchor_is_a505_with_candidates_and_tilde_n_picks_by_position() {
        let out = compile_with_sources(
            "format_version = 1\n[map]\ntitle = \"T\"\n",
            &[(
                "index.md",
                "---\nid: index\n---\n\n```{anchor} src/a.rs#step\n```\n\n```{anchor} src/a.rs#step~2\n:name: second\n```\n\n```{anchor} src/a.rs#step~5\n:name: fifth\n```\n\n```{anchor} src/a.rs#B.step\n:name: qualified\n```\n",
            )],
            &[(
                "src/a.rs",
                "struct A;\nimpl A { fn step(&self) {} }\nstruct B;\nimpl B { fn step(&self) {} }\n",
            )],
        );
        let a505 = diag(&out, "SCOP-A505");
        assert_eq!(a505.len(), 1, "{:?}", out.diagnostics);
        assert!(
            a505[0].message.contains("src/a.rs:2 A.step")
                && a505[0].message.contains("src/a.rs:4 B.step")
        );
        assert_eq!(a505[0].related.len(), 2);
        assert_eq!(diag(&out, "SCOP-A512").len(), 1);
        assert!(
            diag(&out, "SCOP-A501")[0]
                .message
                .contains("`~5` but only 2")
        );

        let slices: Vec<(String, Option<u32>)> = out.ports["index"]
            .blocks
            .iter()
            .filter_map(|b| match &b.kind {
                BlockKindIR::Anchor(anchor) => Some((
                    anchor.name.clone(),
                    anchor.slice.as_ref().map(|s| s.start_line),
                )),
                _ => None,
            })
            .collect();
        assert_eq!(
            slices,
            vec![
                ("step".to_owned(), None),
                ("second".to_owned(), Some(4)),
                ("fifth".to_owned(), None),
                ("qualified".to_owned(), Some(4)),
            ]
        );
    }

    #[test]
    fn cpp_and_fortran_anchors_resolve_end_to_end() {
        let out = compile_with_sources(
            UNLOCKED_TOML,
            &[(
                "index.md",
                "---\nid: index\n---\n\n```{anchor} src/foo.cpp#ns::Foo::bar\n```\n\n```{anchor} src/phys.f90#physics%state%advance\n```\n",
            )],
            &[
                (
                    "src/foo.cpp",
                    "namespace ns { class Foo { void bar(); }; }\nvoid ns::Foo::bar() {\n  // body\n}\n",
                ),
                (
                    "src/phys.f90",
                    "module Physics\n type :: State\n contains\n  procedure :: Advance => adv\n end type State\ncontains\n subroutine adv(s)\n  class(State) :: s\n end subroutine adv\nend module Physics\n",
                ),
            ],
        );
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        let anchors: Vec<_> = out.ports["index"]
            .blocks
            .iter()
            .filter_map(|b| match &b.kind {
                BlockKindIR::Anchor(a) => Some((
                    a.name.clone(),
                    a.slice.as_ref().and_then(|s| s.lang.clone()),
                    a.slice.as_ref().map(|s| (s.start_line, s.end_line)),
                )),
                _ => None,
            })
            .collect();
        assert_eq!(
            anchors,
            vec![
                ("bar".to_owned(), Some("cpp".to_owned()), Some((2, 4))),
                (
                    "advance".to_owned(),
                    Some("fortran".to_owned()),
                    Some((7, 9))
                ),
            ]
        );
    }

    fn anchors_of(out: &CompileOutput, port: &str) -> Vec<scopic_ir::AnchorIR> {
        out.ports[port]
            .blocks
            .iter()
            .filter_map(|b| match &b.kind {
                BlockKindIR::Anchor(a) => Some((**a).clone()),
                _ => None,
            })
            .collect()
    }

    fn joined(line: &scopic_ir::HlLineIR) -> String {
        line.0.iter().map(|(_, t)| t.as_str()).collect()
    }

    const SOLVER_PY: &str = "import math\n\n\ndef step(u, dt):\n    \"\"\"Advance.\"\"\"\n    return u + dt\n\n\ndef norm(u):\n    return math.sqrt(u)\n";

    #[test]
    fn region_and_file_anchors_resolve_with_context_and_highlighting() {
        let out = compile_with_sources(
            UNLOCKED_TOML,
            &[(
                "index.md",
                "---\nid: index\n---\n\n```{anchor} src/solver.py:L9-L10\n```\n\n```{anchor} src/solver.py:L4\n:context: 1\n:name: step-head\n```\n\n```{anchor} src/solver.py\n```\n\n```{anchor} notes/plan.txt\n:lang: python\n```\n\n```{anchor} src/solver.py:L9-L99\n:name: bad\n```\n",
            )],
            &[
                ("src/solver.py", SOLVER_PY),
                ("notes/plan.txt", "def todo():\n    pass\n"),
            ],
        );
        let anchors = anchors_of(&out, "index");
        let summary: Vec<_> = anchors
            .iter()
            .map(|a| {
                (
                    a.name.as_str(),
                    a.slice
                        .as_ref()
                        .map(|s| (s.lang.clone(), s.start_line, s.end_line, s.lines.len())),
                )
            })
            .collect();
        assert_eq!(
            summary,
            vec![
                ("solver-L9", Some((Some("python".to_owned()), 9, 10, 2))),
                ("step-head", Some((Some("python".to_owned()), 3, 5, 3))),
                ("solver", Some((Some("python".to_owned()), 1, 10, 10))),
                ("plan", Some((Some("python".to_owned()), 1, 2, 2))),
                ("bad", None),
            ]
        );
        let region = anchors[0].slice.as_ref().expect("region slice");
        assert_eq!(joined(&region.lines[0]), "def norm(u):");
        assert_eq!(region.lines[0].0[0], (1, "def".to_owned()));
        let plan = anchors[3].slice.as_ref().expect(":lang: override");
        assert_eq!(plan.lines[0].0[0], (1, "def".to_owned()));
        assert_eq!(anchors[4].drift.state, scopic_ir::DriftStateIR::Broken);
        assert_eq!(codes(&out), vec!["SCOP-A509".to_owned()]);
    }

    #[test]
    fn code_blocks_are_highlighted_and_anchor_display_options_apply() {
        let out = compile_with_sources(
            UNLOCKED_TOML,
            &[(
                "index.md",
                "---\nid: index\n---\n\n```rust\nlet x = 1;\n```\n\n```{code-block} py\n:emphasize-lines: 2\nx = 1\nreturn x\n```\n\n```text\nplain\n```\n\n```{anchor} src/solver.py#step\n:collapse: signature\n:emphasize-lines: 2-3\n```\n",
            )],
            &[("src/solver.py", SOLVER_PY)],
        );
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        let codes: Vec<_> = out.ports["index"]
            .blocks
            .iter()
            .filter_map(|b| match &b.kind {
                BlockKindIR::Code {
                    lines, emphasize, ..
                } => Some((lines[0].0[0].clone(), emphasize.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(
            codes,
            vec![
                ((1, "let".to_owned()), vec![]),
                ((9, "x".to_owned()), vec![2]),
                ((0, "plain".to_owned()), vec![]),
            ]
        );
        let anchor = &anchors_of(&out, "index")[0];
        assert_eq!(anchor.collapse, scopic_ir::CollapseIR::Signature);
        let slice = anchor.slice.as_ref().expect("slice");
        assert_eq!((slice.start_line, slice.end_line), (4, 6));
        assert_eq!(slice.signature_lines, Some(1));
        assert_eq!(slice.emphasize, vec![2, 3]);
        assert_eq!(
            slice.lines[1].0,
            vec![
                (0, "    ".to_owned()),
                (4, "\"\"\"Advance.\"\"\"".to_owned())
            ]
        );
    }

    const DRIFT_TOML: &str = "format_version = 1\n[map]\ntitle = \"T\"\n";
    const DRIFT_PORT: &str = "---\nid: index\n---\n\n```{anchor} src/m.py#Model.rhs\n```\n\n```{anchor} src/m.py:L1-L2\n:name: head\n```\n\n```{anchor} notes.txt\n```\n";
    const DRIFT_PY: &str = "import math\nSCALE = 2\n\n\nclass Model:\n    def rhs(self, u):\n        \"\"\"Right-hand side.\"\"\"\n        return SCALE * u\n";

    fn drift_states(out: &CompileOutput) -> Vec<(String, scopic_ir::DriftStateIR, bool)> {
        anchors_of(out, "index")
            .into_iter()
            .map(|a| (a.name, a.drift.state, a.drift.baselined))
            .collect()
    }

    /// §7.4 comparison after S1: unbaselined → A504; same normalised hash → Fresh
    /// (reformatting, comments, line shifts); different hash → Changed + A502.
    #[test]
    fn baselines_drive_fresh_changed_and_unbaselined() {
        use scopic_ir::DriftStateIR::{Changed, Fresh};
        let files = [("index.md", DRIFT_PORT)];
        let sources = [("src/m.py", DRIFT_PY), ("notes.txt", "todo\n")];

        let first = compile_with_sources(DRIFT_TOML, &files, &sources);
        assert_eq!(codes(&first), vec!["SCOP-A504"; 3]);
        assert_eq!(
            first.observed.keys().collect::<Vec<_>>(),
            vec!["index/head", "index/notes", "index/rhs"]
        );
        let rhs = &first.observed["index/rhs"];
        assert_eq!(
            (rhs.target.as_str(), rhs.path.as_deref(), rhs.lines),
            ("src/m.py#Model.rhs", Some("Model.rhs"), [6, 8])
        );
        assert_eq!(first.observed["index/head"].target, "src/m.py:L1-L2");
        let lock = LockFile {
            anchors: first.observed.clone(),
            scaffold: Vec::new(),
        };

        // Reformat + comment + docstring edit + lines shifted: still Fresh.
        let reformatted = format!(
            "# header\n\n{}",
            DRIFT_PY
                .replace(
                    "\"\"\"Right-hand side.\"\"\"",
                    "\"\"\"RHS (edited).\"\"\"  # note"
                )
                .replace("SCALE * u", "SCALE*u")
        );
        let same = compile_locked(
            DRIFT_TOML,
            &files,
            &[("src/m.py", &reformatted), ("notes.txt", "todo  \r\n")],
            Some(&lock),
        );
        let rhs_state = drift_states(&same)
            .into_iter()
            .find(|(n, ..)| n == "rhs")
            .expect("rhs");
        assert_eq!(rhs_state, ("rhs".to_owned(), Fresh, true));
        // The region's two lines moved down by two (S4 sliding window) → Moved.
        assert_eq!(codes(&same), vec!["SCOP-A503"]);

        // Body edit → Changed with the current code as related span.
        let edited = compile_locked(
            DRIFT_TOML,
            &files,
            &[
                ("src/m.py", &DRIFT_PY.replace("SCALE * u", "SCALE * u + 1")),
                ("notes.txt", "done\n"),
            ],
            Some(&lock),
        );
        assert_eq!(
            drift_states(&edited),
            vec![
                ("rhs".to_owned(), Changed, true),
                ("head".to_owned(), Fresh, true),
                ("notes".to_owned(), Changed, true),
            ]
        );
        assert_eq!(codes(&edited), vec!["SCOP-A502", "SCOP-A502"]);
        let a502 = &edited.diagnostics[0];
        assert_eq!(a502.severity, SeverityIR::Warning);
        assert_eq!(a502.related[0].file, "src/m.py");
        assert_eq!(a502.related[0].line, 6);
    }

    #[test]
    fn unbaselined_severity_follows_drift_config() {
        let files = [("index.md", DRIFT_PORT)];
        let sources = [("src/m.py", DRIFT_PY), ("notes.txt", "x\n")];
        let strict = compile_with_sources(
            &format!("{DRIFT_TOML}[drift]\nunbaselined = \"error\"\n"),
            &files,
            &sources,
        );
        assert!(
            strict
                .diagnostics
                .iter()
                .all(|d| d.code == "SCOP-A504" && d.severity == SeverityIR::Error)
        );
        assert_eq!(strict.diagnostics.len(), 3);
        let quiet = compile_with_sources(UNLOCKED_TOML, &files, &sources);
        assert!(quiet.diagnostics.is_empty(), "{:?}", quiet.diagnostics);
        assert_eq!(quiet.observed.len(), 3, "observed even when not reported");
    }

    const SCENARIO_SOLVER: &str = "def helper(x):\n    return x * 2\n\n\nclass Solver:\n    def step(self, u):\n        # explicit Euler\n        return u + 0.1 * u\n";
    const SCENARIO_PORT: &str = "---\nid: index\n---\n\n```{anchor} src/solver.py#Solver.step\n```\n\n```{anchor} src/solver.py:L1-L2\n:name: helper\n```\n";

    /// Expected outcome of one drift scenario.
    struct Expect {
        step: scopic_ir::DriftStateIR,
        step_to: Option<(&'static str, &'static str)>,
        helper: scopic_ir::DriftStateIR,
        codes: &'static [&'static str],
    }

    fn scenario(lock: &LockFile, label: &str, sources: &[(&str, &str)], want: &Expect) {
        let out = compile_locked(
            DRIFT_TOML,
            &[("index.md", SCENARIO_PORT)],
            sources,
            Some(lock),
        );
        let anchors = anchors_of(&out, "index");
        let step = &anchors[0];
        assert_eq!(step.drift.state, want.step, "{label}: step state");
        assert_eq!(
            step.drift
                .relocated_to
                .as_ref()
                .map(|r| (r.file.as_str(), r.path.as_str())),
            want.step_to,
            "{label}: step relocation"
        );
        assert_eq!(anchors[1].drift.state, want.helper, "{label}: helper state");
        assert_eq!(codes(&out), want.codes, "{label}: diagnostics");
    }

    /// The drift scenario suite (§17.1): each edit of the baselined sources yields
    /// the documented state, relocation and diagnostics.
    #[test]
    fn drift_scenarios() {
        use scopic_ir::DriftStateIR::{Broken, Changed, Fresh, Moved};
        let solver = SCENARIO_SOLVER;
        let baseline = compile_with_sources(
            DRIFT_TOML,
            &[("index.md", SCENARIO_PORT)],
            &[("src/solver.py", solver)],
        );
        let lock = LockFile {
            anchors: baseline.observed.clone(),
            scaffold: Vec::new(),
        };
        let quiet = |step, step_to, codes| Expect {
            step,
            step_to,
            helper: Fresh,
            codes,
        };
        let path = "src/solver.py";
        let method =
            "    def step(self, u):\n        # explicit Euler\n        return u + 0.1 * u\n";

        scenario(
            &lock,
            "unchanged",
            &[(path, solver)],
            &quiet(Fresh, None, &[]),
        );
        let reformatted = solver
            .replace("u + 0.1 * u", "u+0.1*u")
            .replace("# explicit Euler", "# forward Euler, first order");
        scenario(
            &lock,
            "reformat + comment",
            &[(path, &reformatted)],
            &quiet(Fresh, None, &[]),
        );
        let edited = solver.replace("0.1 * u", "0.2 * u");
        scenario(
            &lock,
            "body edit",
            &[(path, &edited)],
            &quiet(Changed, None, &["SCOP-A502"]),
        );
        let renamed = solver.replace("def step(", "def advance(");
        let to = Some((path, "Solver.advance"));
        scenario(
            &lock,
            "rename (S3)",
            &[(path, &renamed)],
            &quiet(Moved, to, &["SCOP-A503"]),
        );
        let top_level = solver.replace(
            &format!("class Solver:\n{method}"),
            "def step(self, u):\n    # explicit Euler\n    return u + 0.1 * u\n",
        );
        let to = Some((path, "step"));
        scenario(
            &lock,
            "to module scope (S2)",
            &[(path, &top_level)],
            &quiet(Moved, to, &["SCOP-A503"]),
        );
        let helper_only = "def helper(x):\n    return x * 2\n";
        let to = Some(("src/numerics/euler.py", "Solver.step"));
        scenario(
            &lock,
            "move file (S3)",
            &[(path, helper_only), ("src/numerics/euler.py", solver)],
            &quiet(Moved, to, &["SCOP-A503"]),
        );
        let deleted = solver.replace(method, "    pass\n");
        scenario(
            &lock,
            "delete",
            &[(path, &deleted)],
            &quiet(Broken, None, &["SCOP-A501"]),
        );
        let duplicated = format!(
            "{}\n\nclass Other:\n    def run(self, u):\n        return u + 0.1 * u\n\n\nclass Third:\n    def go(self, u):\n        return u + 0.1 * u\n",
            solver.replace("def step(", "def stepped(")
        );
        scenario(
            &lock,
            "duplicate body",
            &[(path, &duplicated)],
            &quiet(Broken, None, &["SCOP-A508"]),
        );
        let shifted = format!("import math\n\n\n{solver}");
        let region_moved = Expect {
            step: Fresh,
            step_to: None,
            helper: Moved,
            codes: &["SCOP-A503"],
        };
        scenario(&lock, "region shift", &[(path, &shifted)], &region_moved);
    }

    /// Broken with a stale slice; candidates for A508; `--ack` of a move (S1b) is Fresh.
    #[test]
    fn drift_details_stale_candidates_and_acked_moves() {
        use scopic_ir::DriftStateIR::{Fresh, Moved};
        let src = "def a():\n    return 1\n\n\ndef b():\n    return 2\n";
        let port = "---\nid: index\n---\n\n```{anchor} m.py#b\n```\n";
        let files = [("index.md", port)];
        let base = compile_with_sources(DRIFT_TOML, &files, &[("m.py", src)]);
        let lock = LockFile {
            anchors: base.observed.clone(),
            scaffold: Vec::new(),
        };

        // Deleted: Broken, last-known lines shown as a stale slice.
        let gone = compile_locked(
            DRIFT_TOML,
            &files,
            &[("m.py", "def a():\n    return 1\n\n\n\n\n")],
            Some(&lock),
        );
        let anchor = &anchors_of(&gone, "index")[0];
        let stale = anchor.slice.as_ref().expect("stale slice");
        assert!(stale.stale);
        assert_eq!((stale.start_line, stale.end_line), (5, 6));
        assert!(gone.observed.is_empty(), "Broken anchors are never ackable");

        // Two copies of the body: candidates in source order.
        let twice = "def x():\n    return 2\n\n\ndef y():\n    return 2\n";
        let dup = compile_locked(DRIFT_TOML, &files, &[("m.py", twice)], Some(&lock));
        let anchor = &anchors_of(&dup, "index")[0];
        let cands: Vec<_> = anchor
            .drift
            .candidates
            .iter()
            .map(|c| (c.path.as_str(), c.start_line))
            .collect();
        assert_eq!(cands, vec![("x", 1), ("y", 5)]);
        assert_eq!(dup.diagnostics[0].related.len(), 2);

        // Renamed b → c: Moved; acknowledging records file+path, and the next
        // compile resolves at the acknowledged location (S1b) as Fresh.
        let renamed = src.replace("def b()", "def c()");
        let moved = compile_locked(DRIFT_TOML, &files, &[("m.py", &renamed)], Some(&lock));
        assert_eq!(anchors_of(&moved, "index")[0].drift.state, Moved);
        assert!(
            moved.diagnostics[0]
                .help
                .as_deref()
                .is_some_and(|h| h.contains("--fix-moved")),
            "{:?}",
            moved.diagnostics
        );
        let entry = &moved.observed["index/b"];
        assert_eq!(
            (entry.path.as_deref(), entry.target.as_str()),
            (Some("c"), "m.py#b")
        );
        let acked = LockFile {
            anchors: moved.observed.clone(),
            scaffold: Vec::new(),
        };
        let after = compile_locked(DRIFT_TOML, &files, &[("m.py", &renamed)], Some(&acked));
        assert_eq!(anchors_of(&after, "index")[0].drift.state, Fresh);
        assert!(after.diagnostics.is_empty(), "{:?}", after.diagnostics);

        // Editing the `{anchor}` argument makes the old entry not apply (A504).
        let retarget = "---\nid: index\n---\n\n```{anchor} m.py#a\n:name: b\n```\n";
        let out = compile_locked(
            DRIFT_TOML,
            &[("index.md", retarget)],
            &[("m.py", src)],
            Some(&lock),
        );
        assert_eq!(codes(&out), vec!["SCOP-A504"]);
        assert!(out.diagnostics[0].message.contains("records `m.py#b`"));
    }

    /// `[drift].show_in_bundle = false` hides badges in bundles, never while editing.
    #[test]
    fn show_drift_follows_config_in_bundles_and_is_always_on_in_dev() {
        let cfg =
            MapConfig::from_toml_str(&format!("{DRIFT_TOML}[drift]\nshow_in_bundle = false\n"))
                .expect("config");
        let mut map_fs = MemoryFiles::new();
        map_fs
            .insert("index.md", "---\nid: index\n---\n# Root\n")
            .expect("insert");
        let reg = test_registry();
        let show = |mode| {
            compile(&CompileInputs {
                config: &cfg,
                map_files: &map_fs,
                source: &MemoryFiles::new(),
                registry: &reg,
                mode,
                lock: None,
                cache: None,
            })
            .expect("compile")
            .manifest
            .map
            .show_drift
        };
        assert!(!show(CompileMode::Build));
        assert!(show(CompileMode::Dev));
    }

    /// Everything a compile produces, as one comparable string.
    fn fingerprint(out: &CompileOutput) -> String {
        let ports: Vec<_> = out.ports.values().collect();
        let observed: Vec<_> = out
            .observed
            .values()
            .map(|a| {
                (
                    &a.key,
                    &a.file,
                    &a.path,
                    a.lines,
                    &a.body_hash,
                    &a.region_hash,
                )
            })
            .collect();
        format!(
            "{}\n{}\n{:?}\n{:?}\n{:?}\n{:?}",
            serde_json::to_string(&out.manifest).expect("manifest"),
            serde_json::to_string(&ports).expect("ports"),
            out.diagnostics,
            observed,
            out.relocations,
            out.unbaselined,
        )
    }

    /// §10.4 / §17.2: for a sequence of edits (Port prose, anchored code, a moved
    /// symbol, a removed file, a revert), compiling with one shared cache gives
    /// byte-identical output to a cold compile, and the cache only keeps entries the
    /// latest compile used.
    #[test]
    fn incremental_equals_cold_over_an_edit_sequence() {
        let base_py = "import math\n\n\nclass Model:\n    def rhs(self, u):\n        \"\"\"Right-hand side.\"\"\"\n        return 2 * u\n\n\ndef norm(u):\n    return math.sqrt(u)\n";
        let base_rs = "pub struct Solver;\n\nimpl Solver {\n    pub fn step(&self, x: f64) -> f64 {\n        x * 0.5\n    }\n}\n";
        let index = "---\nid: index\n---\n# Root\n\n```{anchor} src/m.py#Model.rhs\n```\n\n```{anchor} src/lib.rs#Solver.step\n```\n\nSee {sym}`src/m.py#norm`.\n";
        let child = "---\nid: child\nparent: index\n---\n# Child\n\n```{anchor} src/m.py:L10-L11\n:name: norm-region\n```\n\n```python\nx = 1\n```\n";
        let lock = {
            let first = compile_with_sources(
                DRIFT_TOML,
                &[("index.md", index), ("child.md", child)],
                &[("src/m.py", base_py), ("src/lib.rs", base_rs)],
            );
            LockFile {
                anchors: first.observed,
                scaffold: Vec::new(),
            }
        };

        let edits: Vec<(&str, String, String, String, String)> = vec![
            (
                "baseline",
                index.into(),
                child.into(),
                base_py.into(),
                base_rs.into(),
            ),
            (
                "prose edit",
                index.replace("# Root", "# Root\n\nNew paragraph."),
                child.into(),
                base_py.into(),
                base_rs.into(),
            ),
            (
                "code edit",
                index.into(),
                child.into(),
                base_py.replace("2 * u", "3 * u"),
                base_rs.into(),
            ),
            (
                "rename (S3)",
                index.into(),
                child.into(),
                base_py.into(),
                base_rs.replace("fn step(", "fn advance("),
            ),
            (
                "shift region",
                index.into(),
                child.into(),
                format!("# header\n\n{base_py}"),
                base_rs.into(),
            ),
            (
                "child removed",
                index.into(),
                String::new(),
                base_py.into(),
                base_rs.into(),
            ),
            (
                "revert",
                index.into(),
                child.into(),
                base_py.into(),
                base_rs.into(),
            ),
            (
                "revert again",
                index.into(),
                child.into(),
                base_py.into(),
                base_rs.into(),
            ),
        ];
        let cache = CompileCache::new();
        for (label, idx, ch, py, rs) in &edits {
            let mut files = vec![("index.md", idx.as_str())];
            if !ch.is_empty() {
                files.push(("child.md", ch.as_str()));
            }
            let sources = [("src/m.py", py.as_str()), ("src/lib.rs", rs.as_str())];
            let warm = compile_cached(DRIFT_TOML, &files, &sources, Some(&lock), Some(&cache));
            let cold = compile_cached(DRIFT_TOML, &files, &sources, Some(&lock), None);
            assert_eq!(
                fingerprint(&warm),
                fingerprint(&cold),
                "{label}: incremental ≠ cold"
            );
        }
        let stats = cache.stats();
        assert!(stats.hits > stats.misses, "the cache is used: {stats:?}");
        // Only the last state's inputs remain: 2 ASTs, 2 symbol tables, 2 highlighted files.
        assert_eq!(cache.len(), (2, 2, 2));
    }
}
