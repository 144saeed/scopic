//! `scopic-scaffold` — `scopic init` (§5.8): project detection and a scaffold map whose
//! Ports the author then makes their own (D-07, G-2, G-3, G-6).

pub mod detect;
mod readme;

pub use detect::{ModuleRoot, Origin};

use camino::Utf8PathBuf;
use rayon::prelude::*;
use scopic_config::{MapConfig, PortFrontmatter, derive_implicit_id};
use scopic_drift::{LockFile, LockScaffold};
use scopic_ir::SymbolKindIR;
use scopic_plugin_api::{
    NormalizeOpts, Registry, SourceFile, SymbolMatch, SymbolRecord, match_symbol,
};
use scopic_source::{
    DiskMapFs, FileFilter, MapFileSystem, SourceProvider, WorktreeSource, hash128,
};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ScaffoldError {
    /// `init` never overwrites an existing map (G-6: authored content is never lost).
    #[error("a ScOpic map already exists at `{0}`")]
    AlreadyExists(PathBuf),

    #[error("I/O error at `{path}`: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("cannot scan the repository: {0}")]
    Scan(String),

    /// `--update` needs an existing map.
    #[error("no ScOpic map at `{0}` (run `scopic init` first)")]
    NoMap(PathBuf),
}

/// Content of the generated `.scopic/.gitignore` (§3.1 layout).
pub const MAP_GITIGNORE: &str = "dist/\n.cache/\n";

/// First body line of every generated Port (§5.8.2).
pub const SCAFFOLD_COMMENT: &str =
    "% scaffold: edit freely — ScOpic will never overwrite this file once changed";

/// `{anchor}` blocks per module Port; further symbols are listed as `{sym}` bullets.
pub const MAX_ANCHORS: usize = 8;
/// `{sym}` bullets per module Port (the rest are counted).
pub const MAX_LISTED: usize = 24;
/// Large repositories (NFR-5): at most this many files are parsed …
pub const MAX_PARSED_FILES: usize = 2_000;
/// … and parsing stops after this long (§5.8.3).
pub const PARSE_DEADLINE: Duration = Duration::from_millis(2_500);
/// Larger files are generated or vendored in practice and are not parsed.
pub const MAX_FILE_BYTES: usize = 1 << 20;

/// What `init` generated (printed by the CLI).
#[derive(Debug)]
pub struct InitReport {
    pub map_dir: PathBuf,
    pub title: String,
    /// The README the Root was seeded from.
    pub readme: Option<String>,
    pub modules: Vec<ModuleReport>,
    /// `*.tex` / `*.bib` files listed in the Root's "Paper" section.
    pub paper: Vec<String>,
    pub parsed: usize,
    /// Files not parsed because of the file-count or time budget.
    pub skipped: usize,
    /// Plots suggested in the "Results" Port (`results/**/*.json`, §5.8.1).
    pub results: usize,
}

#[derive(Debug)]
pub struct ModuleReport {
    pub id: String,
    /// Map-relative Port file.
    pub file: String,
    /// Target-relative module directory (`""` = repository root).
    pub dir: String,
    pub origin: Origin,
    pub anchors: usize,
    pub listed: usize,
}

/// Create `.scopic/` with `scop.toml`, `.gitignore`, `scop.lock` (scaffold tracking),
/// the Root Port seeded from the README, and one Port per detected module root.
///
/// # Errors
/// [`ScaffoldError::AlreadyExists`] if `.scopic/scop.toml` exists; I/O or scan errors
/// otherwise. Existing files are never overwritten.
pub fn init_map(project_root: &Path, registry: &Registry) -> Result<InitReport, ScaffoldError> {
    init_map_in(
        project_root,
        &project_root.join(".scopic"),
        &TargetToml::default(),
        registry,
    )
}

/// The `[target]` table `init` writes (§3.2): `path` relative to the map dir, plus the
/// identity an external map is pinned to (§9.3).
#[derive(Debug, Clone)]
pub struct TargetToml {
    pub path: String,
    pub remote: Option<String>,
    pub revision: Option<String>,
}

impl Default for TargetToml {
    fn default() -> Self {
        Self {
            path: "..".to_owned(),
            remote: None,
            revision: None,
        }
    }
}

