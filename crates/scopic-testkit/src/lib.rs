//! `scopic-testkit` — End-to-end Walking Skeleton (M0) verification harness.

#[cfg(test)]
mod tests {
    use camino::Utf8PathBuf;
    use scopic_bundle::{EmitMode, emit_bundle};
    use scopic_config::MapConfig;
    use scopic_engine::{CompileInputs, CompileMode, CompileOutput, compile};
    use scopic_plugin_api::Registry;
    use scopic_scaffold::init_map;
    use scopic_source::{DiskMapFs, WorktreeSource};
    use std::fs;
    use tempfile::tempdir;

    fn builtin_registry() -> Registry {
        let mut rb = Registry::builder();
        scopic_symbols::register_builtins(&mut rb);
        scopic_render::register_builtins(&mut rb);
        rb.build()
    }

    #[test]
    fn walking_skeleton_end_to_end_init_compile_and_emit() {
        let dir = tempdir().expect("tempdir");
        let root = dir.path();

        // 1. Scaffold `.scopic/`
        let map_dir = init_map(root, &builtin_registry())
            .expect("init_map")
            .map_dir;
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
            lock: None,
            cache: None,
        })
        .expect("compile");

        assert_eq!(out.manifest.ports.len(), 2);
        // No scop.lock yet (init writes baselines in M5): only "unbaselined" warnings.
        assert!(
            out.diagnostics.iter().all(|d| d.code == "SCOP-A504"),
            "{:?}",
            out.diagnostics
        );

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

    /// Compile a fresh `init` map whose Root is `index` (no source files).
    fn compile_root(index: &str) -> (tempfile::TempDir, std::path::PathBuf, CompileOutput) {
        compile_root_with(index, &[])
    }

    /// As [`compile_root`], with extra files written into the map directory first.
    fn compile_root_with(
        index: &str,
        extra: &[(&str, &str)],
    ) -> (tempfile::TempDir, std::path::PathBuf, CompileOutput) {
        let dir = tempdir().expect("tempdir");
        let map_dir = init_map(dir.path(), &builtin_registry())
            .expect("init_map")
            .map_dir;
        fs::write(map_dir.join("index.md"), index).expect("write index");
        for (name, text) in extra {
            fs::write(map_dir.join(name), text).expect("write extra");
        }
        let cfg = MapConfig::from_toml_str(
            &fs::read_to_string(map_dir.join("scop.toml")).expect("read toml"),
        )
        .expect("cfg");
        let map_fs = DiskMapFs::new(Utf8PathBuf::from_path_buf(map_dir.clone()).expect("utf8"));
        let src_fs = WorktreeSource::new(
            Utf8PathBuf::from_path_buf(dir.path().to_path_buf()).expect("utf8"),
        );
        let reg = builtin_registry();
        let out = compile(&CompileInputs {
            config: &cfg,
            map_files: &map_fs,
            source: &src_fs,
            registry: &reg,
            mode: CompileMode::Build,
            lock: None,
            cache: None,
        })
        .expect("compile");
        (dir, map_dir, out)
    }

    /// §11.4–§11.6: a script-only runtime ships only when used, loads lazily from an
    /// inert holder, and carries its licence.
    #[test]
    fn mermaid_runtime_ships_only_when_used_and_loads_lazily() {
        let mermaid = scopic_shell::js_runtime("mermaid").expect("mermaid runtime");
        let (_tmp, map_dir, out) = compile_root(
            "---\nid: index\n---\n:::{diagram}\n:lang: mermaid\ngraph TD; A-->B\n:::\n",
        );

        let single = map_dir.join("single");
        emit_bundle(
            &single,
            &out.manifest,
            &out.ports,
            &out.assets,
            &EmitMode::SingleFile,
        )
        .expect("emit single");
        let html = fs::read_to_string(single.join("index.html")).expect("read");
        let holder = r#"<script type="application/octet-stream" id="scopic-rt-mermaid" data-encoding="base64">"#;
        assert_eq!(html.matches(holder).count(), 1);
        assert!(
            !html.contains(r#"id="scopic-rt-katex">"#),
            "KaTeX is not used"
        );
        assert!(html.contains(&format!("Mermaid {} (MIT)", mermaid.version)));
        let body = html[html.find(holder).expect("holder") + holder.len()..]
            .split("</script>")
            .next()
            .expect("holder body");
        assert_eq!(
            base64::Engine::decode(&base64::engine::general_purpose::STANDARD, body)
                .expect("base64"),
            mermaid.js.as_bytes(),
            "the runtime bytes are carried unchanged"
        );

        let dist = map_dir.join("dist");
        emit_bundle(
            &dist,
            &out.manifest,
            &out.ports,
            &out.assets,
            &EmitMode::Directory,
        )
        .expect("emit dir");
        let idx = fs::read_to_string(dist.join("index.html")).expect("read");
        assert!(idx.contains(r#"id="scopic-rt-mermaid" data-src="./rt/mermaid.js""#));
        assert_eq!(
            fs::read(dist.join("rt/mermaid.js")).expect("runtime"),
            mermaid.js.as_bytes()
        );
        let licences = fs::read_to_string(dist.join("THIRD_PARTY_LICENSES.txt")).expect("lic");
        assert!(licences.contains("== Mermaid ") && !licences.contains("KaTeX"));

        let (_tmp2, map2, plain) = compile_root("---\nid: index\n---\nNo diagrams.\n");
        let dist2 = map2.join("dist");
        emit_bundle(
            &dist2,
            &plain.manifest,
            &plain.ports,
            &plain.assets,
            &EmitMode::Directory,
        )
        .expect("emit");
        assert!(!dist2.join("rt").exists() && !dist2.join("THIRD_PARTY_LICENSES.txt").exists());
    }

    /// §11.9 (v1.4): both Bundles carry a CSP with no network access; the single
    /// file allows only its own shell (by hash), `blob:` runtimes and the inline
    /// scripts of its embeds; the payload is inert JSON.
    #[test]
    fn bundles_carry_a_csp_that_lists_embed_scripts() {
        let (_tmp, map2, out) = compile_root_with(
            "---\nid: index\n---\n\nInline $x$.\n\n```{embed} ./demo.html\n```\n",
            &[("demo.html", "<p>x</p><script>let a = 1;</script>")],
        );
        let embed_hash = scopic_render::embed::csp_hash(b"let a = 1;");

        let single = map2.join("single");
        emit_bundle(
            &single,
            &out.manifest,
            &out.ports,
            &out.assets,
            &EmitMode::SingleFile,
        )
        .expect("emit");
        let html = fs::read_to_string(single.join("index.html")).expect("read");
        let csp = html
            .split("http-equiv=\"Content-Security-Policy\" content=\"")
            .nth(1)
            .and_then(|r| r.split('"').next())
            .expect("CSP meta")
            .to_owned();
        assert!(csp.contains(&embed_hash), "{csp}");
        assert!(csp.contains("connect-src 'none'") && csp.contains("default-src 'none'"));
        assert!(!csp.contains("script-src 'unsafe-inline'"));
        let shell = html
            .rsplit("<script>")
            .next()
            .and_then(|r| r.split("</script>").next())
            .expect("shell");
        assert!(csp.contains(&scopic_render::embed::csp_hash(shell.as_bytes())));
        assert!(html.contains(r#"<script type="application/json" id="scopic-bundle">"#));
        assert!(html.contains(r#"id="scopic-rt-katex" data-encoding="base64""#));
        assert_eq!(
            html.matches("<script>").count(),
            1,
            "the shell is the only executable"
        );

        let dist = map2.join("dist");
        emit_bundle(
            &dist,
            &out.manifest,
            &out.ports,
            &out.assets,
            &EmitMode::Directory,
        )
        .expect("emit");
        let idx = fs::read_to_string(dist.join("index.html")).expect("read");
        assert!(idx.contains(&format!("script-src 'self' blob: {embed_hash};")));
    }

    #[test]
    fn katex_runtime_ships_fonts_license_and_loads_lazily() {
        let dir = tempdir().expect("tempdir");
        let root = dir.path();
        let map_dir = init_map(root, &builtin_registry())
            .expect("init_map")
            .map_dir;
        fs::write(
            map_dir.join("index.md"),
            "---\nid: index\n---\n# M\n\nInline $a^2$.\n",
        )
        .expect("write index");

        let cfg = MapConfig::from_toml_str(
            &fs::read_to_string(map_dir.join("scop.toml")).expect("read toml"),
        )
        .expect("cfg");
        let map_fs = DiskMapFs::new(Utf8PathBuf::from_path_buf(map_dir.clone()).expect("utf8"));
        let src_fs =
            WorktreeSource::new(Utf8PathBuf::from_path_buf(root.to_path_buf()).expect("utf8"));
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
            lock: None,
            cache: None,
        })
        .expect("compile");

        let n_fonts = scopic_shell_font_count();

        let single = map_dir.join("single");
        emit_bundle(
            &single,
            &out.manifest,
            &out.ports,
            &out.assets,
            &EmitMode::SingleFile,
        )
        .expect("emit single");
        let html = fs::read_to_string(single.join("index.html")).expect("read");
        assert_eq!(html.matches("data:font/woff2;base64,").count(), n_fonts);
        assert!(html.contains(
            r#"<script type="application/octet-stream" id="scopic-rt-katex" data-encoding="base64">"#
        ));
        assert!(
            html.contains(&format!("KaTeX {} (MIT)", scopic_shell::KATEX_VERSION)),
            "licence notice missing"
        );
        assert!(!html.contains("url(fonts/"), "unresolved font URL");

        let dist = map_dir.join("dist");
        emit_bundle(
            &dist,
            &out.manifest,
            &out.ports,
            &out.assets,
            &EmitMode::Directory,
        )
        .expect("emit dir");
        let idx = fs::read_to_string(dist.join("index.html")).expect("read");
        assert!(idx.contains(r#"data-src="./rt/katex.min.js""#));
        assert!(
            !idx.contains(r#"<script src="./rt/katex.min.js""#),
            "KaTeX must load lazily"
        );
        assert_eq!(
            fs::read_dir(dist.join("rt/fonts")).expect("fonts").count(),
            n_fonts
        );
        assert!(dist.join("THIRD_PARTY_LICENSES.txt").exists());
    }

    fn scopic_shell_font_count() -> usize {
        scopic_shell::KATEX_FONTS.len()
    }
}
