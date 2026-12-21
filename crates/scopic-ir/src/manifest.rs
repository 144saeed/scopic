use crate::port::{BlockIR, DiagnosticIR, InlineIR};
use crate::primitives::{AnchorKey, BlockId, GlobalPortId, Hash128, LabelId, PortId, RelPath};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct MapIR {
    pub ir_version: String,
    pub content_hash: Hash128,
    pub generator: GeneratorIR,
    pub map: MapMetaIR,
    pub target: TargetIR,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional, type = "number"))]
    pub dev_rev: Option<u64>,
    pub ports: Vec<PortSummaryIR>,
    pub cross_links: Vec<CrossLinkIR>,
    pub trails: Vec<TrailIR>,
    pub labels: Vec<LabelIR>,
    pub aliases: Vec<AliasIR>,
    pub runtimes: Vec<RuntimeRefIR>,
    pub diagnostics: DiagnosticCountsIR,
    pub map_diagnostics: Vec<DiagnosticIR>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub search: Option<crate::port::AssetRefIR>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub overlays: Option<Vec<OverlayRefIR>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "ts", ts(optional))]
    pub federation: Option<Vec<FederatedMapRefIR>>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct GeneratorIR {
    pub name: String,
    pub version: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct MapMetaIR {
    pub title: String,
    pub description: Option<String>,
    pub namespace: Option<String>,
    pub root: PortId,
    pub format_version: u32,
    pub numbering: NumberingIR,
    pub math_macros: Vec<(String, String)>,
    pub show_drift: bool,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum NumberingIR {
    Map,
    Port,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TargetIR {
    pub mode: TargetModeIR,
    pub remote: Option<String>,
    pub revision: Option<String>,
    pub pinned_revision: Option<String>,
    pub dirty: bool,
    pub license: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TargetModeIR {
    InRepo,
    External,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PortSummaryIR {
    pub id: PortId,
    pub title: String,
    pub summary: Option<Vec<InlineIR>>,
    pub parent: Option<PortId>,
    pub children: Vec<PortId>,
    pub depth: u32,
    pub preorder: u32,
    pub emphasis: EmphasisIR,
    pub group: Option<String>,
    pub tags: Vec<String>,
    pub shard_hash: Hash128,
    #[cfg_attr(feature = "ts", ts(type = "number"))]
    pub shard_bytes: u64,
    pub drift: DriftSummaryIR,
    pub diagnostics: DiagnosticCountsIR,
    pub runtimes: Vec<RuntimeKindIR>,
    pub source_path: RelPath,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum EmphasisIR {
    Primary,
    #[default]
    Normal,
    Minor,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CrossLinkIR {
    pub from: PortId,
    pub to: PortId,
    pub link_type: LinkTypeIR,
    pub label: Option<String>,
    pub origin: LinkOriginIR,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum LinkOriginIR {
    Frontmatter,
    InlineRole { block: BlockId },
    Implements { anchor: AnchorKey, label: LabelId },
    Validates { block: BlockId },
    TeleportCard { block: BlockId },
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum LinkTypeIR {
    SeeAlso,
    Implements,
    DerivesFrom,
    Uses,
    Validates,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TrailIR {
    pub id: String,
    pub title: String,
    pub intro: Option<Vec<BlockIR>>,
    pub steps: Vec<TrailStepIR>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TrailStepIR {
    pub port: PortId,
    pub focus: Option<FocusIR>,
    pub note: Option<Vec<InlineIR>>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum FocusIR {
    Equation { label: LabelId, block: BlockId },
    Anchor { key: AnchorKey, block: BlockId },
    Heading { slug: String, block: BlockId },
    Ref { label: LabelId, block: BlockId },
    Block { block: BlockId },
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LabelIR {
    pub label: LabelId,
    pub kind: LabelKindIR,
    pub port: PortId,
    pub block: BlockId,
    pub number: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum LabelKindIR {
    Equation,
    Figure,
    Heading,
    Target,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct AliasIR {
    pub alias: String,
    pub port: PortId,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct RuntimeRefIR {
    pub kind: RuntimeKindIR,
    pub assets: Vec<crate::port::AssetRefIR>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum RuntimeKindIR {
    Katex,
    PlotlyBasic,
    PlotlyCartesian,
    PlotlyFull,
    Vega,
    Mermaid,
}

impl RuntimeKindIR {
    /// The wire name (kebab-case), also used for runtime file names (`rt/{name}.js`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Katex => "katex",
            Self::PlotlyBasic => "plotly-basic",
            Self::PlotlyCartesian => "plotly-cartesian",
            Self::PlotlyFull => "plotly-full",
            Self::Vega => "vega",
            Self::Mermaid => "mermaid",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DriftSummaryIR {
    pub fresh: u32,
    pub moved: u32,
    pub changed: u32,
    pub broken: u32,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DiagnosticCountsIR {
    pub error: u32,
    pub warning: u32,
    pub info: u32,
    pub hint: u32,
}

/// Reserved v2 overlay reference (IR-9 / H-07).
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct OverlayRefIR {
    pub id: String,
    pub asset: crate::port::AssetRefIR,
}

/// Reserved ecosystem federation reference (IR-9 / H-02).
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FederatedMapRefIR {
    pub namespace: String,
    pub root: GlobalPortId,
}