/// [`init_map`] into any map dir: `scopic init --external <DIR>` (§9.3). Nothing is
/// written outside `map_dir`; the target is only read (R-E1).
///
/// # Errors
/// As [`init_map`].
pub fn init_map_in(
    project_root: &Path,
    map_dir: &Path,
    target: &TargetToml,
    registry: &Registry,
) -> Result<InitReport, ScaffoldError> {
    let map_dir = map_dir.to_path_buf();
    if map_dir.join("scop.toml").exists() {
        return Err(ScaffoldError::AlreadyExists(map_dir));
    }
    let scan = scan(project_root, registry)?;
    let read = |p: &str| fs::read_to_string(project_root.join(p)).ok();
    let readme_path = scan
        .files
        .iter()
        .find(|f| f.eq_ignore_ascii_case("readme.md"))
        .cloned();
    let seed = readme_path
        .as_deref()
        .and_then(read)
        .map(|t| readme::seed(&t));
    let title = seed
        .as_ref()
        .and_then(|s| s.title.clone())
        .unwrap_or_else(|| detect_project_title(project_root));
    let paper = paper_files(&scan.files);

    let mut taken = BTreeSet::from(["index".to_owned()]);
    let all: Vec<usize> = (0..scan.roots.len()).collect();
    let built = build_modules(project_root, registry, &scan, &all, &mut taken, None);
    let plots = results_plots(project_root, &scan.files);
    let results_id = (!plots.is_empty()).then(|| {
        let id = unique_id("results", &mut taken);
        (id.clone(), results_port(&id, &plots))
    });
    let root_text = root_port(
        &title,
        seed.as_ref().map(|s| s.body.as_str()),
        &built.reports,
        results_id.as_ref().map(|(id, _)| id.as_str()),
        &paper,
    );
    let mut generated = vec![Generated {
        id: "index".to_owned(),
        file: "index.md".to_owned(),
        text: root_text,
        module: None,
    }];
    generated.extend(built.ports);
    if let Some((id, text)) = results_id {
        generated.push(Generated {
            file: format!("{id}/index.md"),
            id,
            text,
            module: None,
        });
    }

    write_map(&map_dir, &scop_toml(&title, target), &generated)?;

    Ok(InitReport {
        map_dir,
        title,
        readme: readme_path.filter(|_| seed.is_some()),
        modules: built.reports,
        paper,
        parsed: built.parsed,
        skipped: built.skipped,
        results: plots.len(),
    })
}

/// At most this many plots are suggested in the "Results" Port.
pub const MAX_RESULT_PLOTS: usize = 12;

/// `results/**/*.json` files that are Plotly figures (`data` + `layout`) or Vega /
/// Vega-Lite specs (`$schema`), sorted (§5.8.1).
fn results_plots(root: &Path, files: &[String]) -> Vec<String> {
    files
        .iter()
        .filter(|f| {
            let p = Path::new(f.as_str());
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("json"))
                && f.split('/').rev().skip(1).any(|seg| seg == "results")
        })
        .filter(|f| {
            let path = root.join(f.as_str());
            let small = fs::metadata(&path).is_ok_and(|m| m.len() <= 5 << 20);
            small
                && fs::read(&path)
                    .ok()
                    .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                    .is_some_and(|v| is_plot_json(&v))
        })
        .take(MAX_RESULT_PLOTS)
        .cloned()
        .collect()
}

fn is_plot_json(v: &serde_json::Value) -> bool {
    let plotly = v.get("data").is_some_and(serde_json::Value::is_array)
        && v.get("layout").is_some_and(serde_json::Value::is_object);
    let vega = v
        .get("$schema")
        .and_then(serde_json::Value::as_str)
        .is_some_and(|s| s.contains("vega"));
    plotly || vega
}

fn results_port(id: &str, plots: &[String]) -> String {
    let mut out = String::new();
    let _ = write!(
        out,
        "---\nid: {id}\ntitle: \"Results\"\nsummary: \"TODO\"\n---\n\n{SCAFFOLD_COMMENT}\n\n\
         TODO: say what these results show and which part of the code produced them.\n"
    );
    for p in plots {
        let _ = write!(
            out,
            "\n```{{plot}} {p}\n:caption: TODO: what `{p}` shows\n```\n"
        );
    }
    out
}

/// `scopic init --update` (§5.8.4): add scaffold Ports for module roots that have none
/// yet. Existing files are never modified; new Ports declare `parent:` the map root,
/// so they appear as auto cards there (`SCOP-T307`) instead of needing a `{portal}`.
///
/// A module is known when a `[[scaffold]]` entry records it (`module`), or — for maps
/// generated before that field existed — when a Port or a `[[scaffold]]` entry already
/// has the id `init` would give it. A scaffold Port the author deleted stays deleted.
///
/// # Errors
/// [`ScaffoldError::NoMap`] without `.scopic/scop.toml`; scan, lock or I/O errors.
pub fn update_map(project_root: &Path, registry: &Registry) -> Result<InitReport, ScaffoldError> {
    update_map_in(project_root, &project_root.join(".scopic"), registry)
}

