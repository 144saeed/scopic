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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    None,
    Left,
    Center,
    Right,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Block {
    Heading {
        level: u8,
        inlines: Vec<Node<Inline>>,
        target: Option<String>,
    },
    Paragraph(Vec<Node<Inline>>),
    List {
        ordered: bool,
        start: Option<u64>,
        items: Vec<Vec<Node<Block>>>,
    },
    Table {
        align: Vec<Align>,
        head: Vec<Vec<Node<Inline>>>,
        rows: Vec<Vec<Vec<Node<Inline>>>>,
    },
    BlockQuote(Vec<Node<Block>>),
    ThematicBreak,
    Code {
        lang: Option<String>,
        text: String,
    },
    Math {
        tex: String,
        label: Option<String>,
    },
    Directive(DirectiveNode),
    Html(String),
    FootnoteDef {
        label: String,
        blocks: Vec<Node<Block>>,
    },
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
    Strike(Vec<Node<Inline>>),
    Code(String),
    Math(String),
    Link {
        href: String,
        title: Option<String>,
        children: Vec<Node<Inline>>,
    },
    Image {
        src: String,
        alt: String,
    },
    Role {
        name: String,
        content: String,
    },
    Cite {
        keys: Vec<String>,
        bracketed: bool,
    },
    FootnoteRef(String),
    SoftBreak,
    HardBreak,
    Html(String),
}
