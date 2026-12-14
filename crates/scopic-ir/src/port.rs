use crate::manifest::{EmphasisIR, LinkTypeIR};
use crate::primitives::{AnchorKey, BlockId, Hash128, LabelId, PortId, RelPath};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PortIR {
    pub ir_version: String,
    pub id: PortId,
    pub content_hash: Hash128,
    pub title: Vec<InlineIR>,
    pub blocks: Vec<BlockIR>,
    pub bibliography: Vec<BibEntryIR>,
    pub footnotes: Vec<FootnoteIR>,
    pub diagnostics: Vec<DiagnosticIR>,
    pub source_path: RelPath,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct BlockIR {
    pub id: BlockId,
    #[serde(flatten)]
    pub kind: BlockKindIR,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum BlockKindIR {
    Heading {
        level: u8,
        slug: String,
        inlines: Vec<InlineIR>,
        label: Option<LabelId>,
    },
    Paragraph {
        inlines: Vec<InlineIR>,
    },
    List {
        ordered: bool,
        start: Option<u64>,
        items: Vec<Vec<BlockIR>>,
    },
    Table {
        align: Vec<AlignIR>,
        head: Vec<Vec<InlineIR>>,
        rows: Vec<Vec<Vec<InlineIR>>>,
    },
    BlockQuote {
        children: Vec<BlockIR>,
    },
    ThematicBreak,
    Code {
        lang: Option<String>,
        lines: Vec<HlLineIR>,
        emphasize: Vec<u32>,
        caption: Option<Vec<InlineIR>>,
        outputs: Vec<OutputIR>,
    },
    Math {
        tex: String,
        label: Option<LabelId>,
        number: Option<String>,
        implemented_by: Vec<AnchorRefIR>,
        terms: Vec<TermLinkIR>,
    },
    Admonition {
        kind: AdmonitionKindIR,
        title: Option<Vec<InlineIR>>,
        children: Vec<BlockIR>,
    },
    Figure {
        asset: AssetRefIR,
        alt: String,
        caption: Option<Vec<InlineIR>>,
        label: Option<LabelId>,
        number: Option<String>,
        width: Option<String>,
    },
    PortalGrid {
        cards: Vec<PortalIR>,
    },
    Anchor(Box<AnchorIR>),
    Plot {
        asset: AssetRefIR,
        plot_kind: PlotKindIR,
        runtime: crate::manifest::RuntimeKindIR,
        height: String,
        caption: Option<Vec<InlineIR>>,
        label: Option<LabelId>,
    },
    Embed {
        asset: AssetRefIR,
        height: String,
        caption: Option<Vec<InlineIR>>,
        sandbox: Vec<SandboxTokenIR>,
    },
    Diagram {
        source: DiagramSourceIR,
        caption: Option<Vec<InlineIR>>,
        label: Option<LabelId>,
    },
    Html {
        sanitized: String,
    },
    Bibliography,
    Error {
        diagnostic: u32,
    },
    Custom {
        renderer: String,
        #[cfg_attr(feature = "ts", ts(type = "unknown"))]
        data: serde_json::Value,
    },
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PortalIR {
    pub target: PortId,
    pub kind: PortalKindIR,
    pub title: Vec<InlineIR>,
    pub summary: Option<Vec<InlineIR>>,
    pub teaser: Option<Vec<BlockIR>>,
    pub emphasis: EmphasisIR,
    pub group: Option<String>,
    pub auto: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum PortalKindIR {
    Child,
    Teleport { link_type: LinkTypeIR },
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct AnchorIR {
    pub key: AnchorKey,
    pub name: String,
    pub target: AnchorTargetIR,
    pub caption: Option<Vec<InlineIR>>,
    pub implements: Vec<LabelRefIR>,
    pub collapse: CollapseIR,
    pub slice: Option<CodeSliceIR>,
    pub drift: DriftIR,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum AnchorTargetIR {
    Symbol { file: RelPath, path: String },
    Region { file: RelPath, start: u32, end: u32 },
    File { file: RelPath },
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CodeSliceIR {
    pub file: RelPath,
    pub lang: Option<String>,
    pub start_line: u32,
    pub end_line: u32,
    pub symbol_kind: Option<SymbolKindIR>,
    pub qualified_path: Option<String>,
    pub signature_lines: Option<u32>,
    pub lines: Vec<HlLineIR>,
    pub emphasize: Vec<u32>,
    pub stale: bool,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DriftIR {
    pub state: DriftStateIR,
    pub baselined: bool,
    pub relocated_to: Option<SymbolLocIR>,
    pub candidates: Vec<SymbolLocIR>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum DriftStateIR {
    Fresh,
    Moved,
    Changed,
    Broken,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SymbolLocIR {
    pub file: RelPath,
    pub path: String,
    pub start_line: u32,
}

/// Highlighted line: tuples of `(class index, text)`.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct HlLineIR(pub Vec<(u8, String)>);

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct AnchorRefIR {
    pub port: PortId,
    pub key: AnchorKey,
    pub block: BlockId,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LabelRefIR {
    pub label: LabelId,
    pub port: PortId,
    pub block: BlockId,
    pub number: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct AssetRefIR {
    pub hash: Hash128,
    pub mime: String,
    pub bytes: u64,
    pub ext: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum CollapseIR {
    #[default]
    Full,
    Signature,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SymbolKindIR {
    Function,
    Method,
    Struct,
    Class,
    Enum,
    Trait,
    Interface,
    Module,
    Macro,
    Constant,
    Type,
    Subroutine,
    Program,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum DiagramSourceIR {
    Svg { asset: AssetRefIR },
    Mermaid { code: String },
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SandboxTokenIR {
    AllowScripts,
    AllowPopups,
    AllowDownloads,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum PlotKindIR {
    Plotly,
    VegaLite,
    Vega,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum AlignIR {
    None,
    Left,
    Center,
    Right,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum AdmonitionKindIR {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
    Danger,
    Attention,
    Hint,
    Error,
    Seealso,
    Generic,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum OutputIR {
    Text { text: String },
    Image { asset: AssetRefIR },
    Html { sanitized: String },
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct TermLinkIR {
    pub tex_span: (u32, u32),
    pub anchor: AnchorKey,
    pub lines: (u32, u32),
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum CiteModeIR {
    Parenthetical,
    Narrative,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(tag = "type", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum InlineIR {
    Text {
        text: String,
    },
    Emph {
        children: Vec<InlineIR>,
    },
    Strong {
        children: Vec<InlineIR>,
    },
    Strike {
        children: Vec<InlineIR>,
    },
    Sub {
        children: Vec<InlineIR>,
    },
    Sup {
        children: Vec<InlineIR>,
    },
    Code {
        text: String,
    },
    Math {
        tex: String,
    },
    Link {
        href: String,
        title: Option<String>,
        children: Vec<InlineIR>,
    },
    PortRef {
        target: PortId,
        link_type: LinkTypeIR,
        children: Vec<InlineIR>,
    },
    SymRef {
        target: String,
        resolved: Option<SymbolLocIR>,
        anchor: Option<AnchorRefIR>,
        children: Vec<InlineIR>,
    },
    EqRef {
        label: LabelId,
        port: PortId,
        block: BlockId,
        number: Option<String>,
    },
    Ref {
        label: LabelId,
        port: PortId,
        block: BlockId,
        children: Vec<InlineIR>,
    },
    Cite {
        keys: Vec<String>,
        mode: CiteModeIR,
        rendered: String,
    },
    Image {
        asset: AssetRefIR,
        alt: String,
    },
    FootnoteRef {
        n: u32,
    },
    SoftBreak,
    HardBreak,
    Html {
        sanitized: String,
    },
    Unresolved {
        text: String,
        diagnostic: u32,
    },
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct BibEntryIR {
    pub key: String,
    pub rendered: Vec<InlineIR>,
    pub doi: Option<String>,
    pub url: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct FootnoteIR {
    pub n: u32,
    pub blocks: Vec<BlockIR>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DiagnosticIR {
    pub code: String,
    pub severity: SeverityIR,
    pub message: String,
    pub port: Option<PortId>,
    pub block: Option<BlockId>,
    pub span: Option<SourceSpanIR>,
    pub help: Option<String>,
    pub related: Vec<SourceSpanIR>,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SeverityIR {
    Error,
    Warning,
    Info,
    Hint,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct SourceSpanIR {
    pub file: RelPath,
    pub origin: SpanOriginIR,
    pub line: u32,
    pub col: u32,
    pub end_line: u32,
    pub end_col: u32,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "ts", ts(export, export_to = "../../web/src/ir/generated/"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SpanOriginIR {
    Map,
    Target,
}