/// [`update_map`] for a map in any directory (external maps, §9.3).
///
/// # Errors
/// As [`update_map`].
pub fn update_map_in(
    project_root: &Path,
    map_dir: &Path,
    registry: &Registry,
) -> Result<InitReport, ScaffoldError> {
    let map_dir = map_dir.to_path_buf();
    let toml_path = map_dir.join("scop.toml");
    let Ok(toml) = fs::read_to_string(&toml_path) else {
        return Err(ScaffoldError::NoMap(map_dir));
    };
    let config = MapConfig::from_toml_str(&toml).map_err(|e| ScaffoldError::Scan(e.to_string()))?;
    let lock_path = map_dir.join("scop.lock");
    let mut lock = match fs::read_to_string(&lock_path) {
        Ok(text) if LockFile::has_conflict_markers(&text) => {
            return Err(ScaffoldError::Scan(
                "`scop.lock` has merge-conflict markers; resolve them first \
                 (`scopic check --baseline --resolve-lock-conflicts`)"
                    .to_owned(),
            ));
        }
        Ok(text) => LockFile::parse(&text).map_err(|e| ScaffoldError::Scan(e.to_string()))?,
        Err(_) => LockFile::default(),
    };

    let scan = scan(project_root, registry)?;
    let existing = existing_port_ids(&map_dir);
    let mut taken: BTreeSet<String> = existing.clone();
    taken.insert("index".to_owned());
    taken.extend(lock.scaffold.iter().map(|s| s.port.clone()));
    // Pre-`module` entries name only the Port; together with the Ports on disk they
    // identify modules by the id `init` would have given them.
    let mut legacy_ids = existing.clone();
    legacy_ids.extend(
        lock.scaffold
            .iter()
            .filter(|s| s.module.is_none())
            .map(|s| s.port.clone()),
    );
    let known: BTreeSet<&str> = lock
        .scaffold
        .iter()
        .filter_map(|s| s.module.as_deref())
        .collect();
    let fresh: Vec<usize> = scan
        .roots
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            let legacy = {
                let last = r.dir.rsplit('/').next().unwrap_or(&r.dir);
                legacy_ids.contains(&slug(last)) || legacy_ids.contains(&slug(&r.dir))
            };
            !known.contains(r.dir.as_str()) && !legacy
        })
        .map(|(i, _)| i)
        .collect();

    let built = build_modules(
        project_root,
        registry,
        &scan,
        &fresh,
        &mut taken,
        Some(&config.map.root),
    );
    for g in &built.ports {
        let path = map_dir.join(&g.file);
        if let Some(parent) = path.parent() {
            create_dir(parent)?;
        }
        if write_new(&path, &g.text)? {
            lock.scaffold.push(g.lock_entry());
        }
    }
    if !built.ports.is_empty() {
        fs::write(&lock_path, lock.to_toml_string()).map_err(|source| ScaffoldError::Io {
            path: lock_path.clone(),
            source,
        })?;
    }
    Ok(InitReport {
        map_dir,
        title: config.map.title,
        readme: None,
        modules: built.reports,
        paper: Vec::new(),
        parsed: built.parsed,
        skipped: built.skipped,
        results: 0,
    })
}

/// Repository files, supported-language filter, module roots and their files.
struct Scan {
    files: Vec<String>,
    roots: Vec<ModuleRoot>,
    /// Supported files of each root, entry files first.
    per_module: Vec<Vec<String>>,
}

fn scan(project_root: &Path, registry: &Registry) -> Result<Scan, ScaffoldError> {
    let root = Utf8PathBuf::from_path_buf(project_root.to_path_buf())
        .map_err(|p| ScaffoldError::Scan(format!("`{}` is not valid UTF-8", p.display())))?;
    let source = WorktreeSource::new(root);
    let files: Vec<String> = source
        .list_files(&FileFilter::default())
        .map_err(|e| ScaffoldError::Scan(e.to_string()))?;
    let file_set: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let no_overrides = BTreeMap::new();
    let supported = |f: &str| {
        registry
            .extractor_for(&f.to_owned(), &no_overrides)
            .is_some()
    };
    let read = |p: &str| {
        file_set
            .contains(p)
            .then(|| fs::read_to_string(project_root.join(p)).ok())
            .flatten()
    };
    let roots = detect::module_roots(&files, &supported, &read);

    // Assign every supported file to its deepest module root.
    let mut per_module: Vec<Vec<String>> = vec![Vec::new(); roots.len()];
    for f in files.iter().filter(|f| supported(f.as_str())) {
        let owner = roots
            .iter()
            .enumerate()
            .filter(|(_, r)| belongs(f, r))
            .max_by_key(|(_, r)| r.dir.len())
            .map(|(i, _)| i);
        if let Some(i) = owner {
            per_module[i].push(f.clone());
        }
    }
    for list in &mut per_module {
        list.sort_by(|a, b| (priority(a), a).cmp(&(priority(b), b)));
    }
    Ok(Scan {
        files,
        roots,
        per_module,
    })
}

/// One generated Port file.
struct Generated {
    id: String,
    /// Map-relative path.
    file: String,
    text: String,
    module: Option<String>,
}

impl Generated {
    fn lock_entry(&self) -> LockScaffold {
        LockScaffold {
            port: self.id.clone(),
            file: self.file.clone(),
            generated_hash: hash128(self.text.as_bytes()),
            module: self.module.clone(),
        }
    }
}

struct Built {
    reports: Vec<ModuleReport>,
    ports: Vec<Generated>,
    parsed: usize,
    skipped: usize,
}

