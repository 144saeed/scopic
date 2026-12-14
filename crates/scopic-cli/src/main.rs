//! `scopic` CLI — Composition Root (§8.4, §11, §18.1).

use camino::{Utf8Path, Utf8PathBuf};
use clap::{Parser, Subcommand};
use scopic_bundle::{EmitMode, emit_bundle};
use scopic_config::MapConfig;
use scopic_engine::{CompileInputs, CompileMode, CompileOutput, compile};
use scopic_ir::SeverityIR;
use scopic_plugin_api::Registry;
use scopic_scaffold::init_map;
use scopic_server::serve_map_blocking;
use scopic_source::{DiskMapFs, WorktreeSource};
use std::fs;
use std::path::Path;
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(
    name = "scopic",
    version,
    about = "Zoomable conceptual maps grounded in live code"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Scaffold a new `.scopic/` map directory in the current repository.
    Init {
        #[arg(long, default_value = ".")]
        root: Utf8PathBuf,
        #[arg(long)]
        force: bool,
    },
    /// Compile the map and emit a static web bundle.
    Build {
        #[arg(long, default_value = ".")]
        root: Utf8PathBuf,
        #[arg(long, short = 'o')]
        out: Option<Utf8PathBuf>,
        #[arg(long)]
        single_file: bool,
    },
    /// Validate map syntax, anchors, and IR invariants without emitting files.
    Check {
        #[arg(long, default_value = ".")]
        root: Utf8PathBuf,
    },
    /// Serve the compiled map over HTTP on localhost.
    Serve {
        #[arg(long, default_value = ".")]
        root: Utf8PathBuf,
        #[arg(long, short = 'p', default_value_t = 4173)]
        port: u16,
    },
}

fn build_registry() -> Registry {
    let mut builder = Registry::builder();
    scopic_symbols::register_builtins(&mut builder);
    scopic_render::register_builtins(&mut builder);
    builder.build()
}

fn compile_project(repo_root: &Utf8Path, mode: CompileMode) -> Result<CompileOutput, String> {
    let map_dir = repo_root.join(".scopic");
    let toml_path = map_dir.join("scop.toml");
    let toml_raw =
        fs::read_to_string(&toml_path).map_err(|e| format!("failed to read `{toml_path}`: {e}"))?;
    let config =
        MapConfig::from_toml_str(&toml_raw).map_err(|e| format!("invalid `{toml_path}`: {e}"))?;

    let map_fs = DiskMapFs::new(map_dir);
    let src_fs = WorktreeSource::new(repo_root.to_owned());
    let reg = build_registry();

    compile(&CompileInputs {
        config: &config,
        map_files: &map_fs,
        source: &src_fs,
        registry: &reg,
        mode,
    })
    .map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.command {
        Command::Init { root, force } => {
            let created = init_map(Path::new(root.as_str()), force).map_err(|e| e.to_string())?;
            println!("Initialized ScOpic map at {}", created.display());
            Ok(())
        }
        Command::Build {
            root,
            out,
            single_file,
        } => {
            let compiled = compile_project(&root, CompileMode::Build)?;
            print_diagnostics(&compiled);
            let out_dir = out.unwrap_or_else(|| root.join(".scopic/dist"));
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
            .map_err(|e| e.to_string())?;
            println!(
                "Built {} port(s) into {out_dir}",
                compiled.manifest.ports.len()
            );
            Ok(())
        }
        Command::Check { root } => {
            let compiled = compile_project(&root, CompileMode::Check)?;
            print_diagnostics(&compiled);
            let errors = compiled
                .diagnostics
                .iter()
                .filter(|d| d.severity == SeverityIR::Error)
                .count();
            if errors > 0 {
                return Err(format!("check failed with {errors} error(s)"));
            }
            println!(
                "Check passed ({} port(s), 0 errors)",
                compiled.manifest.ports.len()
            );
            Ok(())
        }
        Command::Serve { root, port } => {
            let compiled = compile_project(&root, CompileMode::Dev)?;
            print_diagnostics(&compiled);
            serve_map_blocking(compiled, port).map_err(|e| e.to_string())
        }
    }
}

fn print_diagnostics(compiled: &CompileOutput) {
    for d in &compiled.diagnostics {
        eprintln!("[{:?}] {}: {}", d.severity, d.code, d.message);
    }
}
