//! `scopic` CLI — Composition Root (§8.4, §13).
//!
//! Exit codes (§13.3): 0 success · 1 error diagnostics · 2 usage/configuration · 3 internal.

use camino::{Utf8Path, Utf8PathBuf};
use clap::{Parser, Subcommand, ValueEnum};
use scopic_bundle::{EmitMode, emit_bundle};
use scopic_config::MapConfig;
use scopic_drift::{LOCK_FILE, LockAnchor, LockFile};
use scopic_engine::{CompileInputs, CompileMode, CompileOutput, compile};
use scopic_ir::{DiagnosticIR, IR_VERSION, SeverityIR};
use scopic_plugin_api::Registry;
use scopic_scaffold::{ScaffoldError, init_map};
use scopic_server::serve_map_blocking;
use scopic_source::{DiskMapFs, WorktreeSource};
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(
    name = "scopic",
    version,
    about = "Zoomable conceptual maps grounded in live code"
)]
struct Cli {
    /// Map directory (default: search upward from the current directory for `.scopic/scop.toml`).
    #[arg(long, global = true, value_name = "DIR")]
    map: Option<Utf8PathBuf>,
    /// Target root override (default: `[target].path`, relative to the map directory).
    #[arg(long, global = true, value_name = "DIR")]
    repo: Option<Utf8PathBuf>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Generate a scaffold map (`.scopic/`) in the current repository.
    Init {
        /// Repository to scaffold (default: current directory).
        #[arg(value_name = "DIR", default_value = ".")]
        dir: Utf8PathBuf,
    },
    /// Compile the map and emit a static web bundle.
    Build {
        #[arg(long, short = 'o', value_name = "DIR")]
        out: Option<Utf8PathBuf>,
        #[arg(long)]
        single_file: bool,
        /// Emit the bundle even with errors (rendered as placeholders); still exits 1.
        #[arg(long)]
        keep_going: bool,
        /// Like `--keep-going`, but exit 0.
        #[arg(long)]
        allow_errors: bool,
        #[command(flatten)]
        legacy: LegacyRoot,
    },
    /// Validate the map without emitting files.
    Check {
        #[arg(long, value_enum, default_value_t = Format::Human)]
        format: Format,
        /// Treat warnings as errors (`--deny warnings`).
        #[arg(long, value_enum)]
        deny: Option<Deny>,
        #[command(flatten)]
        lock: LockWrites,
        #[command(flatten)]
        legacy: LegacyRoot,
    },
    /// Live preview over HTTP on localhost.
    Serve {
        #[arg(long, short = 'p', default_value_t = 4747)]
        port: u16,
        #[command(flatten)]
        legacy: LegacyRoot,
    },
    /// Print scopic, IR and embedded runtime versions.
    Version,
}

/// `scop.lock` updates (§7.7). Without any of these, `check` never writes.
#[derive(clap::Args, Debug, Default)]
struct LockWrites {
    /// Add lock entries for anchors that have none (or whose entry records another
    /// target).
    #[arg(long)]
    baseline: bool,
    /// Acknowledge the current code of these anchors (`<port-id>/<name>`) or of every
    /// anchor in these Ports (`<port-id>`).
    #[arg(long, value_name = "KEY|PORT", num_args = 1..)]
    ack: Vec<String>,
    /// Acknowledge every baselined anchor whose code changed.
    #[arg(long)]
    ack_all: bool,
}

impl LockWrites {
    fn any(&self) -> bool {
        self.baseline || self.ack_all || !self.ack.is_empty()
    }
}

