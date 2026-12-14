use crate::ast::{Block, DirectiveBody, DirectiveNode, Inline, Node, PortAst, Span};
use pulldown_cmark::{
    CodeBlockKind, Event, HeadingLevel, MetadataBlockKind, Options, Parser, Tag, TagEnd,
};
use scopic_config::PortFrontmatter;
use scopic_ir::{DiagnosticIR, SeverityIR, SourceSpanIR, SpanOriginIR};
use std::ops::Range;

struct LineIndex {
    line_starts: Vec<usize>,
}

impl LineIndex {
    fn new(src: &str) -> Self {
        let mut line_starts = vec![0];
        for (idx, b) in src.bytes().enumerate() {
            if b == b'\n' {
                line_starts.push(idx + 1);
            }
        }
        Self { line_starts }
    }

    fn span(&self, range: Range<usize>) -> Span {
        let (line, col) = self.line_col(range.start);
        let (end_line, end_col) = self.line_col(range.end);
        Span {
            start_byte: range.start,
            end_byte: range.end,
            line,
            col,
            end_line,
            end_col,
        }
    }

    fn line_col(&self, offset: usize) -> (u32, u32) {
        let idx = match self.line_starts.binary_search(&offset) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        let line_start = self.line_starts[idx];
        let line = u32::try_from(idx + 1).unwrap_or(u32::MAX);
        let col = u32::try_from(offset.saturating_sub(line_start) + 1).unwrap_or(u32::MAX);
        (line, col)
    }
}

fn hash128(bytes: &[u8]) -> String {
    let hex = blake3::hash(bytes).to_hex();
    hex.as_str()[..32].to_owned()
}

fn make_diag(
    code: &str,
    severity: SeverityIR,
    message: String,
    source_path: &str,
    span: Span,
) -> DiagnosticIR {
    DiagnosticIR {
        code: code.to_owned(),
        severity,
        message,
        port: None,
        block: None,
        span: Some(SourceSpanIR {
            file: source_path.to_owned(),
            origin: SpanOriginIR::Map,
            line: span.line,
            col: span.col,
            end_line: span.end_line,
            end_col: span.end_col,
        }),
        help: None,
        related: Vec::new(),
    }
}

/// Parse raw Port Markdown bytes into a [`PortAst`] (§6.1).
#[must_use]
pub fn parse_port(raw_bytes: &[u8], source_path: &str) -> PortAst {
    let source_hash = hash128(raw_bytes);
    let mut diagnostics = Vec::new();

    let decoded = match std::str::from_utf8(raw_bytes) {
        Ok(s) => s.to_owned(),
        Err(err) => {
            diagnostics.push(make_diag(
                "SCOP-P100",
                SeverityIR::Error,
                format!("invalid UTF-8 at byte {}: {err}", err.valid_up_to()),
                source_path,
                Span {
                    start_byte: err.valid_up_to(),
                    end_byte: err.valid_up_to(),
                    line: 1,
                    col: 1,
                    end_line: 1,
                    end_col: 1,
                },
            ));
            String::from_utf8_lossy(raw_bytes).into_owned()
        }
    };

    let normalized = decoded.replace("\r\n", "\n");
    let lines = LineIndex::new(&normalized);
    let (frontmatter, blocks) = parse_events(&normalized, source_path, &lines, &mut diagnostics);

    PortAst {
        frontmatter,
        blocks,
        diagnostics,
        source_hash,
    }
}

fn parse_events(
    normalized: &str,
    source_path: &str,
    lines: &LineIndex,
    diagnostics: &mut Vec<DiagnosticIR>,
) -> (Option<(PortFrontmatter, Span)>, Vec<Node<Block>>) {
    let opts = Options::ENABLE_MATH
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH;

    let mut events = Parser::new_ext(normalized, opts).into_offset_iter();
    let mut frontmatter = None;
    let mut blocks = Vec::new();

    while let Some((event, range)) = events.next() {
        match event {
            Event::Start(Tag::MetadataBlock(MetadataBlockKind::YamlStyle)) => {
                let span = lines.span(range);
                let yaml_buf = collect_raw_text(&mut events, |e| {
                    matches!(e, Event::End(TagEnd::MetadataBlock(_)))
                });
                match PortFrontmatter::from_yaml_str(&yaml_buf) {
                    Ok(fm) => frontmatter = Some((fm, span)),
                    Err(err) => diagnostics.push(make_diag(
                        "SCOP-P101",
                        SeverityIR::Error,
                        format!("invalid YAML frontmatter: {err}"),
                        source_path,
                        span,
                    )),
                }
            }
            Event::Start(Tag::Heading { level, .. }) => {
                let span = lines.span(range);
                let inlines = collect_inlines(&mut events, lines, InlineEnd::Heading);
                blocks.push(Node {
                    value: Block::Heading {
                        level: heading_level_u8(level),
                        inlines,
                        target: None,
                    },
                    span,
                });
            }
            Event::Start(Tag::Paragraph) => {
                let span = lines.span(range);
                let inlines = collect_inlines(&mut events, lines, InlineEnd::Paragraph);
                if !inlines.is_empty() {
                    blocks.push(Node {
                        value: Block::Paragraph(inlines),
                        span,
                    });
                }
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                let span = lines.span(range);
                let code_buf =
                    collect_raw_text(&mut events, |e| matches!(e, Event::End(TagEnd::CodeBlock)));
                let info = match kind {
                    CodeBlockKind::Fenced(s) => Some(s.trim().to_owned()),
                    CodeBlockKind::Indented => None,
                };
                let block = if let Some(info_str) = &info
                    && let Some((name, arg)) = parse_directive_header(info_str)
                {
                    Block::Directive(parse_directive_body(&name, arg, &code_buf, span))
                } else {
                    Block::Code {
                        lang: info.filter(|s| !s.is_empty()),
                        text: code_buf,
                    }
                };
                blocks.push(Node { value: block, span });
            }
            Event::Rule => blocks.push(Node {
                value: Block::ThematicBreak,
                span: lines.span(range),
            }),
            _ => {}
        }
    }

    (frontmatter, blocks)
}

