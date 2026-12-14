use crate::error::ConfigError;
use scopic_ir::{EmphasisIR, LinkTypeIR, PortId};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize, Clone, Debug, Default)]
pub struct PortFrontmatter {
    pub id: Option<String>,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub parent: Option<String>,
    pub order: Option<i32>,
    pub emphasis: Option<EmphasisArg>,
    pub group: Option<String>,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub links: Vec<FrontmatterLink>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub kind: Option<String>,
    #[serde(flatten)]
    pub unknown: BTreeMap<String, serde_json::Value>,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum EmphasisArg {
    Primary,
    Normal,
    Minor,
}

impl From<EmphasisArg> for EmphasisIR {
    fn from(value: EmphasisArg) -> Self {
        match value {
            EmphasisArg::Primary => Self::Primary,
            EmphasisArg::Normal => Self::Normal,
            EmphasisArg::Minor => Self::Minor,
        }
    }
}

#[derive(Deserialize, Clone, Debug)]
pub struct FrontmatterLink {
    pub to: String,
    #[serde(rename = "type")]
    pub link_type: LinkTypeArg,
    pub label: Option<String>,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum LinkTypeArg {
    SeeAlso,
    Implements,
    DerivesFrom,
    Uses,
    Validates,
}

impl From<LinkTypeArg> for LinkTypeIR {
    fn from(value: LinkTypeArg) -> Self {
        match value {
            LinkTypeArg::SeeAlso => Self::SeeAlso,
            LinkTypeArg::Implements => Self::Implements,
            LinkTypeArg::DerivesFrom => Self::DerivesFrom,
            LinkTypeArg::Uses => Self::Uses,
            LinkTypeArg::Validates => Self::Validates,
        }
    }
}

impl PortFrontmatter {
    /// Parse YAML frontmatter block.
    ///
    /// # Errors
    /// Returns [`ConfigError::FrontmatterParse`] if YAML deserialization fails.
    pub fn from_yaml_str(yaml: &str) -> Result<Self, ConfigError> {
        serde_saphyr::from_str(yaml).map_err(|e| ConfigError::FrontmatterParse(e.to_string()))
    }
}

/// Check `^[a-z0-9]+(-[a-z0-9]+)*$` with length `1..=64` (§3.3).
#[must_use]
pub fn is_valid_port_id(id: &str) -> bool {
    if id.is_empty() || id.len() > 64 {
        return false;
    }
    let mut prev_hyphen = true;
    for b in id.bytes() {
        match b {
            b'a'..=b'z' | b'0'..=b'9' => prev_hyphen = false,
            b'-' if !prev_hyphen => prev_hyphen = true,
            _ => return false,
        }
    }
    !prev_hyphen
}

/// Derive the deterministic implicit `PortId` from a map-relative `.md` path (Rule F-1).
#[must_use]
pub fn derive_implicit_id(rel_path: &str) -> PortId {
    let no_ext = rel_path.strip_suffix(".md").unwrap_or(rel_path);
    let stem = if no_ext == "index" {
        "index"
    } else if let Some(prefix) = no_ext.strip_suffix("/index") {
        prefix
    } else {
        no_ext
    };

    let mut out = String::with_capacity(stem.len());
    let mut last_hyphen = true;
    for ch in stem.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_lowercase() || lower.is_ascii_digit() {
            out.push(lower);
            last_hyphen = false;
        } else if !last_hyphen {
            out.push('-');
            last_hyphen = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.len() > 64 {
        out.truncate(64);
        while out.ends_with('-') {
            out.pop();
        }
    }
    if out.is_empty() {
        "port".to_owned()
    } else {
        out
    }
}