/// `--root <REPO>` from v0.1 pre-releases; prefer `--map`.
#[derive(clap::Args, Debug)]
struct LegacyRoot {
    #[arg(long, hide = true, value_name = "REPO")]
    root: Option<Utf8PathBuf>,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    Human,
    Json,
    Github,
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
enum Deny {
    Warnings,
}

/// Why the CLI stopped; maps to an exit code (§13.3).
#[derive(Debug)]
enum Failure {
    /// Error diagnostics (already printed).
    Diagnostics,
    /// Usage or configuration error.
    Usage(String),
    /// Internal error.
    Internal(String),
}

impl Failure {
    fn code(&self) -> u8 {
        match self {
            Self::Diagnostics => 1,
            Self::Usage(_) => 2,
            Self::Internal(_) => 3,
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let outcome = catch_unwind(AssertUnwindSafe(|| run(cli)));
    let failure = match outcome {
        Ok(Ok(())) => return ExitCode::SUCCESS,
        Ok(Err(f)) => f,
        Err(panic) => Failure::Internal(format!(
            "SCOP-X900: internal error: {}",
            panic_message(panic.as_ref())
        )),
    };
    match &failure {
        Failure::Diagnostics => {}
        Failure::Usage(msg) | Failure::Internal(msg) => eprintln!("error: {msg}"),
    }
    ExitCode::from(failure.code())
}

fn run(cli: Cli) -> Result<(), Failure> {
    match cli.command {
        Command::Version => {
            println!("scopic {}", env!("CARGO_PKG_VERSION"));
            println!("ir {IR_VERSION}");
            println!("katex {}", scopic_shell::KATEX_VERSION);
            Ok(())
        }
        Command::Init { dir } => {
            let created = init_map(Path::new(dir.as_str())).map_err(|e| match e {
                ScaffoldError::AlreadyExists(_) => Failure::Usage(e.to_string()),
                ScaffoldError::Io { .. } => Failure::Internal(e.to_string()),
            })?;
            println!("Initialized ScOpic map at {}", created.display());
            Ok(())
        }
        Command::Build {
            out,
            single_file,
            keep_going,
            allow_errors,
            legacy,
        } => {
            let project = Project::locate(cli.map, legacy.root, cli.repo)?;
            let compiled = project.compile(CompileMode::Build)?;
            print_human(&compiled.diagnostics);
            let errors = count(&compiled.diagnostics, SeverityIR::Error);
            if errors > 0 && !keep_going && !allow_errors {
                eprintln!(
                    "build failed with {errors} error(s); nothing written (use --keep-going to emit anyway)"
                );
                return Err(Failure::Diagnostics);
            }
            let out_dir = out.unwrap_or_else(|| project.map_dir.join("dist"));
            let mode = if single_file {
                EmitMode::SingleFile
            } else {
                EmitMode::Directory
            };
            emit_bundle(
                Path::new(out_dir.as_str()),
                &compiled.manifest,
                &compiled.ports,
                &compiled.assets,
                &mode,
            )
            .map_err(|e| Failure::Internal(e.to_string()))?;
            println!(
                "Built {} port(s) into {out_dir}",
                compiled.manifest.ports.len()
            );
            if errors > 0 && !allow_errors {
                return Err(Failure::Diagnostics);
            }
            Ok(())
        }
        Command::Check {
            format,
            deny,
            lock,
            legacy,
        } => {
            let mut project = Project::locate(cli.map, legacy.root, cli.repo)?;
            if lock.any() {
                update_lock(&mut project, &lock)?;
            }
            let compiled = project.compile(CompileMode::Check)?;
            report_check(&compiled, &project, format, deny)
        }
        Command::Serve { port, legacy } => {
            let project = Project::locate(cli.map, legacy.root, cli.repo)?;
            let compiled = project.compile(CompileMode::Dev)?;
            print_human(&compiled.diagnostics);
            serve_map_blocking(compiled, port).map_err(|e| Failure::Internal(e.to_string()))
        }
    }
}

/// Print check diagnostics in the requested format; error diagnostics (or warnings
/// with `--deny warnings`) fail with exit code 1.
fn report_check(
    compiled: &CompileOutput,
    project: &Project,
    format: Format,
    deny: Option<Deny>,
) -> Result<(), Failure> {
    let errors = count(&compiled.diagnostics, SeverityIR::Error);
    let warnings = count(&compiled.diagnostics, SeverityIR::Warning);
    let ok = errors == 0 && (deny.is_none() || warnings == 0);
    match format {
        Format::Human => {
            print_human(&compiled.diagnostics);
            if ok {
                println!(
                    "Check passed ({} port(s), {warnings} warning(s))",
                    compiled.manifest.ports.len()
                );
            } else {
                eprintln!("check failed: {errors} error(s), {warnings} warning(s)");
            }
        }
        Format::Json => print_json(&compiled.diagnostics, ok)?,
        Format::Github => print_github(&compiled.diagnostics, &project.map_dir),
    }
    if ok {
        Ok(())
    } else {
        Err(Failure::Diagnostics)
    }
}

/// Apply `--baseline` / `--ack` / `--ack-all` to `scop.lock` (§7.7) and write it
/// atomically when it changed. Broken anchors are never written.
fn update_lock(project: &mut Project, writes: &LockWrites) -> Result<(), Failure> {
    let compiled = project.compile(CompileMode::Check)?;
    let observed = &compiled.observed;
    let mut lock = project.lock.clone().unwrap_or_default();
    let (mut baselined, mut acked) = (0usize, 0usize);

    if writes.baseline {
        for (key, entry) in observed {
            // Missing, or recorded for another target/kind (the argument was edited).
            let applies = lock
                .anchors
                .get(key)
                .is_some_and(|b| b.target == entry.target && b.kind == entry.kind);
            if !applies {
                lock.anchors.insert(key.clone(), entry.clone());
                baselined += 1;
            }
        }
    }
    let mut ack = |lock: &mut LockFile, key: &String, entry: &LockAnchor| {
        if lock.anchors.get(key) != Some(entry) {
            lock.anchors.insert(key.clone(), entry.clone());
            acked += 1;
        }
    };
    for sel in &writes.ack {
        let prefix = format!("{sel}/");
        let matched: Vec<_> = observed
            .iter()
            .filter(|(key, _)| *key == sel || key.starts_with(&prefix))
            .collect();
        if matched.is_empty() {
            return Err(Failure::Usage(format!(
                "--ack `{sel}`: no resolvable anchor with that key or in that Port"
            )));
        }
        for (key, entry) in matched {
            ack(&mut lock, key, entry);
        }
    }
    if writes.ack_all {
        let baselined_keys: Vec<String> = lock.anchors.keys().cloned().collect();
        for key in &baselined_keys {
            if let Some(entry) = observed.get(key) {
                ack(&mut lock, key, entry);
            }
        }
    }

    if project.lock.as_ref() != Some(&lock) {
        write_atomic(&project.map_dir.join(LOCK_FILE), &lock.to_toml_string())?;
        project.lock = Some(lock);
    }
    println!("{LOCK_FILE}: {baselined} baselined, {acked} acknowledged");
    Ok(())
}

/// Temp file in the same directory + rename (§7.7 writer rules).
fn write_atomic(path: &Utf8Path, text: &str) -> Result<(), Failure> {
    let dir = path.parent().unwrap_or_else(|| Utf8Path::new("."));
    let fail = |e: &dyn std::fmt::Display| Failure::Internal(format!("cannot write `{path}`: {e}"));
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| fail(&e))?;
    tmp.write_all(text.as_bytes()).map_err(|e| fail(&e))?;
    tmp.persist(path).map_err(|e| fail(&e.error))?;
    Ok(())
}

/// A located map: its directory, parsed config and target root.
struct Project {
    /// As given or found (relative to the current directory when discovered).
    map_dir: Utf8PathBuf,
    config: MapConfig,
    target_root: Utf8PathBuf,
    /// `scop.lock`, if present.
    lock: Option<LockFile>,
}

impl Project {
    fn locate(
        map: Option<Utf8PathBuf>,
        legacy_root: Option<Utf8PathBuf>,
        repo: Option<Utf8PathBuf>,
    ) -> Result<Self, Failure> {
        let map_dir = match (map, legacy_root) {
            (Some(m), _) => explicit_map_dir(&m)?,
            (None, Some(root)) => explicit_map_dir(&root.join(".scopic"))?,
            (None, None) => discover_map_dir()?,
        };
        let toml_path = map_dir.join("scop.toml");
        let raw = fs::read_to_string(&toml_path)
            .map_err(|e| Failure::Usage(format!("SCOP-C000: cannot read `{toml_path}`: {e}")))?;
        let config = MapConfig::from_toml_str(&raw)
            .map_err(|e| Failure::Usage(format!("SCOP-C002: invalid `{toml_path}`: {e}")))?;
        let target_root = match repo {
            Some(r) => r,
            None => map_dir.join(&config.target.path),
        };
        if !target_root.is_dir() {
            return Err(Failure::Usage(format!(
                "SCOP-C004: target root `{target_root}` does not exist (check `[target].path` or pass --repo)"
            )));
        }
        let lock_path = map_dir.join(LOCK_FILE);
        let lock =
            match fs::read_to_string(&lock_path) {
                Ok(text) => Some(LockFile::parse(&text).map_err(|e| {
                    Failure::Usage(format!("SCOP-C001: invalid `{lock_path}`: {e}"))
                })?),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => {
                    return Err(Failure::Usage(format!(
                        "SCOP-C001: cannot read `{lock_path}`: {e}"
                    )));
                }
            };
        Ok(Self {
            map_dir,
            config,
            target_root,
            lock,
        })
    }