fn collect_raw_text<'a, I, F>(events: &mut I, is_end: F) -> String
where
    I: Iterator<Item = (Event<'a>, Range<usize>)>,
    F: Fn(&Event<'a>) -> bool,
{
    let mut buf = String::new();
    for (ev, _) in events.by_ref() {
        if is_end(&ev) {
            break;
        }
        if let Event::Text(t) = ev {
            buf.push_str(&t);
        }
    }
    buf
}

const fn heading_level_u8(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

#[derive(Clone, Copy)]
enum InlineEnd {
    Heading,
    Paragraph,
    Emphasis,
    Strong,
}

impl InlineEnd {
    const fn matches(self, ev: &Event<'_>) -> bool {
        match self {
            Self::Heading => matches!(ev, Event::End(TagEnd::Heading(_))),
            Self::Paragraph => matches!(ev, Event::End(TagEnd::Paragraph)),
            Self::Emphasis => matches!(ev, Event::End(TagEnd::Emphasis)),
            Self::Strong => matches!(ev, Event::End(TagEnd::Strong)),
        }
    }
}

fn collect_inlines<'a, I>(events: &mut I, lines: &LineIndex, end: InlineEnd) -> Vec<Node<Inline>>
where
    I: Iterator<Item = (Event<'a>, Range<usize>)>,
{
    let mut out = Vec::new();
    while let Some((ev, range)) = events.next() {
        if end.matches(&ev) {
            break;
        }
        let span = lines.span(range);
        match ev {
            Event::Text(t) => out.push(Node {
                value: Inline::Text(t.into_string()),
                span,
            }),
            Event::Code(c) => out.push(Node {
                value: Inline::Code(c.into_string()),
                span,
            }),
            Event::SoftBreak => out.push(Node {
                value: Inline::SoftBreak,
                span,
            }),
            Event::HardBreak => out.push(Node {
                value: Inline::HardBreak,
                span,
            }),
            Event::Start(Tag::Emphasis) => {
                let inner = collect_inlines(events, lines, InlineEnd::Emphasis);
                out.push(Node {
                    value: Inline::Emph(inner),
                    span,
                });
            }
            Event::Start(Tag::Strong) => {
                let inner = collect_inlines(events, lines, InlineEnd::Strong);
                out.push(Node {
                    value: Inline::Strong(inner),
                    span,
                });
            }
            _ => {}
        }
    }
    out
}

fn parse_directive_header(info: &str) -> Option<(String, Option<String>)> {
    let rest = info.strip_prefix('{')?;
    let close = rest.find('}')?;
    let name = rest[..close].trim();
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return None;
    }
    let arg_raw = rest[close + 1..].trim();
    let arg = if arg_raw.is_empty() {
        None
    } else {
        Some(arg_raw.to_owned())
    };
    Some((name.to_owned(), arg))
}

fn parse_directive_body(
    name: &str,
    argument: Option<String>,
    raw_body: &str,
    directive_span: Span,
) -> DirectiveNode {
    let mut options = Vec::new();
    let mut body_lines = Vec::new();
    let mut in_options = true;

    for line in raw_body.lines() {
        if in_options
            && let Some(after_colon) = line.strip_prefix(':')
            && let Some(end_colon) = after_colon.find(':')
        {
            let key = after_colon[..end_colon].trim();
            if !key.is_empty()
                && key
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            {
                let val = after_colon[end_colon + 1..].trim().to_owned();
                options.push((key.to_owned(), val, directive_span));
                continue;
            }
        }
        in_options = false;
        body_lines.push(line);
    }

    let joined = body_lines.join("\n");
    let trimmed_body = joined.trim();
    let body = if trimmed_body.is_empty() {
        DirectiveBody::Empty
    } else {
        DirectiveBody::Raw(trimmed_body.to_owned())
    };

    DirectiveNode {
        name: name.to_owned(),
        argument,
        options,
        body,
        target: None,
    }
}
