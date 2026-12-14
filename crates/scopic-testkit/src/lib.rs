//! `scopic-testkit` — End-to-end Walking Skeleton (M0) verification harness.

#[cfg(test)]
mod tests {
    use camino::Utf8PathBuf;
    use scopic_bundle::{EmitMode, emit_bundle};
    use scopic_config::MapConfig;
    use scopic_engine::{CompileInputs, CompileMode, compile};
    use scopic_plugin_api::Registry;
    use scopic_scaffold::init_map;
    use scopic_source::{DiskMapFs, WorktreeSource};
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn walking_skeleton_end_to_end_init_compile_and_emit() {
        let dir = tempdir().expect("tempdir");
        let root = dir.path();

        // 1. Scaffold `.scopic/`
        let map_dir = init_map(root, false).expect("init_map");
        assert!(map_dir.join("scop.toml").exists());
        assert!(map_dir.join("index.md").exists());

        // 2. Write a Rust source file + child Port + portal in index.md
        fs::create_dir_all(root.join("src")).expect("mkdir src");
        fs::write(
            root.join("src/solver.rs"),
            "pub struct EulerSolver;
impl EulerSolver {
    pub fn advance(&self, dt: f64) -> f64 {
        dt * 0.5
    }
}
",
        )
        .expect("write solver.rs");

        fs::write(
            map_dir.join("index.md"),
            "---
id: index
title: Root Map
---

# Root Map

```{portal} solver
:summary: Time integration solver
```
",
        )
        .expect("write index.md");

        fs::write(
            map_dir.join("solver.md"),
            "---
id: solver
title: Euler Solver
---

# Euler Solver

```{anchor} src/solver.rs#EulerSolver.advance
```
",
        )
        .expect("write solver.md");

        // 3. Compile from LocalFs
        let cfg = MapConfig::from_toml_str(
            &fs::read_to_string(map_dir.join("scop.toml")).expect("read toml"),
        )
        .expect("parse config");
        let map_utf8 = Utf8PathBuf::from_path_buf(map_dir.clone()).expect("utf8 map_dir");
        let root_utf8 = Utf8PathBuf::from_path_buf(root.to_path_buf()).expect("utf8 root");
        let map_fs = DiskMapFs::new(map_utf8);
        let src_fs = WorktreeSource::new(root_utf8);

        let mut rb = Registry::builder();
        scopic_symbols::register_builtins(&mut rb);
        scopic_render::register_builtins(&mut rb);
        let reg = rb.build();

        let out = compile(&CompileInputs {
            config: &cfg,
            map_files: &map_fs,
            source: &src_fs,
            registry: &reg,
            mode: CompileMode::Build,
        })
        .expect("compile");

        assert_eq!(out.manifest.ports.len(), 2);
        assert_eq!(out.diagnostics.len(), 0);

        // 4. Emit both Directory bundle and Single-file HTML bundle
        let dist_dir = map_dir.join("dist");
        emit_bundle(
            &dist_dir,
            &out.manifest,
            &out.ports,
            &out.assets,
            &EmitMode::Directory,
        )
        .expect("emit dir");
        assert!(dist_dir.join("index.html").exists());
        assert!(dist_dir.join("app.js").exists());
        assert!(dist_dir.join("app.css").exists());
        assert!(dist_dir.join("manifest.json").exists());
        assert!(dist_dir.join("ports/index.json").exists());
        assert!(dist_dir.join("ports/solver.json").exists());

        let single_dir = map_dir.join("dist-single");
        emit_bundle(
            &single_dir,
            &out.manifest,
            &out.ports,
            &out.assets,
            &EmitMode::SingleFile,
        )
        .expect("emit single");
        let single_html =
            fs::read_to_string(single_dir.join("index.html")).expect("read single html");
        assert!(single_html.contains("window.__SCOPIC_BUNDLE__"));
        assert!(single_html.contains("EulerSolver.advance"));
    }
}