    fn compile(&self, mode: CompileMode) -> Result<CompileOutput, Failure> {
        let map_fs = DiskMapFs::new(self.map_dir.clone());
        let src_fs = WorktreeSource::new(self.target_root.clone());
        let reg = build_registry();
        compile(&CompileInputs {
            config: &self.config,
            map_files: &map_fs,
            source: &src_fs,
            registry: &reg,
            mode,
            lock: self.lock.as_ref(),
        })
        .map_err(|e| match e {
            scopic_engine::CompileError::MissingRootPort(_) => {
                Failure::Usage(format!("SCOP-T301: {e}"))
            }
            other => Failure::Internal(other.to_string()),
        })
    }
}

/// `--map DIR` names the map directory; a repository containing `.scopic/` is accepted too.
fn explicit_map_dir(dir: &Utf8Path) -> Result<Utf8PathBuf, Failure> {
    if dir.join("scop.toml").is_file() {
        return Ok(dir.to_owned());
    }
    let nested = dir.join(".scopic");
    if nested.join("scop.toml").is_file() {
        return Ok(nested);
    }
    Err(Failure::Usage(format!(
        "no `scop.toml` in `{dir}` (run `scopic init` first)"
    )))
}

/// Search upward from the current directory for `.scopic/scop.toml` (§13.1).
fn discover_map_dir() -> Result<Utf8PathBuf, Failure> {
    let cwd = std::env::current_dir()
        .map_err(|e| Failure::Usage(format!("cannot read the current directory: {e}")))?;
    let cwd = Utf8PathBuf::from_path_buf(cwd)
        .map_err(|p| Failure::Usage(format!("non-UTF-8 path `{}`", p.display())))?;
    if cwd.join("scop.toml").is_file() {
        return Ok(Utf8PathBuf::from("."));
    }
    // Report paths relative to the current directory where possible.
    let mut rel = Utf8PathBuf::new();
    for dir in cwd.ancestors() {
        if dir.join(".scopic").join("scop.toml").is_file() {
            return Ok(if rel.as_str().is_empty() {
                Utf8PathBuf::from(".scopic")
            } else {
                rel.join(".scopic")
            });
        }
        rel.push("..");
    }
    Err(Failure::Usage(
        "no `.scopic/scop.toml` found here or in any parent directory (run `scopic init`, or pass --map)"
            .to_owned(),
    ))
}

fn build_registry() -> Registry {
    let mut builder = Registry::builder();
    scopic_symbols::register_builtins(&mut builder);
    scopic_render::register_builtins(&mut builder);
    builder.build()
}

fn count(diags: &[DiagnosticIR], severity: SeverityIR) -> usize {
    diags.iter().filter(|d| d.severity == severity).count()
}

fn severity_label(s: SeverityIR) -> &'static str {
    match s {
        SeverityIR::Error => "error",
        SeverityIR::Warning => "warning",
        SeverityIR::Info => "info",
        SeverityIR::Hint => "hint",
    }
}

/// `file:line:col: severity[CODE]: message` (+ `help:` line), stderr.
fn print_human(diags: &[DiagnosticIR]) {
    let mut out = String::new();
    for d in diags {
        if let Some(s) = &d.span {
            let _ = write!(out, "{}:{}:{}: ", s.file, s.line, s.col);
        } else if let Some(p) = &d.port {
            let _ = write!(out, "[{p}] ");
        }
        let _ = writeln!(
            out,
            "{}[{}]: {}",
            severity_label(d.severity),
            d.code,
            d.message
        );
        if let Some(h) = &d.help {
            let _ = writeln!(out, "  help: {h}");
        }
    }
    let _ = std::io::stderr().write_all(out.as_bytes());
}

/// §13.2 json: one document on stdout.
fn print_json(diags: &[DiagnosticIR], ok: bool) -> Result<(), Failure> {
    let doc = serde_json::json!({
        "scopic": env!("CARGO_PKG_VERSION"),
        "ir_version": IR_VERSION,
        "diagnostics": diags,
        "ok": ok,
    });
    let text = serde_json::to_string_pretty(&doc).map_err(|e| Failure::Internal(e.to_string()))?;
    println!("{text}");
    Ok(())
}

/// §13.2 github: workflow annotations; map-relative span paths are made repo-relative.
fn print_github(diags: &[DiagnosticIR], map_dir: &Utf8Path) {
    for d in diags {
        let level = match d.severity {
            SeverityIR::Error => "error",
            SeverityIR::Warning => "warning",
            SeverityIR::Info | SeverityIR::Hint => "notice",
        };
        let mut props = Vec::new();
        if let Some(s) = &d.span {
            let file = match s.origin {
                scopic_ir::SpanOriginIR::Map => {
                    // Annotations want `/` separators on every OS.
                    let base = map_dir.as_str().replace('\\', "/");
                    if base == "." {
                        s.file.clone()
                    } else {
                        format!("{}/{}", base.trim_end_matches('/'), s.file)
                    }
                }
                scopic_ir::SpanOriginIR::Target => s.file.clone(),
            };
            props.push(format!("file={}", gh_escape_prop(&file)));
            props.push(format!("line={}", s.line));
            props.push(format!("col={}", s.col));
        }
        props.push(format!("title={}", gh_escape_prop(&d.code)));
        println!(
            "::{level} {}::{}",
            props.join(","),
            gh_escape_data(&d.message)
        );
    }
}

fn gh_escape_data(s: &str) -> String {
    s.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

fn gh_escape_prop(s: &str) -> String {
    gh_escape_data(s).replace(':', "%3A").replace(',', "%2C")
}

fn panic_message(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panic".to_owned())
}
