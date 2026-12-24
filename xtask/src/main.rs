use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use schemars::schema_for;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;

mod corpus;
mod release;

#[derive(Parser)]
#[command(name = "xtask", about = "ScOpic workspace maintenance tasks")]
struct Xtask {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Enforce workspace architectural layering rules (B-1..B-6)
    CheckLayers,
    /// Generate TypeScript types and JSON Schema from scopic-ir
    GenIr,
    /// Write the synthetic mixed-language corpus of the NFR-1 `init` gate (§17.5)
    GenCorpus {
        /// Empty or new directory to write into
        dir: std::path::PathBuf,
        /// Minimum number of source lines
        #[arg(long, default_value_t = 50_000)]
        lines: usize,
    },
    /// Set the release version everywhere (Cargo.toml, Cargo.lock, package.json; §16.6)
    ReleasePrep {
        /// The new version, e.g. 0.1.0
        version: String,
    },
    /// Fail unless every version equals `[workspace.package].version` (§16.6)
    CheckVersions,
    /// Write `THIRD_PARTY_NOTICES.md` (Rust crates and embedded JS runtimes; §16.6)
    Notices {
        /// Fail if the committed file is out of date instead of writing it
        #[arg(long)]
        check: bool,
    },
    /// Publish every publishable crate to crates.io in dependency order, skipping
    /// versions that are already there (§16.7)
    PublishCrates {
        /// Package and verify only; upload nothing
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Dependency {
    name: String,
    kind: Option<String>,
}

fn crate_layer(name: &str) -> Option<u8> {
    match name {
        "scopic-ir" | "scopic-shell" => Some(0),
        "scopic-config" | "scopic-source" => Some(1),
        "scopic-myst" => Some(2),
        "scopic-plugin-api" => Some(3),
        "scopic-symbols" | "scopic-drift" | "scopic-render" => Some(4),
        "scopic-engine" => Some(5),
        "scopic-scaffold" | "scopic-bundle" | "scopic-server" => Some(6),
        "scopic-cli" => Some(7),
        _ => None,
    }
}

fn check_layers() -> Result<()> {
    let out = Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .output()
        .context("failed to run cargo metadata")?;
    if !out.status.success() {
        bail!("cargo metadata exited with {}", out.status);
    }

    let meta: Metadata = serde_json::from_slice(&out.stdout)?;
    let mut violations = Vec::new();

    let forbidden_outside_server: BTreeSet<&str> = [
        "tokio",
        "axum",
        "tower-http",
        "notify",
        "notify-debouncer-full",
    ]
    .into_iter()
    .collect();
    let forbidden_outside_cli: BTreeSet<&str> = ["clap", "miette"].into_iter().collect();

    let mut pkg_map = BTreeMap::new();
    for p in &meta.packages {
        pkg_map.insert(p.name.as_str(), p);
    }

    for (name, pkg) in &pkg_map {
        let Some(src_layer) = crate_layer(name) else {
            continue;
        };

        for dep in &pkg.dependencies {
            if dep.kind.as_deref() == Some("dev") {
                continue;
            }
            let dep_name = dep.name.as_str();

            if let Some(dst_layer) = crate_layer(dep_name)
                && dst_layer >= src_layer
            {
                violations.push(format!(
                    "[B-1] {name} (L{src_layer}) must not depend on {dep_name} (L{dst_layer})"
                ));
            }

            if *name == "scopic-ir"
                && !matches!(dep_name, "serde" | "serde_json" | "ts-rs" | "schemars")
            {
                violations.push(format!(
                    "[B-2] scopic-ir has forbidden dependency: {dep_name}"
                ));
            }

            if *name != "scopic-server" && forbidden_outside_server.contains(dep_name) {
                violations.push(format!(
                    "[B-3] {name} must not depend on {dep_name} (confined to scopic-server)"
                ));
            }

            if *name != "scopic-cli" && forbidden_outside_cli.contains(dep_name) {
                violations.push(format!(
                    "[B-4] {name} must not depend on {dep_name} (confined to scopic-cli)"
                ));
            }

            if *name == "scopic-engine" && matches!(dep_name, "scopic-symbols" | "scopic-render") {
                violations.push(format!("[B-5] scopic-engine must not depend on {dep_name}"));
            }

            if *name == "scopic-shell" && crate_layer(dep_name).is_some() {
                violations.push(format!(
                    "[B-6] scopic-shell must have no internal dependencies (found {dep_name})"
                ));
            }
        }
    }

    if violations.is_empty() {
        println!("[OK] All workspace layer & boundary rules (B-1..B-6) passed.");
        Ok(())
    } else {
        for v in &violations {
            eprintln!("ERROR: {v}");
        }
        bail!(
            "{} architectural layer violation(s) detected",
            violations.len()
        );
    }
}

fn gen_ir() -> Result<()> {
    let ts_dir = Path::new("web/src/ir/generated");
    if ts_dir.exists() {
        fs::remove_dir_all(ts_dir)?;
    }
    fs::create_dir_all(ts_dir)?;

    let status = Command::new("cargo")
        .args([
            "test",
            "-p",
            "scopic-ir",
            "--features",
            "ts",
            "--quiet",
            "export_bindings_",
        ])
        .status()
        .context("running ts-rs export tests in scopic-ir")?;
    if !status.success() {
        bail!("ts-rs binding export failed with {status}");
    }

    // Build barrel index.ts in deterministic sorted order
    let mut exports: Vec<String> = fs::read_dir(ts_dir)?
        .filter_map(std::result::Result::ok)
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            name.strip_suffix(".ts")
                .filter(|stem| *stem != "index")
                .map(|stem| format!("export type * from './{stem}';"))
        })
        .collect();
    exports.sort();
    let index_content = format!(
        "// GENERATED by `cargo xtask gen-ir` — DO NOT EDIT
{}
",
        exports.join(
            "
"
        )
    );
    fs::write(ts_dir.join("index.ts"), index_content)?;

    // Export JSON Schema
    let schema_dir = Path::new("docs/ir");
    fs::create_dir_all(schema_dir)?;
    let map_schema = serde_json::to_string_pretty(&schema_for!(scopic_ir::MapIR))?;
    let port_schema = serde_json::to_string_pretty(&schema_for!(scopic_ir::PortIR))?;
    fs::write(
        schema_dir.join("map-ir-v1.schema.json"),
        format!(
            "{map_schema}
"
        ),
    )?;
    fs::write(
        schema_dir.join("port-ir-v1.schema.json"),
        format!(
            "{port_schema}
"
        ),
    )?;

    println!(
        "[OK] Generated {} TypeScript IR files and JSON Schemas.",
        exports.len()
    );
    Ok(())
}

fn main() -> Result<()> {
    let xtask = Xtask::parse();
    match xtask.cmd {
        Cmd::CheckLayers => check_layers(),
        Cmd::GenIr => gen_ir(),
        Cmd::ReleasePrep { version } => release::release_prep(&version),
        Cmd::CheckVersions => release::check_versions(),
        Cmd::Notices { check } => release::notices(check),
        Cmd::PublishCrates { dry_run } => release::publish_crates(dry_run),
        Cmd::GenCorpus { dir, lines } => {
            if dir.exists() && fs::read_dir(&dir)?.next().is_some() {
                bail!("`{}` is not empty", dir.display());
            }
            fs::create_dir_all(&dir)?;
            let stats = corpus::generate(&dir, lines)?;
            println!(
                "[OK] {} module(s), {} file(s), {} line(s) in {}",
                stats.modules,
                stats.files,
                stats.lines,
                dir.display()
            );
            Ok(())
        }
    }
}
