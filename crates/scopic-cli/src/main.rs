//! `scopic` CLI — Composition Root (§8.4, §13).
//!
//! Exit codes (§13.3): 0 success · 1 error diagnostics · 2 usage/configuration · 3 internal.

use camino::{Utf8Path, Utf8PathBuf};
use clap::{Parser, Subcommand, ValueEnum};
use scopic_bundle::{BundleError, EmitMode, SizeReport, emit_bundle_with};
use scopic_config::MapConfig;
use scopic_drift::{LOCK_FILE, LockAnchor, LockFile};
use scopic_engine::{CompileCache, CompileInputs, CompileMode, CompileOutput, Relocation, compile};
use scopic_ir::{DiagnosticIR, DriftSummaryIR, IR_VERSION, SeverityIR, SpanOriginIR};
use scopic_plugin_api::Registry;
use scopic_scaffold::{
    ScaffoldError, TargetToml, init_map, init_map_in, update_map, update_map_in,
};
use scopic_server::{DevHost, DevOptions, WatchRoots, serve_dev_blocking};
use scopic_source::{DiskMapFs, WorktreeSource, normalize_rel_path};
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;

#[derive(Parser, Debug)]
#[command(
    name = "scopic",
    version,
    about = "ScOpic: zoom into how your code is understood"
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
        /// Add scaffold Ports for new module roots only; existing files are never
        /// changed (G-6).
        #[arg(long)]
        update: bool,
        /// Create an external map in this directory for the repository (`--repo`, else
        /// DIR), pinned to its current revision (§9.3). The repository is only read.
        #[arg(long, value_name = "MAP_DIR", conflicts_with = "update")]
        external: Option<Utf8PathBuf>,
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
        /// Size report: a table, or JSON on stdout for CI tracking (§11.7).
        #[arg(long, value_enum, default_value_t = ReportFormat::Human)]
        report: ReportFormat,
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
        /// Record the target's current revision (and remote) in `[target]` of
        /// scop.toml (§9.3). Only the map dir is written.
        #[arg(long)]
        repin: bool,
    },
    /// Live preview over HTTP on localhost.
    Serve {
        /// Port (default: `[serve].port`, else 4747; `0` = any free port).
        #[arg(long, short = 'p')]
        port: Option<u16>,
        /// Serve one compile; do not watch for changes.
        #[arg(long)]
        no_watch: bool,
    },
    /// Print scopic, IR and embedded runtime versions.
    Version,
}

/// `scop.lock` updates (§7.7). Without any of these, `check` never writes.
#[derive(clap::Args, Debug, Default)]
#[allow(clippy::struct_excessive_bools)] // independent CLI flags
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
    /// Rewrite the `{anchor}` argument of Moved anchors in their Port files to the
    /// new location, and update `scop.lock`.
    #[arg(long)]
    fix_moved: bool,
    /// With `--baseline`: rebuild `scop.lock` entries that have Git conflict markers
    /// from current sources.
    #[arg(long, requires = "baseline")]
    resolve_lock_conflicts: bool,
    /// Write each Port's implicit id into its frontmatter.
    #[arg(long)]
    fix_ids: bool,
}

impl LockWrites {
    fn any(&self) -> bool {
        self.baseline || self.ack_all || self.fix_moved || !self.ack.is_empty()
    }
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
enum ReportFormat {
    Human,
    Json,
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
            println!("{}", version_line());
            Ok(())
        }
        Command::Init {
            dir,
            update,
            external,
        } => match external {
            Some(map_dir) => init_external(&map_dir, cli.repo.as_deref().unwrap_or(&dir)),
            None if update && cli.map.is_some() => {
                let project = Project::locate(cli.map, cli.repo)?;
                init_in(&project.target_root, &project.map_dir, true)
            }
            None => init(&dir, update),
        },
        Command::Build {
            out,
            single_file,
            keep_going,
            allow_errors,
            report,
        } => {
            let project = Project::locate(cli.map, cli.repo)?;
            build(
                &project,
                out,
                single_file,
                keep_going || allow_errors,
                allow_errors,
                report,
            )
        }
        Command::Check {
            format,
            deny,
            lock,
            repin,
        } => {
            let mut project = Project::locate(cli.map.clone(), cli.repo.clone())?;
            if repin {
                repin_target(&project)?;
                project = Project::locate(cli.map, cli.repo)?;
            }
            if lock.resolve_lock_conflicts {
                resolve_lock_conflicts(&mut project)?;
            }
            if lock.fix_ids {
                fix_ids(&project)?;
            }
            if lock.any() {
                update_lock(&mut project, &lock)?;
            }
            let compiled = project.compile(CompileMode::Check)?;
            report_check(&compiled, &project, format, deny)
        }
        Command::Serve { port, no_watch } => {
            let project = Project::locate(cli.map, cli.repo.clone())?;
            let compiled = project.compile(CompileMode::Dev)?;
            print_human(&compiled.diagnostics);
            let map_dir = project.map_dir.clone();
            let watch = (!no_watch).then(|| WatchRoots {
                map_dir: map_dir.clone().into_std_path_buf(),
                target_root: project.target_root.clone().into_std_path_buf(),
            });
            let port = port.or(project.config.serve.port).unwrap_or(DEFAULT_PORT);
            let opts = DevOptions {
                port,
                watch,
                host: Arc::new(CliHost {
                    map_dir,
                    repo: cli.repo,
                    cache: CompileCache::new(),
                    last_hash: std::sync::Mutex::new(compiled.manifest.content_hash.clone()),
                }),
            };
            serve_dev_blocking(compiled, opts).map_err(|e| Failure::Internal(e.to_string()))
        }
    }
}

const DEFAULT_PORT: u16 = 4747;

/// `serve`'s host: compiles, writes `scop.lock`, opens the editor.
struct CliHost {
    map_dir: Utf8PathBuf,
    /// `--repo`, kept for every recompile (R-M3).
    repo: Option<Utf8PathBuf>,
    cache: CompileCache,
    /// Manifest hash of the last compile, to report only rebuilds that changed the map.
    last_hash: std::sync::Mutex<String>,
}

