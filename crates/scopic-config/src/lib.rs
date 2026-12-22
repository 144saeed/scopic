//! `scopic-config` — Configuration (`scop.toml`) and frontmatter schemas (§3).

pub mod error;
pub mod frontmatter;
pub mod toml_cfg;

pub use error::ConfigError;
pub use frontmatter::{
    EmphasisArg, FrontmatterLink, LinkTypeArg, PortFrontmatter, derive_implicit_id,
    is_valid_port_id,
};
pub use toml_cfg::{
    BudgetSection, BuildSection, ContentSection, DriftSection, MapConfig, MapSection, MathSection,
    NumberingMode, SUPPORTED_FORMAT_VERSION, SourcesSection, TargetSection, parse_byte_size,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budgets_parse_human_sizes() {
        assert_eq!(parse_byte_size("8 MiB"), Ok(8 << 20));
        assert_eq!(parse_byte_size("512KiB"), Ok(512 << 10));
        assert_eq!(parse_byte_size("1.5 MiB"), Ok(1_572_864));
        assert_eq!(parse_byte_size("0"), Ok(0));
        assert!(parse_byte_size("lots").is_err());
        assert!(parse_byte_size("3 parsecs").is_err());
        let cfg = MapConfig::from_toml_str(
            "format_version = 1\n[map]\ntitle = \"x\"\n[build.budget]\nsingle_file_max = \"0\"\nshard_warn = 1000\n",
        )
        .expect("config");
        assert_eq!(cfg.build.budget.single_file_max, 0);
        assert_eq!(cfg.build.budget.shard_warn, 1000);
        assert_eq!(cfg.build.budget.single_file_warn, 8 << 20);
        assert!(
            MapConfig::from_toml_str(
                "format_version = 1\n[map]\ntitle = \"x\"\n[build.budget]\nshard_warn = \"big\"\n"
            )
            .is_err()
        );
    }

    #[test]
    fn parses_minimal_scop_toml() {
        let cfg = MapConfig::from_toml_str(
            r#"
                format_version = 1
                [map]
                title = "ABLaguerre1D"
                "#,
        )
        .expect("valid minimal config");
        assert_eq!(cfg.map.title, "ABLaguerre1D");
        assert_eq!(cfg.map.root, "index");
        assert_eq!(cfg.target.path, "..");
    }

    #[test]
    fn rejects_future_format_version() {
        let err = MapConfig::from_toml_str(
            r#"
                format_version = 99
                [map]
                title = "Future"
                "#,
        )
        .expect_err("must reject unknown format_version");
        assert!(matches!(
            err,
            ConfigError::UnsupportedFormatVersion {
                found: 99,
                supported: 1
            }
        ));
    }

    #[test]
    fn derives_implicit_port_ids_per_rule_f1() {
        assert_eq!(derive_implicit_id("index.md"), "index");
        assert_eq!(derive_implicit_id("solver/index.md"), "solver");
        assert_eq!(
            derive_implicit_id("solver/Galerkin_Assembly.md"),
            "solver-galerkin-assembly"
        );
        assert!(is_valid_port_id("galerkin-assembly-2"));
        assert!(!is_valid_port_id("-bad"));
        assert!(!is_valid_port_id("bad-"));
        assert!(!is_valid_port_id("Bad_Case"));
    }

    #[test]
    fn parses_port_frontmatter() {
        let fm = PortFrontmatter::from_yaml_str(
            "id: solver
title: Solver Core
summary: Main loop.
order: 10
",
        )
        .expect("valid yaml frontmatter");
        assert_eq!(fm.id.as_deref(), Some("solver"));
        assert_eq!(fm.title.as_deref(), Some("Solver Core"));
        assert_eq!(fm.order, Some(10));
    }
}