/// Module Ports for the selected roots (`which` indexes `scan.roots`).
fn build_modules(
    project_root: &Path,
    registry: &Registry,
    scan: &Scan,
    which: &[usize],
    taken: &mut BTreeSet<String>,
    parent: Option<&str>,
) -> Built {
    let lists: Vec<Vec<String>> = which.iter().map(|&i| scan.per_module[i].clone()).collect();
    let (symbols, parsed, skipped) = parse_budgeted(project_root, registry, &lists);
    let mut reports = Vec::new();
    let mut ports = Vec::new();
    for (&i, list) in which.iter().zip(&lists) {
        let root = &scan.roots[i];
        let id = unique_id(&root.dir, taken);
        let picked = pick_symbols(list, &symbols, registry);
        let text = module_port(&id, &module_title(&root.dir), &root.dir, &picked, parent);
        let file = format!("{id}/index.md");
        reports.push(ModuleReport {
            id: id.clone(),
            file: file.clone(),
            dir: root.dir.clone(),
            origin: root.origin,
            anchors: picked.len().min(MAX_ANCHORS),
            listed: picked.len().saturating_sub(MAX_ANCHORS),
        });
        ports.push(Generated {
            id,
            file,
            text,
            module: Some(root.dir.clone()),
        });
    }
    Built {
        reports,
        ports,
        parsed,
        skipped,
    }
}

/// Ids of the map's Ports: explicit frontmatter `id`, else the implicit id (F-1).
fn existing_port_ids(map_dir: &Path) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let Ok(map) = Utf8PathBuf::from_path_buf(map_dir.to_path_buf()) else {
        return out;
    };
    let fs_view = DiskMapFs::new(map);
    let Ok(files) = fs_view.list_markdown_files() else {
        return out;
    };
    for rel in files {
        let explicit = fs_view
            .read(&rel)
            .ok()
            .and_then(|bytes| frontmatter_id(&String::from_utf8_lossy(&bytes)));
        out.insert(explicit.unwrap_or_else(|| derive_implicit_id(&rel)));
    }
    out
}

fn frontmatter_id(text: &str) -> Option<String> {
    let body = text.strip_prefix("---")?;
    let end = body.find("\n---")?;
    PortFrontmatter::from_yaml_str(&body[..end]).ok()?.id
}

/// `*.tex` / `*.bib` files outside tests and vendored code (at most 20).
fn paper_files(files: &[String]) -> Vec<String> {
    files
        .iter()
        .filter(|f| {
            let ext = Path::new(f.as_str()).extension().and_then(|e| e.to_str());
            ext.is_some_and(|e| e.eq_ignore_ascii_case("tex") || e.eq_ignore_ascii_case("bib"))
                && !f.split('/').any(|s| detect::NOT_MODULES.contains(&s))
        })
        .take(20)
        .cloned()
        .collect()
}

/// Write config, `.gitignore`, the Ports and `scop.lock` with a `[[scaffold]]` entry
/// for every Port actually written (§5.8.4).
fn write_map(map_dir: &Path, toml: &str, generated: &[Generated]) -> Result<(), ScaffoldError> {
    create_dir(map_dir)?;
    write_new(&map_dir.join("scop.toml"), toml)?;
    write_new(&map_dir.join(".gitignore"), MAP_GITIGNORE)?;
    let mut lock = LockFile::default();
    for g in generated {
        let path = map_dir.join(&g.file);
        if let Some(parent) = path.parent() {
            create_dir(parent)?;
        }
        if write_new(&path, &g.text)? {
            lock.scaffold.push(g.lock_entry());
        }
    }
    write_new(&map_dir.join("scop.lock"), &lock.to_toml_string())?;
    Ok(())
}

fn belongs(file: &str, root: &ModuleRoot) -> bool {
    let Some(rest) = detect::strip_dir(file, &root.dir) else {
        return false;
    };
    if root.shallow {
        return !rest.contains('/');
    }
    // Tests, examples and vendored code inside a module are not part of its surface.
    let mut segs: Vec<&str> = rest.split('/').collect();
    segs.pop();
    !segs.iter().any(|s| detect::NOT_MODULES.contains(s))
}

/// Entry files first (§5.8.3): `lib.rs`, `mod.rs`, `main.*`, `__init__.py`, `index.*`,
/// public headers.
fn priority(path: &str) -> u8 {
    let name = path.rsplit('/').next().unwrap_or(path);
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
    let entry = matches!(name, "lib.rs" | "mod.rs" | "__init__.py")
        || stem == "main"
        || stem == "index"
        || matches!(ext, "h" | "hh" | "hpp" | "hxx");
    u8::from(!entry)
}

type Parsed = BTreeMap<String, Vec<SymbolRecord>>;