impl DevHost for CliHost {
    fn compile(&self) -> Result<CompileOutput, String> {
        recompile(
            &self.map_dir,
            self.repo.as_ref(),
            &self.cache,
            &self.last_hash,
        )
    }

    /// Auto-baseline and "Mark reviewed": the lock is re-read from disk, so edits
    /// since the last compile (e.g. `git pull`) are kept.
    fn write_lock(
        &self,
        keys: &[String],
        observed: &CompileOutput,
    ) -> Result<Option<String>, String> {
        let project = locate_for_host(&self.map_dir, self.repo.as_ref())?;
        if project.lock_conflict.is_some() {
            return Err(format!(
                "{LOCK_FILE} has merge conflicts; run `scopic check --baseline --resolve-lock-conflicts`"
            ));
        }
        let mut lock = project.lock.clone().unwrap_or_default();
        for key in keys {
            let entry = observed
                .observed
                .get(key)
                .ok_or_else(|| format!("anchor `{key}` does not resolve; nothing to record"))?;
            lock.anchors.insert(key.clone(), entry.clone());
        }
        if project.lock.as_ref() == Some(&lock) {
            return Ok(None);
        }
        let text = lock.to_toml_string();
        write_atomic(&project.map_dir.join(LOCK_FILE), &text).map_err(|f| failure_text(&f))?;
        Ok(Some(text))
    }

    fn open_in_editor(&self, origin: SpanOriginIR, file: &str, line: u32) -> Result<(), String> {
        let project = locate_for_host(&self.map_dir, self.repo.as_ref())?;
        let rel = normalize_rel_path(file).map_err(|e| e.to_string())?;
        let base = match origin {
            SpanOriginIR::Map => &project.map_dir,
            SpanOriginIR::Target => &project.target_root,
        };
        let path = base.join(&rel);
        if !path.is_file() {
            return Err(format!("`{path}` does not exist"));
        }
        let template = project.config.serve.editor.clone().unwrap_or_else(|| {
            default_editor_template(
                std::env::var("VISUAL")
                    .or_else(|_| std::env::var("EDITOR"))
                    .ok(),
            )
        });
        let argv = editor_command(&template, path.as_str(), line)?;
        let mut child = std::process::Command::new(&argv[0])
            .args(&argv[1..])
            .spawn()
            .map_err(|e| format!("cannot start `{}`: {e}", argv[0]))?;
        // Reap the editor launcher when it exits; never block the server.
        std::thread::spawn(move || child.wait());
        Ok(())
    }
}

fn locate_for_host(map_dir: &Utf8Path, repo: Option<&Utf8PathBuf>) -> Result<Project, String> {
    Project::locate(Some(map_dir.to_owned()), repo.cloned()).map_err(|f| failure_text(&f))
}

fn failure_text(f: &Failure) -> String {
    match f {
        Failure::Usage(m) | Failure::Internal(m) => m.clone(),
        Failure::Diagnostics => "diagnostics".to_owned(),
    }
}

/// `$VISUAL`/`$EDITOR` when it is a known GUI editor, else VS Code (§10.8).
/// Terminal editors are skipped: the server has no terminal to give them.
fn default_editor_template(env_editor: Option<String>) -> String {
    const FALLBACK: &str = "code --goto {file}:{line}";
    let Some(ed) = env_editor.filter(|e| !e.trim().is_empty()) else {
        return FALLBACK.to_owned();
    };
    let program = shell_words::split(&ed)
        .ok()
        .and_then(|w| w.into_iter().next())
        .unwrap_or_default();
    let name = Utf8Path::new(&program)
        .file_stem()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match name.as_str() {
        "code" | "code-insiders" | "codium" | "cursor" | "windsurf" => {
            format!("{ed} --goto {{file}}:{{line}}")
        }
        "subl" | "zed" | "idea" | "clion" | "pycharm" | "rustrover" => {
            format!("{ed} {{file}}:{{line}}")
        }
        "gvim" | "mvim" | "kate" => format!("{ed} +{{line}} {{file}}"),
        _ => FALLBACK.to_owned(),
    }
}

/// Split the template into words first, then substitute, so paths with spaces stay
/// one argument; no shell is involved (§14.3).
fn editor_command(template: &str, file: &str, line: u32) -> Result<Vec<String>, String> {
    let words = shell_words::split(template).map_err(|e| format!("invalid [serve].editor: {e}"))?;
    if words.is_empty() {
        return Err("empty [serve].editor".to_owned());
    }
    Ok(words
        .into_iter()
        .map(|w| {
            w.replace("{file}", file)
                .replace("{line}", &line.to_string())
        })
        .collect())
}

/// One live recompile for `serve`: `scop.toml` and `scop.lock` are re-read, so
/// config and lock edits apply. `Err` keeps the last good map (§10.6).
/// Only rebuilds that change the map are printed: a log file inside the watched
/// tree must not turn the server's own output into an endless rebuild loop.
fn recompile(
    map_dir: &Utf8Path,
    repo: Option<&Utf8PathBuf>,
    cache: &CompileCache,
    last_hash: &std::sync::Mutex<String>,
) -> Result<CompileOutput, String> {
    let project =
        Project::locate(Some(map_dir.to_owned()), repo.cloned()).map_err(|f| match f {
            Failure::Usage(m) | Failure::Internal(m) => m,
            Failure::Diagnostics => "configuration errors".to_owned(),
        })?;
    let started = std::time::Instant::now();
    let out = project
        .compile_with(CompileMode::Dev, Some(cache))
        .map_err(|f| match f {
            Failure::Usage(m) | Failure::Internal(m) => m,
            Failure::Diagnostics => "compile errors".to_owned(),
        })?;
    let changed = match last_hash.lock() {
        Ok(mut last) => {
            let changed = *last != out.manifest.content_hash;
            last.clone_from(&out.manifest.content_hash);
            changed
        }
        Err(_) => true,
    };
    if changed {
        let errors = count(&out.diagnostics, SeverityIR::Error);
        let warnings = count(&out.diagnostics, SeverityIR::Warning);
        println!(
            "rebuilt in {} ms: {} port(s), {errors} error(s), {warnings} warning(s)",
            started.elapsed().as_millis(),
            out.manifest.ports.len()
        );
    }
    Ok(out)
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
            let drift = drift_summary(compiled);
            if drift.fresh + drift.moved + drift.changed + drift.broken > 0 {
                println!(
                    "Drift: {} fresh, {} moved, {} changed, {} broken",
                    drift.fresh, drift.moved, drift.changed, drift.broken
                );
            }
            if ok {
                println!(
                    "Check passed ({} port(s), {warnings} warning(s))",
                    compiled.manifest.ports.len()
                );
            } else {
                eprintln!("check failed: {errors} error(s), {warnings} warning(s)");
            }
        }
        Format::Json => print_json(compiled, ok)?,
        Format::Github => print_github(&compiled.diagnostics, &project.map_dir),
    }
    if ok {
        Ok(())
    } else {
        Err(Failure::Diagnostics)
    }
}

