use scopic_config::PortFrontmatter;
use scopic_ir::{DiagnosticIR, Hash128};

/// Source byte range and 1-based line/column coordinates in the original Port file (§6.8).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Span {
    pub start_byte: usize,
    pub end_byte: usize,
    pub line: u32,
    pub col: u32,
    pub end_line: u32,
    pub end_col: u32,
}

/// AST node annotated with original source [`Span`].
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Node<T> {
    pub value: T,
    pub span: Span,
}

/// Parsed representation of a single Port Markdown file (§6.2).
#[derive(Clone, Debug)]
pub struct PortAst {
    pub frontmatter: Option<(PortFrontmatter, Span)>,
    pub blocks: Vec<Node<Block>>,
    pub diagnostics: Vec<DiagnosticIR>,
    pub source_hash: Hash128,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Block {
    Heading {
        level: u8,
        inlines: Vec<Node<Inline>>,
        target: Option<String>,
    },
    Paragraph(Vec<Node<Inline>>),
    Code {
        lang: Option<String>,
        text: String,
    },
    Directive(DirectiveNode),
    ThematicBreak,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DirectiveNode {
    pub name: String,
    pub argument: Option<String>,
    pub options: Vec<(String, String, Span)>,
    pub body: DirectiveBody,
    pub target: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum DirectiveBody {
    Empty,
    Raw(String),
    Parsed(Vec<Node<Block>>),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Inline {
    Text(String),
    Emph(Vec<Node<Inline>>),
    Strong(Vec<Node<Inline>>),
    Code(String),
    SoftBreak,
    HardBreak,
}
