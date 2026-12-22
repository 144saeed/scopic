//! DT-8 determinism suite (§11.8, §17.2).
//!
//! Every fixture map and the showcase are built twice, each time from its own copy in
//! a different temporary directory, with map files enumerated in a different order
//! (a shuffling [`MapFileSystem`] shim) and with 1 vs 8 rayon threads. Both Bundles
//! (static folder and single file) must be identical byte for byte. CI runs this on
//! Linux and Windows for every PR, and on macOS after merge (§17.3).

use camino::{Utf8Path, Utf8PathBuf};
use scopic_bundle::{EmitMode, emit_bundle};
use scopic_config::MapConfig;
use scopic_engine::{CompileInputs, CompileMode, compile};
use scopic_ir::RelPath;
use scopic_plugin_api::Registry;
use scopic_source::{DiskMapFs, MapFileSystem, SourceError, WorktreeSource};
use std::collections::BTreeMap;
use std::fs;
use std::sync::Arc;

fn repo() -> Utf8PathBuf {
    Utf8PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn registry() -> Registry {
    let mut b = Registry::builder();
    scopic_symbols::register_builtins(&mut b);
    scopic_render::register_builtins(&mut b);
    b.build()
}

/// Lists map files in reverse, rotated order: a different enumeration than the disk's.
struct ShuffledFs(DiskMapFs);

impl MapFileSystem for ShuffledFs {
    fn list_markdown_files(&self) -> Result<Vec<RelPath>, SourceError> {
        let mut files = self.0.list_markdown_files()?;
        files.reverse();
        if !files.is_empty() {
            files.rotate_left(1);
        }
        Ok(files)
    }

    fn read(&self, path: &RelPath) -> Result<Arc<[u8]>, SourceError> {
        self.0.read(path)
    }
}

fn copy_tree(from: &Utf8Path, to: &Utf8Path) {
    fs::create_dir_all(to).expect("mkdir");
    for entry in fs::read_dir(from).expect("read_dir") {
        let entry = entry.expect("entry");
        let name = entry.file_name().into_string().expect("utf-8 name");
        if matches!(name.as_str(), "dist" | "target" | "node_modules") {
            continue;
        }
        let (src, dst) = (from.join(&name), to.join(&name));
        if entry.file_type().expect("type").is_dir() {
            copy_tree(&src, &dst);
        } else {
            fs::copy(&src, &dst).expect("copy");
        }
    }
}

/// Every file under `dir`, keyed by its `/`-separated relative path.
fn files(dir: &Utf8Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(base: &Utf8Path, dir: &Utf8Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(dir).expect("read_dir") {
            let path = Utf8PathBuf::try_from(entry.expect("entry").path()).expect("utf-8");
            if path.is_dir() {
                walk(base, &path, out);
            } else {
                let rel = path
                    .strip_prefix(base)
                    .expect("prefix")
                    .as_str()
                    .replace('\\', "/");
                out.insert(rel, fs::read(&path).expect("read"));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// Build `map` (relative to a copy root) into `<root>/out/{folder,single}`.
fn build(root: &Utf8Path, map: &str, shuffled: bool, threads: usize) -> BTreeMap<String, Vec<u8>> {
    let map_dir = root.join(map);
    let raw = fs::read_to_string(map_dir.join("scop.toml")).expect("scop.toml");
    let config = MapConfig::from_toml_str(&raw).expect("valid scop.toml");
    let target = map_dir.join(&config.target.path);
    let lock = fs::read_to_string(map_dir.join(scopic_drift::LOCK_FILE))
        .ok()
        .map(|t| scopic_drift::LockFile::parse(&t).expect("valid scop.lock"));
    let reg = registry();
    let plain = DiskMapFs::new(map_dir.clone());
    let shuffle = ShuffledFs(DiskMapFs::new(map_dir));
    let map_files: &dyn MapFileSystem = if shuffled { &shuffle } else { &plain };
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .expect("rayon pool");
    let out = pool.install(|| {
        compile(&CompileInputs {
            config: &config,
            map_files,
            source: &WorktreeSource::new(target),
            registry: &reg,
            mode: CompileMode::Build,
            lock: lock.as_ref(),
            cache: None,
        })
        .expect("compile")
    });
    let dist = root.join("out");
    for (sub, mode) in [
        ("folder", EmitMode::Directory),
        ("single", EmitMode::SingleFile),
    ] {
        emit_bundle(
            dist.join(sub).as_std_path(),
            &out.manifest,
            &out.ports,
            &out.assets,
            &mode,
        )
        .expect("emit");
    }
    let built = files(&dist);
    fs::remove_dir_all(&dist).expect("clean");
    built
}

fn assert_reproducible(map: &str) {
    let (a, b) = (
        tempfile::tempdir().expect("tmp"),
        tempfile::tempdir().expect("tmp"),
    );
    let roots: Vec<Utf8PathBuf> = [&a, &b]
        .iter()
        .map(|t| Utf8PathBuf::try_from(t.path().join("copy")).expect("utf-8 tmp"))
        .collect();
    for root in &roots {
        copy_tree(&repo().join("fixtures"), &root.join("fixtures"));
        copy_tree(&repo().join("examples/showcase"), &root.join("showcase"));
    }
    let first = build(&roots[0], map, false, 1);
    let second = build(&roots[1], map, true, 8);
    assert!(
        first.keys().any(|k| k.starts_with("folder/scop/ports/")),
        "{map}: no shards"
    );
    assert_eq!(
        first.keys().collect::<Vec<_>>(),
        second.keys().collect::<Vec<_>>(),
        "{map}: the two builds wrote different files (DT-8)"
    );
    for (path, bytes) in &first {
        assert!(
            *bytes == second[path],
            "{map}: `{path}` differs between builds (DT-8)"
        );
    }
}

#[test]
fn dt8_minimal() {
    assert_reproducible("fixtures/maps/minimal");
}

#[test]
fn dt8_golden_path() {
    assert_reproducible("fixtures/maps/golden-path");
}

#[test]
fn dt8_pathological() {
    assert_reproducible("fixtures/maps/pathological");
}

#[test]
fn dt8_showcase() {
    assert_reproducible("showcase/.scopic");
}