/// `scopic build` (§11): compile, emit, check the size budgets (§11.7) and report.
fn build(
    project: &Project,
    out: Option<Utf8PathBuf>,
    single_file: bool,
    keep_going: bool,
    allow_errors: bool,
    report: ReportFormat,
) -> Result<(), Failure> {
    let mut compiled = project.compile(CompileMode::Build)?;
    if let Some(notice) = licence_notice(project, &compiled) {
        compiled.diagnostics.push(notice);
    }
    print_human(&compiled.diagnostics);
    let mut errors = count(&compiled.diagnostics, SeverityIR::Error);
    // `[build].strict`: warnings fail the build like errors (§3.2).
    if project.config.build.strict {
        errors += count(&compiled.diagnostics, SeverityIR::Warning);
    }
    if errors > 0 && !keep_going {
        eprintln!(
            "build failed with {errors} error(s); nothing written (use --keep-going to emit anyway)"
        );
        return Err(Failure::Diagnostics);
    }
    let out_dir = out.unwrap_or_else(|| project.map_dir.join(&project.config.build.output));
    let mode = if single_file {
        EmitMode::SingleFile
    } else {
        EmitMode::Directory
    };
    let budget = project.config.build.budget;
    // B602 refuses to write unless the build is asked to go on regardless.
    let hard_max = if keep_going {
        0
    } else {
        budget.single_file_max
    };
    let size = match emit_bundle_with(
        Path::new(out_dir.as_str()),
        &compiled.manifest,
        &compiled.ports,
        &compiled.assets,
        &mode,
        hard_max,
    ) {
        Ok(size) => size,
        Err(e @ BundleError::OverBudget { .. }) => {
            print_human(&[budget_diag(
                "SCOP-B602",
                SeverityIR::Error,
                None,
                e.to_string(),
            )]);
            eprintln!("nothing written (use --keep-going to emit anyway)");
            return Err(Failure::Diagnostics);
        }
        Err(e) => return Err(Failure::Internal(e.to_string())),
    };
    if single_file {
        name_single_file(&out_dir, &project.config)?;
    }
    let budget_diags = budget_diagnostics(&size, &budget, single_file);
    print_human(&budget_diags);
    match report {
        ReportFormat::Json => {
            let codes: Vec<&str> = budget_diags.iter().map(|d| d.code.as_str()).collect();
            let json = serde_json::json!({
                "out": out_dir.as_str(),
                "size": size,
                "budget": {
                    "single_file_warn": budget.single_file_warn,
                    "single_file_max": budget.single_file_max,
                    "shard_warn": budget.shard_warn,
                },
                "diagnostics": codes,
            });
            println!("{json:#}");
        }
        ReportFormat::Human => {
            println!(
                "Built {} port(s) into {out_dir}",
                compiled.manifest.ports.len()
            );
            print!("{}", size_table(&size, &budget, single_file));
        }
    }
    let over = budget_diags.iter().any(|d| d.severity == SeverityIR::Error);
    if (errors > 0 || over) && !allow_errors {
        return Err(Failure::Diagnostics);
    }
    Ok(())
}

/// `[build].single_file_name` (default `index.html`; `{map_slug}` is the map title as
/// an id): the single file is written as `index.html` and renamed.
fn name_single_file(out_dir: &Utf8Path, config: &MapConfig) -> Result<(), Failure> {
    let name = config
        .build
        .single_file_name
        .replace("{map_slug}", &map_slug(&config.map.title));
    if name == "index.html" {
        return Ok(());
    }
    if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
        return Err(Failure::Usage(format!(
            "SCOP-C002: `[build].single_file_name` must be a plain file name, not `{name}`"
        )));
    }
    fs::rename(out_dir.join("index.html"), out_dir.join(&name))
        .map_err(|e| Failure::Internal(format!("cannot name the bundle `{name}`: {e}")))
}

/// `Heat Equation, End to End` → `heat-equation-end-to-end`.
fn map_slug(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_end_matches('-');
    if out.is_empty() {
        "map".to_owned()
    } else {
        out.to_owned()
    }
}

fn budget_diag(
    code: &str,
    severity: SeverityIR,
    port: Option<&str>,
    message: String,
) -> DiagnosticIR {
    DiagnosticIR {
        code: code.to_owned(),
        severity,
        message,
        port: port.map(str::to_owned),
        block: None,
        span: None,
        help: Some(
            "see the size report; budgets are set in `[build.budget]` of scop.toml \
             (\"0\" disables one)"
                .to_owned(),
        ),
        related: Vec::new(),
    }
}

/// `SCOP-B601` / `B602` (single file) and `B603` (per Port shard), §11.7.
fn budget_diagnostics(
    size: &SizeReport,
    budget: &scopic_config::BudgetSection,
    single_file: bool,
) -> Vec<DiagnosticIR> {
    let mut out = Vec::new();
    if single_file && budget.single_file_max > 0 && size.total > budget.single_file_max {
        out.push(budget_diag(
            "SCOP-B602",
            SeverityIR::Error,
            None,
            format!(
                "single file is {}, over the {} maximum",
                human_bytes(size.total),
                human_bytes(budget.single_file_max)
            ),
        ));
    } else if single_file && budget.single_file_warn > 0 && size.total > budget.single_file_warn {
        out.push(budget_diag(
            "SCOP-B601",
            SeverityIR::Warning,
            None,
            format!(
                "single file is {}, over the {} warning budget",
                human_bytes(size.total),
                human_bytes(budget.single_file_warn)
            ),
        ));
    }
    if budget.shard_warn > 0 {
        for p in size.ports.iter().filter(|p| p.bytes > budget.shard_warn) {
            out.push(budget_diag(
                "SCOP-B603",
                SeverityIR::Warning,
                Some(&p.name),
                format!(
                    "Port shard is {}, over the {} budget; consider splitting the Port",
                    human_bytes(p.bytes),
                    human_bytes(budget.shard_warn)
                ),
            ));
        }
    }
    out
}

