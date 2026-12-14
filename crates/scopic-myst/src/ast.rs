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

impl Block {
    /// Canonical, span-free content key used to derive stable `BlockId`s (§5.4).
    ///
    /// Two blocks with identical kind and content yield identical keys regardless of
    /// where they appear in the file, so inserting or deleting lines elsewhere in a
    /// Port never changes the id of an untouched block.
    #[must_use]
    pub fn content_key(&self) -> String {
        format!("{:?}", strip_block(self))
    }
}

fn strip_nodes<T>(nodes: &[Node<T>], f: fn(&T) -> T) -> Vec<Node<T>> {
    nodes
        .iter()
        .map(|n| Node {
            value: f(&n.value),
            span: Span::default(),
        })
        .collect()
}

fn strip_block(b: &Block) -> Block {
    match b {
        Block::Heading {
            level,
            inlines,
            target,
        } => Block::Heading {
            level: *level,
            inlines: strip_nodes(inlines, strip_inline),
            target: target.clone(),
        },
        Block::Paragraph(inl) => Block::Paragraph(strip_nodes(inl, strip_inline)),
        Block::List {
            ordered,
            start,
            items,
        } => Block::List {
            ordered: *ordered,
            start: *start,
            items: items
                .iter()
                .map(|it| strip_nodes(it, strip_block))
                .collect(),
        },
        Block::Table { align, head, rows } => Block::Table {
            align: align.clone(),
            head: head.iter().map(|c| strip_nodes(c, strip_inline)).collect(),
            rows: rows
                .iter()
                .map(|r| r.iter().map(|c| strip_nodes(c, strip_inline)).collect())
                .collect(),
        },
        Block::BlockQuote(ch) => Block::BlockQuote(strip_nodes(ch, strip_block)),
        Block::Directive(d) => Block::Directive(DirectiveNode {
            name: d.name.clone(),
            argument: d.argument.clone(),
            options: d
                .options
                .iter()
                .map(|(k, v, _)| (k.clone(), v.clone(), Span::default()))
                .collect(),
            body: match &d.body {
                DirectiveBody::Parsed(blocks) => {
                    DirectiveBody::Parsed(strip_nodes(blocks, strip_block))
                }
                other => other.clone(),
            },
            target: d.target.clone(),
        }),
        Block::FootnoteDef { label, blocks } => Block::FootnoteDef {
            label: label.clone(),
            blocks: strip_nodes(blocks, strip_block),
        },
        Block::ThematicBreak | Block::Code { .. } | Block::Math { .. } | Block::Html(_) => {
            b.clone()
        }
    }
}

fn strip_inline(i: &Inline) -> Inline {
    match i {
        Inline::Emph(c) => Inline::Emph(strip_nodes(c, strip_inline)),
        Inline::Strong(c) => Inline::Strong(strip_nodes(c, strip_inline)),
        Inline::Strike(c) => Inline::Strike(strip_nodes(c, strip_inline)),
        Inline::Link {
            href,
            title,
            children,
        } => Inline::Link {
            href: href.clone(),
            title: title.clone(),
            children: strip_nodes(children, strip_inline),
        },
        other => other.clone(),
    }
}
