use crate::error::ConfigError;
use scopic_ir::{NumberingIR, PortId};
use serde::Deserialize;
use std::collections::BTreeMap;

pub const SUPPORTED_FORMAT_VERSION: u32 = 1;

#[derive(Deserialize, Clone, Debug)]
pub struct MapConfig {
    pub format_version: u32,
    pub map: MapSection,
    #[serde(default)]
    pub target: TargetSection,
    #[serde(default)]
    pub sources: SourcesSection,
    #[serde(default)]
    pub math: MathSection,
    #[serde(default)]
    pub drift: DriftSection,
    #[serde(default)]
    pub content: ContentSection,
    #[serde(default)]
    pub build: BuildSection,
    #[serde(default)]
    pub serve: ServeSection,
    #[serde(flatten)]
    pub unknown: BTreeMap<String, toml::Value>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct MapSection {
    pub title: String,
    #[serde(default = "default_root")]
    pub root: PortId,
    pub namespace: Option<String>,
    pub description: Option<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
}

fn default_root() -> PortId {
    "index".to_owned()
}

#[derive(Deserialize, Clone, Debug)]
pub struct TargetSection {
    #[serde(default = "default_target_path")]
    pub path: String,
    pub remote: Option<String>,
    pub revision: Option<String>,
    #[serde(default = "default_pin_policy")]
    pub pin_policy: String,
    pub license: Option<String>,
}

impl Default for TargetSection {
    fn default() -> Self {
        Self {
            path: default_target_path(),
            remote: None,
            revision: None,
            pin_policy: default_pin_policy(),
            license: None,
        }
    }
}

fn default_target_path() -> String {
    "..".to_owned()
}

fn default_pin_policy() -> String {
    "warn".to_owned()
}

#[derive(Deserialize, Clone, Debug)]
pub struct SourcesSection {
    #[serde(default = "default_include")]
    pub include: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
    #[serde(default = "default_true")]
    pub respect_gitignore: bool,
    #[serde(default)]
    pub languages: BTreeMap<String, String>,
}

impl Default for SourcesSection {
    fn default() -> Self {
        Self {
            include: default_include(),
            exclude: Vec::new(),
            respect_gitignore: true,
            languages: BTreeMap::new(),
        }
    }
}

fn default_include() -> Vec<String> {
    vec!["**".to_owned()]
}

const fn default_true() -> bool {
    true
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct MathSection {
    #[serde(default)]
    pub macros: BTreeMap<String, String>,
    #[serde(default)]
    pub numbering: NumberingMode,
}

#[derive(Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum NumberingMode {
    #[default]
    Map,
    Port,
}

impl From<NumberingMode> for NumberingIR {
    fn from(value: NumberingMode) -> Self {
        match value {
            NumberingMode::Map => Self::Map,
            NumberingMode::Port => Self::Port,
        }
    }
}

#[derive(Deserialize, Clone, Debug)]
pub struct DriftSection {
    #[serde(default = "default_true")]
    pub ignore_comments: bool,
    #[serde(default = "default_unbaselined")]
    pub unbaselined: String,
    #[serde(default = "default_true")]
    pub show_in_bundle: bool,
}

impl Default for DriftSection {
    fn default() -> Self {
        Self {
            ignore_comments: true,
            unbaselined: default_unbaselined(),
            show_in_bundle: true,
        }
    }
}

fn default_unbaselined() -> String {
    "warn".to_owned()
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct ContentSection {
    #[serde(default)]
    pub allow_raw_html: bool,
}

/// `[serve]` (§3.3): dev-server defaults.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct ServeSection {
    /// Port when `--port` is not given (`0` = any free port). Default 4747.
    #[serde(default)]
    pub port: Option<u16>,
    /// Editor command template (`{file}`, `{line}`), split with shell words and run
    /// without a shell (§14.3). Default: from `$VISUAL`/`$EDITOR`, else
    /// `code --goto {file}:{line}`.
    #[serde(default)]
    pub editor: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct BuildSection {
    #[serde(default = "default_output")]
    pub output: String,
    #[serde(default = "default_single_file_name")]
    pub single_file_name: String,
    #[serde(default)]
    pub strict: bool,
    /// Opt-in external diagram renderers: `"dot"`, `"d2"` (§6.5.5, DT-7).
    #[serde(default)]
    pub diagram_tools: Vec<String>,
    /// Plotly bundle: `"auto"` (smallest covering the map's traces), `"basic"`,
    /// `"cartesian"` or `"full"` (§11.6).
    #[serde(default = "default_plotly_bundle")]
    pub plotly_bundle: String,
}

fn default_plotly_bundle() -> String {
    "auto".to_owned()
}

impl Default for BuildSection {
    fn default() -> Self {
        Self {
            output: default_output(),
            single_file_name: default_single_file_name(),
            strict: false,
            diagram_tools: Vec::new(),
            plotly_bundle: default_plotly_bundle(),
        }
    }
}

fn default_output() -> String {
    "dist".to_owned()
}

fn default_single_file_name() -> String {
    "{map_slug}.scopic.html".to_owned()
}

impl MapConfig {
    /// Parse and validate `scop.toml` from UTF-8 text.
    ///
    /// # Errors
    /// Returns [`ConfigError`] if syntax, `format_version`, or required fields are invalid.
    pub fn from_toml_str(src: &str) -> Result<Self, ConfigError> {
        let cfg: Self = toml::from_str(src)?;
        if cfg.format_version == 0 || cfg.format_version > SUPPORTED_FORMAT_VERSION {
            return Err(ConfigError::UnsupportedFormatVersion {
                found: cfg.format_version,
                supported: SUPPORTED_FORMAT_VERSION,
            });
        }
        if cfg.map.title.trim().is_empty() {
            return Err(ConfigError::InvalidValue {
                field: "map.title",
                reason: "title must not be empty".to_owned(),
            });
        }
        if !crate::frontmatter::is_valid_port_id(&cfg.map.root) {
            return Err(ConfigError::InvalidValue {
                field: "map.root",
                reason: format!("invalid root PortId '{}'", cfg.map.root),
            });
        }
        Ok(cfg)
    }
}