/// Parse module files in priority order within the file-count and time budget.
fn parse_budgeted(
    root: &Path,
    registry: &Registry,
    per_module: &[Vec<String>],
) -> (Parsed, usize, usize) {
    // Interleave modules so that every module gets its entry files parsed first.
    let mut order: Vec<&String> = Vec::new();
    let longest = per_module.iter().map(Vec::len).max().unwrap_or(0);
    for i in 0..longest {
        for list in per_module {
            if let Some(f) = list.get(i) {
                order.push(f);
            }
        }
    }
    order.sort_by_key(|f| priority(f));
    let total = order.len();
    order.truncate(MAX_PARSED_FILES);

    let deadline = Instant::now() + PARSE_DEADLINE;
    let parsed = AtomicUsize::new(0);
    let no_overrides = BTreeMap::new();
    let results: Vec<(String, Vec<SymbolRecord>)> = order
        .par_iter()
        .filter_map(|f| {
            if Instant::now() > deadline {
                return None;
            }
            let bytes = fs::read(root.join(f.as_str())).ok()?;
            parsed.fetch_add(1, Ordering::Relaxed);
            if bytes.len() > MAX_FILE_BYTES {
                return None;
            }
            let path = (*f).clone();
            let extractor = registry.extractor_for(&path, &no_overrides)?;
            let file = SourceFile {
                content_hash: hash128(&bytes),
                bytes: bytes.into(),
                path: path.clone(),
            };
            let symbols = extractor.extract(&file, &NormalizeOpts::default()).ok()?;
            Some((path, symbols.symbols))
        })
        .collect();
    let parsed = parsed.into_inner();
    (results.into_iter().collect(), parsed, total - parsed)
}

/// A symbol picked for a module Port: `file#qualified`.
struct Picked {
    file: String,
    name: String,
}

/// Top-level public definitions in source order (entry files first). A module with no
/// public symbol (a binary) gets its top-level definitions instead. A name is picked
/// only if the anchor resolver (§7.3) finds exactly this symbol for it: overloads, and
/// names that a nested symbol shares (`tests.escape` for `escape`), would be ambiguous
/// (A505). A name already picked from another file of the module is skipped too:
/// both anchors would get the key `<port>/<name>` (A511).
fn pick_symbols(files: &[String], parsed: &Parsed, registry: &Registry) -> Vec<Picked> {
    let no_overrides = BTreeMap::new();
    let collect = |public_only: bool| -> Vec<Picked> {
        let mut out = Vec::new();
        let mut taken = BTreeSet::new();
        for f in files {
            let Some(symbols) = parsed.get(f) else {
                continue;
            };
            let case_sensitive = registry
                .extractor_for(f, &no_overrides)
                .is_none_or(scopic_plugin_api::Extractor::case_sensitive);
            for s in symbols {
                let usable = s.is_definition
                    && (s.is_public || !public_only)
                    && !s.qualified.contains('.')
                    && s.kind != SymbolKindIR::Module
                    && is_plain_name(&s.qualified)
                    && matches!(
                        match_symbol(symbols, &[s.qualified.as_str()], case_sensitive, None),
                        SymbolMatch::Unique(r) if r.byte_range == s.byte_range
                    );
                if usable && taken.insert(s.qualified.clone()) {
                    out.push(Picked {
                        file: f.clone(),
                        name: s.qualified.clone(),
                    });
                }
            }
        }
        out
    };
    let public = collect(true);
    if public.is_empty() {
        collect(false)
    } else {
        public
    }
}

fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

fn module_port(
    id: &str,
    title: &str,
    dir: &str,
    picked: &[Picked],
    parent: Option<&str>,
) -> String {
    let mut out = String::new();
    let _ = write!(out, "---\nid: {id}\n");
    if let Some(parent) = parent {
        let _ = writeln!(out, "parent: {parent}");
    }
    let _ = write!(
        out,
        "title: {}\nsummary: \"TODO\"\n---\n\n{SCAFFOLD_COMMENT}\n\n",
        yaml_string(title)
    );
    let where_ = if dir.is_empty() {
        "the top-level files".to_owned()
    } else {
        format!("`{dir}/`")
    };
    let _ = writeln!(
        out,
        "TODO: explain what {where_} is responsible for and how its parts fit together."
    );
    if picked.is_empty() {
        out.push_str(
            "\nNo top-level symbols were found here. Add `{anchor}` blocks for the code \
             this part is about.\n",
        );
        return out;
    }
    for p in picked.iter().take(MAX_ANCHORS) {
        let _ = write!(out, "\n```{{anchor}} {}#{}\n```\n", p.file, p.name);
    }
    let rest = &picked[picked.len().min(MAX_ANCHORS)..];
    if !rest.is_empty() {
        out.push_str("\n## More symbols\n\n");
        for p in rest.iter().take(MAX_LISTED) {
            let _ = writeln!(out, "- {{sym}}`{}#{}`", p.file, p.name);
        }
        if rest.len() > MAX_LISTED {
            let _ = writeln!(out, "- … and {} more", rest.len() - MAX_LISTED);
        }
    }
    out
}

