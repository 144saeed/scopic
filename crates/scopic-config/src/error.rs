use thiserror::Error;

#[derive(Error, Debug)]
pub enum ConfigError {
    #[error("failed to parse TOML configuration: {0}")]
    TomlParse(#[from] toml::de::Error),

    #[error("unsupported or missing format_version {found} (supported: {supported})")]
    UnsupportedFormatVersion { found: u32, supported: u32 },

    #[error("invalid configuration value in `{field}`: {reason}")]
    InvalidValue { field: &'static str, reason: String },

    #[error("failed to parse YAML frontmatter: {0}")]
    FrontmatterParse(String),
}
