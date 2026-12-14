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
    use scopic_ir::BlockKindIR;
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
}