fn root_port(
    title: &str,
    readme: Option<&str>,
    modules: &[ModuleReport],
    results: Option<&str>,
    paper: &[String],
) -> String {
    let mut out = String::new();
    let _ = write!(
        out,
        "---\nid: index\ntitle: {}\nsummary: {}\n---\n\n{SCAFFOLD_COMMENT}\n\n",
        yaml_string(title),
        yaml_string(&format!("A map of {title}."))
    );
    match readme {
        Some(body) if !body.trim().is_empty() => {
            out.push_str(body);
            if !body.ends_with('\n') {
                out.push('\n');
            }
        }
        _ => out.push_str(
            "TODO: say what this project is for, then open the parts below and explain \
             each one.\n",
        ),
    }
    if !modules.is_empty() {
        out.push_str("\n## Explore the code\n");
        for m in modules {
            let _ = write!(out, "\n```{{portal}} {}\n```\n", m.id);
        }
    }
    if let Some(id) = results {
        let _ = write!(out, "\n## Results\n\n```{{portal}} {id}\n```\n");
    }
    if !paper.is_empty() {
        out.push_str("\n## Paper\n\n");
        for p in paper {
            let _ = writeln!(out, "- `{p}`");
        }
    }
    out
}

fn scop_toml(title: &str, target: &TargetToml) -> String {
    let mut out = format!(
        "format_version = 1\n\n\
         [map]\n\
         title = {}\n\
         root = \"index\"\n\n\
         [target]\n\
         path = {}\n",
        toml_string(title),
        toml_string(&target.path)
    );
    if let Some(r) = &target.remote {
        let _ = writeln!(out, "remote = {}", toml_string(r));
    }
    if let Some(r) = &target.revision {
        let _ = writeln!(out, "revision = {}", toml_string(r));
    }
    out
}

/// A Port id from a module directory (§3.3 id grammar); `index` is reserved.
fn unique_id(dir: &str, taken: &mut BTreeSet<String>) -> String {
    let last = dir.rsplit('/').next().unwrap_or(dir);
    let candidates = [slug(last), slug(dir)];
    let base = candidates
        .iter()
        .find(|c| !c.is_empty() && !taken.contains(*c))
        .cloned()
        .unwrap_or_else(|| {
            let s = slug(dir);
            if s.is_empty() {
                "top-level".to_owned()
            } else {
                s
            }
        });
    let mut id = base.clone();
    let mut n = 2;
    while taken.contains(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    taken.insert(id.clone());
    id
}

fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let mut out = out.trim_end_matches('-').to_owned();
    out.truncate(56);
    out.trim_end_matches('-').to_owned()
}

fn module_title(dir: &str) -> String {
    match dir.rsplit('/').next() {
        Some("") | None => "Top-level files".to_owned(),
        Some(last) => last.to_owned(),
    }
}

fn create_dir(path: &Path) -> Result<(), ScaffoldError> {
    fs::create_dir_all(path).map_err(|source| ScaffoldError::Io {
        path: path.to_owned(),
        source,
    })
}

/// Write `path` unless it already exists (a partially scaffolded map keeps its files).
/// Returns whether it was written.
fn write_new(path: &Path, content: &str) -> Result<bool, ScaffoldError> {
    if path.exists() {
        return Ok(false);
    }
    fs::write(path, content).map_err(|source| ScaffoldError::Io {
        path: path.to_owned(),
        source,
    })?;
    Ok(true)
}