/// The §11.7 table.
fn size_table(size: &SizeReport, budget: &scopic_config::BudgetSection, single: bool) -> String {
    let mut out = String::new();
    let top = |items: &[scopic_bundle::SizeItem]| -> String {
        items
            .iter()
            .take(2)
            .map(|i| format!("{} {}", i.name, human_bytes(i.bytes)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let sum = |items: &[scopic_bundle::SizeItem]| items.iter().map(|i| i.bytes).sum::<u64>();
    let what = if single { "single file" } else { "folder" };
    let _ = write!(out, "  {what}  {}", human_bytes(size.total));
    if single {
        let _ = write!(
            out,
            "  (budget: warn {} · max {})",
            human_bytes(budget.single_file_warn),
            human_bytes(budget.single_file_max)
        );
    }
    out.push('\n');
    let _ = writeln!(out, "    shell        {:>10}", human_bytes(size.shell));
    let _ = writeln!(out, "    manifest     {:>10}", human_bytes(size.manifest));
    let _ = writeln!(
        out,
        "    ports ({:>3})  {:>10}   largest: {}",
        size.ports.len(),
        human_bytes(sum(&size.ports)),
        top(&size.ports)
    );
    if !size.assets.is_empty() {
        let _ = writeln!(
            out,
            "    assets ({:>2}) {:>10}   largest: {}",
            size.assets.len(),
            human_bytes(sum(&size.assets)),
            top(&size.assets)
        );
    }
    if !size.runtimes.is_empty() {
        let list: Vec<String> = size
            .runtimes
            .iter()
            .map(|r| format!("{} {}", r.name, human_bytes(r.bytes)))
            .collect();
        let _ = writeln!(
            out,
            "    runtimes     {:>10}   {}{}",
            human_bytes(sum(&size.runtimes)),
            list.join(" · "),
            if single { " (base64 +33%)" } else { "" }
        );
    }
    out
}

/// `1.39 MiB`, `612 KiB`, `900 B`.
fn human_bytes(n: u64) -> String {
    #[allow(clippy::cast_precision_loss)]
    let f = n as f64;
    if n >= 1 << 20 {
        format!("{:.2} MiB", f / f64::from(1 << 20))
    } else if n >= 1 << 10 {
        format!("{:.0} KiB", f / 1024.0)
    } else {
        format!("{n} B")
    }
}

/// `scopic init` (§5.8): scaffold the map, baseline its anchors so that `check` passes
/// right away, and say what was generated.
fn init(dir: &Utf8Path, update: bool) -> Result<(), Failure> {
    let root = Path::new(dir.as_str());
    let result = if update {
        update_map(root, registry())
    } else {
        init_map(root, registry())
    };
    report_init(result, update, None)
}

/// `init --update --map DIR [--repo R]`: the map need not be `.scopic/`.
fn init_in(target_root: &Utf8Path, map_dir: &Utf8Path, update: bool) -> Result<(), Failure> {
    let result = update_map_in(
        Path::new(target_root.as_str()),
        Path::new(map_dir.as_str()),
        registry(),
    );
    report_init(result, update, Some(target_root))
}

/// `scopic init --external <MAP_DIR> --repo <REPO>` (§9.3, Workflow D): scaffold a map
/// outside the repository, with `[target]` path, remote and revision recorded.
fn init_external(map_dir: &Utf8Path, repo: &Utf8Path) -> Result<(), Failure> {
    if !repo.is_dir() {
        return Err(Failure::Usage(format!(
            "SCOP-C004: repository `{repo}` does not exist"
        )));
    }
    let info = scopic_source::git::discover(repo);
    // Checked before anything is created: the repository is never written (R-E1).
    let inside = match (absolute_lexical(map_dir), repo.canonicalize_utf8()) {
        (Some(m), Ok(r)) => m.starts_with(&r),
        _ => false,
    };
    if inside {
        return Err(Failure::Usage(format!(
            "`{map_dir}` is inside `{repo}`; an external map lives outside the repository \
             (use `scopic init` for an in-repo map)"
        )));
    }
    fs::create_dir_all(map_dir)
        .map_err(|e| Failure::Internal(format!("cannot create `{map_dir}`: {e}")))?;
    let target = TargetToml {
        path: relative_path(map_dir, repo),
        remote: info.as_ref().and_then(|i| i.remote.clone()),
        revision: info.as_ref().and_then(|i| i.revision.clone()),
    };
    let result = init_map_in(
        Path::new(repo.as_str()),
        Path::new(map_dir.as_str()),
        &target,
        registry(),
    );
    report_init(result, false, Some(repo))?;
    match (&target.revision, &target.remote) {
        (Some(rev), remote) => println!(
            "Pinned to {}{}.",
            &rev[..rev.len().min(12)],
            of_remote(remote.as_deref())
        ),
        (None, _) => println!(
            "note: SCOP-B611: `{repo}` is not a Git repository (or has no commit); no revision pinned"
        ),
    }
    Ok(())
}

/// `p` made absolute without requiring it to exist: the longest existing ancestor is
/// canonicalised and the rest appended (`..` in the rest is resolved lexically).
fn absolute_lexical(p: &Utf8Path) -> Option<Utf8PathBuf> {
    let mut rest: Vec<String> = Vec::new();
    let mut cur = p.to_owned();
    loop {
        if let Ok(mut out) = cur.canonicalize_utf8() {
            for part in rest.iter().rev() {
                match part.as_str() {
                    ".." => {
                        out.pop();
                    }
                    "." => {}
                    n => out.push(n),
                }
            }
            return Some(out);
        }
        let name = cur.file_name()?.to_owned();
        rest.push(name);
        cur = match cur.parent() {
            Some(parent) if !parent.as_str().is_empty() => parent.to_owned(),
            _ => Utf8PathBuf::from("."),
        };
    }
}

/// `" of <remote>"`, or nothing without a remote.
fn of_remote(remote: Option<&str>) -> String {
    match remote {
        Some(r) => format!(" of {r}"),
        None => String::new(),
    }
}

/// `to` relative to `from` with `/` separators, for `[target].path`; absolute when the
/// two share no root (another drive on Windows).
fn relative_path(from: &Utf8Path, to: &Utf8Path) -> String {
    let (Ok(from), Ok(to)) = (from.canonicalize_utf8(), to.canonicalize_utf8()) else {
        return to.as_str().replace('\\', "/");
    };
    let a: Vec<_> = from.components().collect();
    let b: Vec<_> = to.components().collect();
    let common = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    if common == 0 {
        return to.as_str().replace('\\', "/");
    }
    let mut parts: Vec<String> = vec!["..".to_owned(); a.len() - common];
    parts.extend(b[common..].iter().map(|c| c.as_str().to_owned()));
    if parts.is_empty() {
        ".".to_owned()
    } else {
        parts.join("/")
    }
}

/// `check --repin` (§9.3): write the target's revision and remote into `[target]`.
fn repin_target(project: &Project) -> Result<(), Failure> {
    let Some(info) = scopic_source::git::discover(&project.target_root) else {
        return Err(Failure::Usage(format!(
            "SCOP-B611: `{}` is not in a Git repository; there is no revision to pin",
            project.target_root
        )));
    };
    let Some(rev) = info.revision else {
        return Err(Failure::Usage(format!(
            "`{}`: HEAD does not resolve to a commit; nothing to pin",
            project.target_root
        )));
    };
    let path = project.map_dir.join("scop.toml");
    let text = fs::read_to_string(&path)
        .map_err(|e| Failure::Internal(format!("cannot read `{path}`: {e}")))?;
    let mut keys = vec![("revision", rev.as_str())];
    if let Some(r) = info.remote.as_deref() {
        keys.push(("remote", r));
    }
    let edited = set_target_keys(&text, &keys);
    if edited != text {
        write_atomic(&path, &edited)?;
    }
    eprintln!(
        "Pinned to {}{}.",
        &rev[..rev.len().min(12)],
        of_remote(info.remote.as_deref())
    );
    Ok(())
}

/// Set `key = "value"` in the `[target]` table of `text`, keeping every other line,
/// comment and the key order; a missing key goes after the table's last key, a missing
/// table at the end.
fn set_target_keys(text: &str, keys: &[(&str, &str)]) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let header = lines.iter().position(|l| l.trim() == "[target]");
    let Some(start) = header else {
        let mut out = text.trim_end().to_owned();
        out.push_str("\n\n[target]\n");
        for (k, v) in keys {
            let _ = writeln!(out, "{k} = {}", toml_quote(v));
        }
        return out;
    };
    for (k, v) in keys {
        let end = lines[start + 1..]
            .iter()
            .position(|l| l.trim_start().starts_with('['))
            .map_or(lines.len(), |i| start + 1 + i);
        let line = format!("{k} = {}", toml_quote(v));
        let existing = (start + 1..end).find(|&i| {
            lines[i]
                .split_once('=')
                .is_some_and(|(key, _)| key.trim() == *k)
        });
        if let Some(i) = existing {
            lines[i] = line;
        } else {
            let last_key = (start + 1..end)
                .rev()
                .find(|&i| {
                    let t = lines[i].trim();
                    !t.is_empty() && !t.starts_with('#')
                })
                .unwrap_or(start);
            lines.insert(last_key + 1, line);
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

fn toml_quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04X}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Print what `init` generated and baseline it. `repo` is the target root when the
/// map is not `<repo>/.scopic` (external maps, `--update --map`).
fn report_init(
    result: Result<scopic_scaffold::InitReport, ScaffoldError>,
    update: bool,
    repo: Option<&Utf8Path>,
) -> Result<(), Failure> {
    let report = result.map_err(|e| match e {
        ScaffoldError::AlreadyExists(_) => Failure::Usage(format!(
            "{e}; edit its Ports, `scopic init --update` to add new modules, or remove `.scopic/` to start over"
        )),
        ScaffoldError::NoMap(_) => Failure::Usage(e.to_string()),
        ScaffoldError::Io { .. } | ScaffoldError::Scan(_) => Failure::Internal(e.to_string()),
    })?;
    if update && report.modules.is_empty() {
        println!("No new module roots; nothing changed.");
        return Ok(());
    }
    let map_dir = Utf8PathBuf::from_path_buf(report.map_dir.clone())
        .map_err(|p| Failure::Internal(format!("`{}` is not valid UTF-8", p.display())))?;
    let mut project = Project::locate(Some(map_dir.clone()), repo.map(Utf8Path::to_owned))?;
    update_lock(
        &mut project,
        &LockWrites {
            baseline: true,
            ..LockWrites::default()
        },
    )?;

    if update {
        println!("\nNew scaffold Ports (auto cards under the root):\n");
    } else {
        println!("\nYour map skeleton — now make it yours.\n");
    }
    let root_note = report
        .readme
        .as_deref()
        .map_or_else(|| "root".to_owned(), |r| format!("root, seeded from {r}"));
    let width = report
        .modules
        .iter()
        .map(|m| m.file.len())
        .chain([8])
        .max()
        .unwrap_or(8);
    if !update {
        println!("  {:width$}  {}", "index.md", root_note);
    }
    for m in &report.modules {
        let dir = if m.dir.is_empty() { "." } else { &m.dir };
        println!(
            "  {:width$}  {dir} ({}): {} anchor(s), {} more symbol(s) listed",
            m.file,
            m.origin.label(),
            m.anchors,
            m.listed
        );
    }
    if report.modules.is_empty() && !update {
        println!("  (no source modules found: add Ports and `{{portal}}` cards by hand)");
    }
    if report.results > 0 {
        println!(
            "  {:width$}  {} plot(s) suggested from results/",
            "Results", report.results
        );
    }
    if !report.paper.is_empty() {
        println!("  paper: {} file(s) listed in the root", report.paper.len());
    }
    if report.skipped > 0 {
        println!(
            "  note: {} file(s) not parsed (budget: {} files, {:.1} s)",
            report.skipped,
            scopic_scaffold::MAX_PARSED_FILES,
            scopic_scaffold::PARSE_DEADLINE.as_secs_f32()
        );
    }
    let next = if repo.is_some() {
        format!("scopic serve --map {map_dir}")
    } else {
        "scopic serve".to_owned()
    };
    println!(
        "\nIn {map_dir}. Every TODO is yours to write; ScOpic never overwrites a file you changed.\nNext: {next}"
    );
    Ok(())
}

/// Apply `--baseline` / `--ack` / `--ack-all` to `scop.lock` (§7.7) and write it
/// atomically when it changed. Broken anchors are never written.
fn update_lock(project: &mut Project, writes: &LockWrites) -> Result<(), Failure> {
    let compiled = project.compile(CompileMode::Check)?;
    let observed = &compiled.observed;
    let mut lock = project.lock.clone().unwrap_or_default();
    let (mut baselined, mut acked) = (0usize, 0usize);
    let (mut removed, mut kept_stale) = (0usize, 0usize);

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
        // Entries of anchors that are gone from the map. Only after a compile without
        // errors: a Port that failed to compile must not lose its baselines.
        let stale: Vec<String> = lock
            .anchors
            .keys()
            .filter(|k| !compiled.anchor_keys.contains(*k))
            .cloned()
            .collect();
        if count(&compiled.diagnostics, SeverityIR::Error) == 0 {
            for key in &stale {
                lock.anchors.remove(key);
            }
            removed = stale.len();
        } else if !stale.is_empty() {
            kept_stale = stale.len();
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
    let mut fixed = 0usize;
    if writes.fix_moved {
        for r in &compiled.relocations {
            let Some(entry) = observed.get(&r.key) else {
                continue;
            };
            if rewrite_anchor_argument(&project.map_dir, r)? {
                let mut entry = entry.clone();
                entry.target.clone_from(&r.to);
                lock.anchors.insert(r.key.clone(), entry);
                fixed += 1;
            }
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

    if project.lock_dirty || project.lock.as_ref() != Some(&lock) {
        write_atomic(&project.map_dir.join(LOCK_FILE), &lock.to_toml_string())?;
        project.lock = Some(lock);
        project.lock_dirty = false;
    }
    println!(
        "{LOCK_FILE}: {baselined} baselined, {acked} acknowledged, {fixed} moved anchor(s) rewritten, {removed} removed"
    );
    if kept_stale > 0 {
        let entries = if kept_stale == 1 { "entry" } else { "entries" };
        println!(
            "{LOCK_FILE}: kept {kept_stale} {entries} of removed anchors because the map has errors; fix them and run `scopic check --baseline` again"
        );
    }
    Ok(())
}

/// `--fix-moved`: replace the old argument on the directive's line with the new one.
/// Returns `false` (with a note) when the line no longer holds the old argument.
fn rewrite_anchor_argument(map_dir: &Utf8Path, r: &Relocation) -> Result<bool, Failure> {
    let path = map_dir.join(&r.port_file);
    let text = fs::read_to_string(&path)
        .map_err(|e| Failure::Internal(format!("cannot read `{path}`: {e}")))?;
    let idx = r.line.saturating_sub(1) as usize;
    let mut out = String::with_capacity(text.len() + r.to.len());
    let mut done = false;
    for (i, line) in text.split_inclusive('\n').enumerate() {
        if i == idx && line.contains("{anchor}") && line.contains(&r.from) {
            out.push_str(&line.replacen(&r.from, &r.to, 1));
            done = true;
        } else {
            out.push_str(line);
        }
    }
    if !done {
        eprintln!(
            "note: {}:{}: `{}` not found on the `{{anchor}}` line; not rewritten",
            r.port_file, r.line, r.from
        );
        return Ok(false);
    }
    write_atomic(&path, &out)?;
    println!("{}:{}: `{}` → `{}`", r.port_file, r.line, r.from, r.to);
    Ok(true)
}

/// `--fix-ids` (§5.2): pin each implicit id in the Port's frontmatter.
fn fix_ids(project: &Project) -> Result<(), Failure> {
    let compiled = project.compile(CompileMode::Check)?;
    for (rel, id) in &compiled.implicit_ids {
        let path = project.map_dir.join(rel);
        let text = fs::read_to_string(&path)
            .map_err(|e| Failure::Internal(format!("cannot read `{path}`: {e}")))?;
        write_atomic(&path, &pin_id(&text, id))?;
        println!("{rel}: id: {id}");
    }
    println!("{} Port id(s) pinned", compiled.implicit_ids.len());
    Ok(())
}

/// Insert `id:` as the first frontmatter key, creating frontmatter if there is none.
fn pin_id(text: &str, id: &str) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let opener = format!("---{nl}");
    match text.strip_prefix(&opener) {
        Some(rest) => format!("{opener}id: {id}{nl}{rest}"),
        None => format!("{opener}id: {id}{nl}---{nl}{nl}{text}"),
    }
}

/// `--baseline --resolve-lock-conflicts` (§3.5): keep the entries both sides agree
/// on; conflicted ones are re-baselined from current sources by `--baseline`.
fn resolve_lock_conflicts(project: &mut Project) -> Result<(), Failure> {
    let Some(text) = project.lock_conflict.take() else {
        println!("{LOCK_FILE}: no merge conflicts");
        return Ok(());
    };
    let (merged, conflicted) = LockFile::parse_conflicted(&text)
        .map_err(|e| Failure::Usage(format!("SCOP-C001: cannot resolve `{LOCK_FILE}`: {e}")))?;
    println!(
        "{LOCK_FILE}: {} conflicted entr{} rebuilt from current sources (review them):",
        conflicted.len(),
        if conflicted.len() == 1 { "y" } else { "ies" }
    );
    for key in &conflicted {
        println!("  {key}");
    }
    // Force a write even if nothing else changes: the file on disk has markers.
    project.lock = Some(merged);
    project.lock_dirty = true;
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
    /// The map dir is not inside the target root (external map, §9.1).
    external: bool,
    /// `scop.lock`, if present.
    lock: Option<LockFile>,
    /// Raw `scop.lock` text when it has Git conflict markers.
    lock_conflict: Option<String>,
    /// The lock on disk differs from `lock` (resolved conflicts) and must be written.
    lock_dirty: bool,
}

impl Project {
    fn locate(map: Option<Utf8PathBuf>, repo: Option<Utf8PathBuf>) -> Result<Self, Failure> {
        let map_dir = match map {
            Some(m) => explicit_map_dir(&m)?,
            None => discover_map_dir()?,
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
        let external = is_external(&map_dir, &target_root);
        let lock_path = map_dir.join(LOCK_FILE);
        let mut lock_conflict = None;
        let lock =
            match fs::read_to_string(&lock_path) {
                Ok(text) if LockFile::has_conflict_markers(&text) => {
                    lock_conflict = Some(text);
                    None
                }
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
            external,
            lock,
            lock_conflict,
            lock_dirty: false,
        })
    }

    /// One-shot compiles still use a (throwaway) cache: several anchors into one file
    /// then share its parse and highlighting instead of redoing them per anchor.
    fn compile(&self, mode: CompileMode) -> Result<CompileOutput, Failure> {
        self.compile_with(mode, Some(&CompileCache::new()))
    }

    /// `serve` reuses one [`CompileCache`] across recompiles (§10.4).
    fn compile_with(
        &self,
        mode: CompileMode,
        cache: Option<&CompileCache>,
    ) -> Result<CompileOutput, Failure> {
        if self.lock_conflict.is_some() {
            return Err(Failure::Usage(format!(
                "SCOP-C001: `{}` has Git merge-conflict markers; run `scopic check --baseline --resolve-lock-conflicts`",
                self.map_dir.join(LOCK_FILE)
            )));
        }
        let map_fs = DiskMapFs::new(self.map_dir.clone());
        let src_fs = WorktreeSource::open(
            self.target_root.clone(),
            self.config.target.license.as_deref(),
            self.external,
        );
        let reg = registry();
        compile(&CompileInputs {
            config: &self.config,
            map_files: &map_fs,
            source: &src_fs,
            registry: reg,
            mode,
            lock: self.lock.as_ref(),
            cache,
        })
        .map_err(|e| match e {
            scopic_engine::CompileError::MissingRootPort(_) => {
                Failure::Usage(format!("SCOP-T301: {e}"))
            }
            other => Failure::Internal(other.to_string()),
        })
    }
}

/// `SCOP-B605` (§9.4, R-E4): an external map's Bundle embeds code from a repository
/// the author may not own. Informational; never blocks the build.
fn licence_notice(project: &Project, compiled: &CompileOutput) -> Option<DiagnosticIR> {
    if !project.external {
        return None;
    }
    let excerpts: usize = compiled
        .ports
        .values()
        .map(|p| code_slices(&p.blocks))
        .sum();
    if excerpts == 0 {
        return None;
    }
    let t = &compiled.manifest.target;
    let from = t
        .remote
        .clone()
        .unwrap_or_else(|| project.target_root.to_string());
    let licence = t
        .license
        .as_deref()
        .unwrap_or(scopic_source::license::UNKNOWN);
    Some(DiagnosticIR {
        code: "SCOP-B605".to_owned(),
        severity: SeverityIR::Info,
        message: format!(
            "This bundle includes {excerpts} code excerpt(s) from `{from}` (licence: {licence}). \
             Redistribution is subject to that licence."
        ),
        port: None,
        block: None,
        span: None,
        help: Some("set `[target].license` in scop.toml if the detection is wrong".to_owned()),
        related: Vec::new(),
    })
}

fn code_slices(blocks: &[scopic_ir::BlockIR]) -> usize {
    use scopic_ir::BlockKindIR as K;
    blocks
        .iter()
        .map(|b| match &b.kind {
            K::Anchor(a) => usize::from(a.slice.is_some()),
            K::Admonition { children, .. } | K::BlockQuote { children } => code_slices(children),
            K::List { items, .. } => items.iter().map(|i| code_slices(i)).sum(),
            _ => 0,
        })
        .sum()
}

/// §16.6: `scopic 0.1.0 (git abc1234) · IR 1.1.0 · format 1 · katex … · mermaid …`.
/// The commit is known only in release builds (`SCOPIC_GIT_SHA`, set by the release
/// workflow); a crates.io or local build leaves it out.
fn version_line() -> String {
    let git = match option_env!("SCOPIC_GIT_SHA").map(str::trim) {
        Some(sha) if !sha.is_empty() => format!(" (git {})", &sha[..sha.len().min(7)]),
        _ => String::new(),
    };
    format!(
        "scopic {}{git} · IR {IR_VERSION} · format {} · katex {} · plotly {} · vega {} · mermaid {}",
        env!("CARGO_PKG_VERSION"),
        scopic_config::SUPPORTED_FORMAT_VERSION,
        scopic_shell::KATEX_VERSION,
        scopic_shell::PLOTLY_VERSION,
        scopic_shell::VEGA_VERSION,
        scopic_shell::MERMAID_VERSION,
    )
}

/// External map (§9.1): the map dir does not lie inside the target root. Compared on
/// canonical paths, so `--repo ..` and symlinks do not matter.
fn is_external(map_dir: &Utf8Path, target_root: &Utf8Path) -> bool {
    match (map_dir.canonicalize_utf8(), target_root.canonicalize_utf8()) {
        (Ok(m), Ok(t)) => !m.starts_with(&t),
        _ => false,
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

/// Built once per process: compiling the tree-sitter queries of every language
/// (symbols + highlighting) costs hundreds of milliseconds, too much per `serve`
/// recompile.
fn registry() -> &'static Registry {
    static REGISTRY: std::sync::OnceLock<Registry> = std::sync::OnceLock::new();
    REGISTRY.get_or_init(|| {
        let mut builder = Registry::builder();
        scopic_symbols::register_builtins(&mut builder);
        scopic_render::register_builtins(&mut builder);
        builder.build()
    })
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

/// Map-wide drift counts (sum of the Ports' summaries).
fn drift_summary(compiled: &CompileOutput) -> DriftSummaryIR {
    let mut drift = DriftSummaryIR::default();
    for p in &compiled.manifest.ports {
        drift.fresh += p.drift.fresh;
        drift.moved += p.drift.moved;
        drift.changed += p.drift.changed;
        drift.broken += p.drift.broken;
    }
    drift
}

/// §13.2 json: one document on stdout, with the map-wide drift summary.
fn print_json(compiled: &CompileOutput, ok: bool) -> Result<(), Failure> {
    let drift = drift_summary(compiled);
    let doc = serde_json::json!({
        "scopic": env!("CARGO_PKG_VERSION"),
        "ir_version": IR_VERSION,
        "diagnostics": compiled.diagnostics,
        "drift": drift,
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

#[cfg(test)]
mod tests {
    use super::{default_editor_template, editor_command, map_slug, pin_id, set_target_keys};

    #[test]
    fn map_slugs() {
        assert_eq!(
            map_slug("Heat Equation, End to End"),
            "heat-equation-end-to-end"
        );
        assert_eq!(map_slug("  ÜÜ  "), "map");
        assert_eq!(map_slug("A/B: v2"), "a-b-v2");
    }

    /// `--repin` edits `[target]` in place: other keys, comments and tables stay.
    #[test]
    fn repin_edits_only_target_keys() {
        let text = "format_version = 1\n\n[target]\npath = \"../lib\" # repo\n\
                    revision = \"old\"\n\n# sources\n[sources]\ninclude = [\"src/**\"]\n";
        let out = set_target_keys(text, &[("revision", "abc"), ("remote", "git@h:a/b")]);
        assert_eq!(
            out,
            "format_version = 1\n\n[target]\npath = \"../lib\" # repo\nrevision = \"abc\"\n\
             remote = \"git@h:a/b\"\n\n# sources\n[sources]\ninclude = [\"src/**\"]\n"
        );
        assert_eq!(
            set_target_keys("[map]\ntitle = \"T\"\n", &[("revision", "a\"b")]),
            "[map]\ntitle = \"T\"\n\n[target]\nrevision = \"a\\\"b\"\n"
        );
    }

    #[test]
    fn editor_templates_never_go_through_a_shell() {
        assert_eq!(
            editor_command("code --goto {file}:{line}", "/a b/c.rs", 7).expect("ok"),
            vec!["code", "--goto", "/a b/c.rs:7"]
        );
        assert_eq!(
            editor_command("'my editor' {file}", "x; rm -rf /", 1).expect("ok"),
            vec!["my editor", "x; rm -rf /"]
        );
        assert!(editor_command("code 'unclosed", "f", 1).is_err());
        assert!(editor_command("  ", "f", 1).is_err());
        assert_eq!(default_editor_template(None), "code --goto {file}:{line}");
        assert_eq!(
            default_editor_template(Some("vim".to_owned())),
            "code --goto {file}:{line}"
        );
        assert_eq!(
            default_editor_template(Some("/usr/bin/subl -n".to_owned())),
            "/usr/bin/subl -n {file}:{line}"
        );
        assert_eq!(
            default_editor_template(Some("codium".to_owned())),
            "codium --goto {file}:{line}"
        );
    }

    #[test]
    fn pin_id_keeps_line_endings_and_creates_frontmatter() {
        assert_eq!(
            pin_id("---\ntitle: A\n---\n# A\n", "a"),
            "---\nid: a\ntitle: A\n---\n# A\n"
        );
        assert_eq!(
            pin_id("---\r\ntitle: A\r\n---\r\n", "a"),
            "---\r\nid: a\r\ntitle: A\r\n---\r\n"
        );
        assert_eq!(pin_id("# A\n", "a"), "---\nid: a\n---\n\n# A\n");
    }

    /// `serve`'s lock writes: auto-baseline / "Mark reviewed" write the observed
    /// entries once; an unchanged lock is not rewritten.
    #[test]
    fn host_writes_the_lock_only_when_it_changes() {
        use super::{CliHost, DevHost, LOCK_FILE};
        use camino::Utf8PathBuf;
        let dir = tempfile::tempdir().expect("tempdir");
        let root = Utf8PathBuf::from_path_buf(dir.path().to_owned()).expect("utf8");
        let map = root.join(".scopic");
        std::fs::create_dir_all(&map).expect("map");
        std::fs::create_dir_all(root.join("src")).expect("src");
        std::fs::write(
            map.join("scop.toml"),
            "format_version = 1\n[map]\ntitle = \"T\"\n",
        )
        .expect("toml");
        std::fs::write(
            map.join("index.md"),
            "---\nid: index\n---\n# T\n\n```{anchor} src/lib.rs#step\n```\n",
        )
        .expect("index");
        std::fs::write(root.join("src/lib.rs"), "pub fn step() {}\n").expect("src");

        let host = CliHost {
            map_dir: map.clone(),
            repo: None,
            cache: scopic_engine::CompileCache::new(),
            last_hash: std::sync::Mutex::default(),
        };
        let out = host.compile().expect("compile");
        assert_eq!(out.unbaselined, vec!["index/step".to_owned()]);
        let text = host
            .write_lock(&out.unbaselined, &out)
            .expect("write")
            .expect("changed");
        assert_eq!(
            std::fs::read_to_string(map.join(LOCK_FILE)).expect("lock"),
            text
        );
        assert_eq!(
            host.write_lock(&out.unbaselined, &out).expect("write"),
            None
        );
        assert_eq!(
            host.compile().expect("compile").unbaselined,
            Vec::<String>::new()
        );
        assert!(host.write_lock(&["index/nope".to_owned()], &out).is_err());
        assert!(
            host.open_in_editor(scopic_ir::SpanOriginIR::Target, "../outside.rs", 1)
                .is_err()
        );
    }
}