fn detect_project_title(root: &Path) -> String {
    let named = |p: &Path| {
        p.file_name()
            .and_then(|s| s.to_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    named(root)
        .or_else(|| root.canonicalize().ok().as_deref().and_then(named))
        .unwrap_or_else(|| "Project Map".to_owned())
}

/// A TOML basic string literal (quotes included).
#[must_use]
pub fn toml_string(s: &str) -> String {
    quoted(s)
}

/// A YAML double-quoted scalar (quotes included); YAML shares JSON's escapes here.
#[must_use]
pub fn yaml_string(s: &str) -> String {
    quoted(s)
}

fn quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use scopic_config::{MapConfig, PortFrontmatter};

    fn registry() -> Registry {
        let mut b = Registry::builder();
        scopic_symbols::register_builtins(&mut b);
        b.build()
    }

    #[test]
    fn awkward_project_names_round_trip_through_toml_and_yaml() {
        for name in [
            r#"my "quoted" \ proj"#,
            "solver: v2 # draft",
            "- dash",
            "tab\there",
        ] {
            // The name is checked directly: `"` and `:` are not valid in Windows paths.
            let toml = format!("format_version = 1\n[map]\ntitle = {}\n", toml_string(name));
            assert_eq!(
                MapConfig::from_toml_str(&toml).expect("toml").map.title,
                name
            );
            let fm = format!("title: {}\n", yaml_string(name));
            let parsed = PortFrontmatter::from_yaml_str(&fm).expect("yaml");
            assert_eq!(parsed.title.as_deref(), Some(name));
        }
    }

    #[test]
    fn init_writes_gitignore_and_never_overwrites() {
        let dir = tempfile::tempdir().expect("tempdir");
        let report = init_map(dir.path(), &registry()).expect("first init");
        let map = report.map_dir;
        assert_eq!(
            fs::read_to_string(map.join(".gitignore")).expect("gitignore"),
            MAP_GITIGNORE
        );
        let cfg =
            MapConfig::from_toml_str(&fs::read_to_string(map.join("scop.toml")).expect("toml"))
                .expect("valid scop.toml");
        assert_eq!(cfg.target.path, "..");

        fs::write(map.join("index.md"), "edited").expect("edit");
        assert!(matches!(
            init_map(dir.path(), &registry()),
            Err(ScaffoldError::AlreadyExists(_))
        ));
        assert_eq!(
            fs::read_to_string(map.join("index.md")).expect("index"),
            "edited"
        );
    }

    #[test]
    fn ids_are_unique_valid_and_never_index() {
        let mut taken = BTreeSet::from(["index".to_owned()]);
        let ids: Vec<String> = ["crates/core", "src/core", "", "index", "Ünïcode/Ünïcode"]
            .iter()
            .map(|d| unique_id(d, &mut taken))
            .collect();
        assert_eq!(ids, ["core", "src-core", "top-level", "index-2", "n-code"]);
        assert!(ids.iter().all(|i| scopic_config::is_valid_port_id(i)));
    }

    #[test]
    fn names_that_would_be_ambiguous_or_repeated_are_not_anchored() {
        // ripgrep's globset: `pub fn escape` and `mod tests { fn escape() }` made the
        // scaffolded anchor `escape` ambiguous (A505) on a fresh `scopic init`.
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        fs::create_dir_all(root.join("src")).expect("mkdir");
        fs::write(
            root.join("src/lib.rs"),
            "pub fn escape() {}\npub fn unique() {}\npub struct Marker;\n\
             impl Marker { pub fn marker() {} }\npub fn marker() {}\n\
             #[cfg(test)]\nmod tests { fn escape() {} }\n",
        )
        .expect("write");
        // ruff: `Args` in two files of one module gave two anchors one key (A511).
        fs::write(
            root.join("src/other.rs"),
            "pub fn unique() {}\npub fn other() {}\n",
        )
        .expect("write");
        let report = init_map(root, &registry()).expect("init");
        let port = &report.modules[0];
        let text =
            fs::read_to_string(report.map_dir.join(format!("{}/index.md", port.id))).expect("port");
        assert!(
            text.contains("```{anchor} src/lib.rs#unique\n```"),
            "{text}"
        );
        assert!(
            text.contains("```{anchor} src/lib.rs#Marker\n```"),
            "{text}"
        );
        assert!(!text.contains("#escape\n"), "{text}");
        assert!(!text.contains("#marker\n"), "{text}");
        assert!(
            text.contains("```{anchor} src/other.rs#other\n```"),
            "{text}"
        );
        assert_eq!(text.matches("#unique").count(), 1, "{text}");
    }

    #[test]
    fn module_ports_anchor_top_level_public_symbols_then_list_the_rest() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        fs::create_dir_all(root.join("src/solver")).expect("mkdir");
        let mut lib = String::from("mod private_mod { pub fn hidden() {} }\nfn helper() {}\n");
        for i in 0..40 {
            let _ = writeln!(lib, "pub fn step_{i:02}() {{}}");
        }
        lib.push_str("pub struct S;\nimpl S { pub fn method(&self) {} }\n");
        fs::write(root.join("src/solver/mod.rs"), lib).expect("write");
        fs::write(root.join("src/main.rs"), "fn main() {}\nfn run() {}\n").expect("write");
        fs::write(
            root.join("README.md"),
            "# Heat *Solver*\n\nIt solves heat.\n",
        )
        .expect("readme");
        fs::write(root.join("paper.tex"), "\\section{x}").expect("tex");

        let report = init_map(root, &registry()).expect("init");
        assert_eq!(report.title, "Heat Solver");
        let ids: Vec<&str> = report.modules.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["src", "solver"]);
        assert_eq!(
            (report.modules[1].anchors, report.modules[1].listed),
            (8, 33)
        );

        let solver = fs::read_to_string(report.map_dir.join("solver/index.md")).expect("port");
        assert!(solver.starts_with("---\nid: solver\n"));
        assert!(solver.contains(SCAFFOLD_COMMENT));
        assert!(solver.contains("```{anchor} src/solver/mod.rs#step_00\n```"));
        assert!(!solver.contains("helper") && !solver.contains("method"));
        assert!(solver.contains("- {sym}`src/solver/mod.rs#step_31`"));
        assert!(solver.contains("- … and 9 more"));

        // A binary has no public symbols: its top-level definitions are used.
        let src = fs::read_to_string(report.map_dir.join("src/index.md")).expect("port");
        assert!(src.contains("```{anchor} src/main.rs#main\n```"));

        let index = fs::read_to_string(report.map_dir.join("index.md")).expect("root");
        assert!(index.contains("title: \"Heat Solver\""));
        assert!(index.contains("It solves heat."));
        assert!(index.contains("```{portal} solver\n```"));
        assert!(index.contains("- `paper.tex`"));

        let lock = scopic_drift::LockFile::parse(
            &fs::read_to_string(report.map_dir.join("scop.lock")).expect("lock"),
        )
        .expect("parse lock");
        let tracked: Vec<&str> = lock.scaffold.iter().map(|s| s.file.as_str()).collect();
        assert_eq!(tracked, ["index.md", "solver/index.md", "src/index.md"]);
        assert_eq!(lock.scaffold[0].generated_hash, hash128(index.as_bytes()));
    }

    /// §5.8.1: Plotly figures (`data` + `layout`) and Vega specs under `results/`
    /// become suggested `{plot}` blocks in a "Results" Port linked from the Root.
    #[test]
    fn results_json_becomes_a_results_port_with_plots() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        fs::create_dir_all(root.join("results/runs")).expect("mkdir");
        fs::create_dir_all(root.join("data")).expect("mkdir");
        fs::write(root.join("results/a.json"), r#"{"data": [], "layout": {}}"#).expect("w");
        fs::write(
            root.join("results/runs/b.json"),
            r#"{"$schema": "https://vega.github.io/schema/vega-lite/v6.json"}"#,
        )
        .expect("w");
        fs::write(root.join("results/c.json"), r#"{"data": []}"#).expect("w");
        fs::write(root.join("results/d.json"), "not json").expect("w");
        fs::write(root.join("data/e.json"), r#"{"data": [], "layout": {}}"#).expect("w");

        let report = init_map(root, &registry()).expect("init");
        assert_eq!(report.results, 2);
        let port = fs::read_to_string(report.map_dir.join("results/index.md")).expect("port");
        assert!(port.contains("```{plot} results/a.json\n"));
        assert!(port.contains("```{plot} results/runs/b.json\n"));
        assert!(!port.contains("c.json") && !port.contains("e.json"));
        let index = fs::read_to_string(report.map_dir.join("index.md")).expect("root");
        assert!(index.contains("## Results\n\n```{portal} results\n```"));
    }

    #[test]
    fn update_adds_only_new_modules_and_never_touches_existing_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        for m in ["alpha", "beta"] {
            fs::create_dir_all(root.join("src").join(m)).expect("mkdir");
            fs::write(root.join(format!("src/{m}/mod.rs")), "pub fn f() {}\n").expect("w");
        }
        let map = init_map(root, &registry()).expect("init").map_dir;
        let before: Vec<(String, String)> =
            ["index.md", "alpha/index.md", "beta/index.md", "scop.toml"]
                .iter()
                .map(|f| {
                    (
                        (*f).to_owned(),
                        fs::read_to_string(map.join(f)).expect("read"),
                    )
                })
                .collect();

        let none = update_map(root, &registry()).expect("update");
        assert!(none.modules.is_empty(), "{:?}", none.modules);

        fs::create_dir_all(root.join("src/gamma")).expect("mkdir");
        fs::write(root.join("src/gamma/mod.rs"), "pub fn g() {}\n").expect("w");
        let added = update_map(root, &registry()).expect("update");
        let ids: Vec<&str> = added.modules.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["gamma"]);
        let gamma = fs::read_to_string(map.join("gamma/index.md")).expect("gamma");
        assert!(gamma.starts_with("---\nid: gamma\nparent: index\n"));
        for (f, text) in &before {
            assert_eq!(&fs::read_to_string(map.join(f)).expect("read"), text, "{f}");
        }
        let lock = LockFile::parse(&fs::read_to_string(map.join("scop.lock")).expect("lock"))
            .expect("lock");
        let gamma_entry = lock
            .scaffold
            .iter()
            .find(|s| s.port == "gamma")
            .expect("tracked");
        assert_eq!(gamma_entry.module.as_deref(), Some("src/gamma"));

        // A deleted scaffold Port stays deleted.
        fs::remove_dir_all(map.join("gamma")).expect("rm");
        assert!(
            update_map(root, &registry())
                .expect("update")
                .modules
                .is_empty()
        );

        // Maps from before `module` existed: known by the id `init` would give.
        let legacy: String = fs::read_to_string(map.join("scop.lock"))
            .expect("lock")
            .split_inclusive('\n')
            .filter(|l| !l.starts_with("module = "))
            .collect();
        fs::write(map.join("scop.lock"), legacy).expect("w");
        let again = update_map(root, &registry()).expect("update");
        let ids: Vec<&str> = again.modules.iter().map(|m| m.id.as_str()).collect();
        assert!(ids.is_empty(), "known by id: {ids:?}");

        let empty = tempfile::tempdir().expect("tempdir");
        assert!(matches!(
            update_map(empty.path(), &registry()),
            Err(ScaffoldError::NoMap(_))
        ));
    }
}
