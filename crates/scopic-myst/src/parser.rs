use crate::ast::{Align, Block, DirectiveBody, DirectiveNode, Inline, Node, PortAst, Span};
use crate::colon_fence::preprocess_myst;
use pulldown_cmark::{
    Alignment, CodeBlockKind, Event, HeadingLevel, MetadataBlockKind, Options, Parser, Tag, TagEnd,
};
use scopic_config::PortFrontmatter;
use scopic_ir::{DiagnosticIR, SeverityIR, SourceSpanIR, SpanOriginIR};
use std::collections::BTreeSet;
use std::ops::Range;

struct LineIndex<'a> {
    src: &'a str,
    line_starts: Vec<usize>,
    line_map: &'a [u32],
    line_offset: u32,
}

impl<'a> LineIndex<'a> {
    fn new(src: &'a str, line_map: &'a [u32], line_offset: u32) -> Self {
        let mut line_starts = vec![0];
        for (idx, b) in src.bytes().enumerate() {
            if b == b'\n' {
                line_starts.push(idx + 1);
            }
        }
        Self {
            src,
            line_starts,
            line_map,
            line_offset,
        }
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
        let mapped_line = self
            .line_map
            .get(idx)
            .copied()
            .unwrap_or_else(|| u32::try_from(idx + 1).unwrap_or(u32::MAX))
            .saturating_add(self.line_offset);
        let col = u32::try_from(offset.saturating_sub(line_start) + 1).unwrap_or(u32::MAX);
        (mapped_line, col)
    }

    fn slice(&self, range: Range<usize>) -> &'a str {
        self.src.get(range).unwrap_or("")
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
    let pre = preprocess_myst(&normalized);
    let lines = LineIndex::new(&pre.text, &pre.line_map, 0);
    let (frontmatter, blocks) =
        parse_block_stream(&pre.text, source_path, &lines, &mut diagnostics, true);

    PortAst {
        frontmatter,
        blocks,
        diagnostics,
        source_hash,
    }
}

#[derive(Clone, Copy)]
enum BlockStop {
    Eof,
    BlockQuote,
    FootnoteDef,
}

impl BlockStop {
    const fn matches(self, ev: &Event<'_>) -> bool {
        match self {
            Self::Eof => false,
            Self::BlockQuote => matches!(ev, Event::End(TagEnd::BlockQuote(_))),
            Self::FootnoteDef => matches!(ev, Event::End(TagEnd::FootnoteDefinition)),
        }
    }
}

fn parse_block_stream(
    src: &str,
    source_path: &str,
    lines: &LineIndex<'_>,
    diagnostics: &mut Vec<DiagnosticIR>,
    allow_frontmatter: bool,
) -> (Option<(PortFrontmatter, Span)>, Vec<Node<Block>>) {
    let opts = Options::ENABLE_MATH
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
        | Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH;

    let mut events = Parser::new_ext(src, opts).into_offset_iter();
    parse_blocks_until(
        &mut events,
        source_path,
        lines,
        diagnostics,
        allow_frontmatter,
        BlockStop::Eof,
    )
}

// TODO(M1 parser step): split per-event handlers; allowed only to unblock CI.
#[allow(clippy::too_many_lines)]
fn parse_blocks_until<'a, I>(
    events: &mut I,
    source_path: &str,
    lines: &LineIndex<'_>,
    diagnostics: &mut Vec<DiagnosticIR>,
    allow_frontmatter: bool,
    stop: BlockStop,
) -> (Option<(PortFrontmatter, Span)>, Vec<Node<Block>>)
where
    I: Iterator<Item = (Event<'a>, Range<usize>)>,
{
    let mut frontmatter = None;
    let mut blocks: Vec<Node<Block>> = Vec::new();
    let mut pending_target: Option<String> = None;

    while let Some((event, range)) = events.next() {
        if stop.matches(&event) {
            break;
        }
        match event {
            Event::Start(Tag::MetadataBlock(MetadataBlockKind::YamlStyle)) => {
                let span = lines.span(range);
                let yaml_buf = collect_raw_text(events, |e| {
                    matches!(e, Event::End(TagEnd::MetadataBlock(_)))
                });
                if allow_frontmatter && frontmatter.is_none() {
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
            }
            Event::Start(Tag::Heading { level, .. }) => {
                let span = lines.span(range);
                let inlines = collect_inlines(events, lines, InlineEnd::Heading);
                blocks.push(Node {
                    value: Block::Heading {
                        level: heading_level_u8(level),
                        inlines,
                        target: pending_target.take(),
                    },
                    span,
                });
            }
            Event::Start(Tag::Paragraph) => {
                let span = lines.span(range.clone());
                let raw_para = lines.slice(range);
                if let Some(target_label) = parse_target_line(raw_para) {
                    let _ = collect_inlines(events, lines, InlineEnd::Paragraph);
                    pending_target = Some(target_label);
                    continue;
                }

                let para_events = collect_raw_paragraph_events(events);
                if let Some((tex, eq_label)) = try_extract_display_math(
                    &para_events,
                    pending_target.clone(),
                    source_path,
                    span,
                    diagnostics,
                ) {
                    pending_target = None;
                    blocks.push(Node {
                        value: Block::Math {
                            tex,
                            label: eq_label,
                        },
                        span,
                    });
                } else {
                    pending_target = None;
                    let mut iter = para_events.into_iter();
                    let inlines = collect_inlines(&mut iter, lines, InlineEnd::Paragraph);
                    if !inlines.is_empty() {
                        blocks.push(Node {
                            value: Block::Paragraph(inlines),
                            span,
                        });
                    }
                }
            }
            Event::Start(Tag::List(start)) => {
                let span = lines.span(range);
                let mut items = Vec::new();
                while let Some((ev, _)) = events.next() {
                    if matches!(ev, Event::End(TagEnd::List(_))) {
                        break;
                    }
                    if matches!(ev, Event::Start(Tag::Item)) {
                        let mut item = wrap_tight_inlines(collect_item_events(events)).into_iter();
                        let (_, item_blocks) = parse_blocks_until(
                            &mut item,
                            source_path,
                            lines,
                            diagnostics,
                            false,
                            BlockStop::Eof,
                        );
                        items.push(item_blocks);
                    }
                }
                blocks.push(Node {
                    value: Block::List {
                        ordered: start.is_some(),
                        start,
                        items,
                    },
                    span,
                });
            }
            Event::Start(Tag::Table(alignments)) => {
                let span = lines.span(range);
                let align = alignments.into_iter().map(map_alignment).collect();
                let mut head = Vec::new();
                let mut rows = Vec::new();
                while let Some((ev, _)) = events.next() {
                    match ev {
                        Event::End(TagEnd::Table) => break,
                        Event::Start(Tag::TableHead) => {
                            head = collect_table_row(events, lines, true);
                        }
                        Event::Start(Tag::TableRow) => {
                            rows.push(collect_table_row(events, lines, false));
                        }
                        _ => {}
                    }
                }
                blocks.push(Node {
                    value: Block::Table { align, head, rows },
                    span,
                });
            }
            Event::Start(Tag::BlockQuote(_)) => {
                let span = lines.span(range);
                let (_, children) = parse_blocks_until(
                    events,
                    source_path,
                    lines,
                    diagnostics,
                    false,
                    BlockStop::BlockQuote,
                );
                blocks.push(Node {
                    value: Block::BlockQuote(children),
                    span,
                });
            }
            Event::Start(Tag::FootnoteDefinition(label)) => {
                let span = lines.span(range);
                let (_, fn_blocks) = parse_blocks_until(
                    events,
                    source_path,
                    lines,
                    diagnostics,
                    false,
                    BlockStop::FootnoteDef,
                );
                blocks.push(Node {
                    value: Block::FootnoteDef {
                        label: label.into_string(),
                        blocks: fn_blocks,
                    },
                    span,
                });
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                let span = lines.span(range);
                let code_buf =
                    collect_raw_text(events, |e| matches!(e, Event::End(TagEnd::CodeBlock)));
                let info = match kind {
                    CodeBlockKind::Fenced(s) => Some(s.trim().to_owned()),
                    CodeBlockKind::Indented => None,
                };
                let block = if let Some(info_str) = &info
                    && let Some((name, arg)) = parse_directive_header(info_str)
                {
                    let mut dir =
                        parse_directive_body(&name, arg, &code_buf, span, source_path, diagnostics);
                    dir.target = pending_target.take();
                    Block::Directive(dir)
                } else {
                    pending_target = None;
                    Block::Code {
                        lang: info.filter(|s| !s.is_empty()),
                        text: code_buf,
                    }
                };
                blocks.push(Node { value: block, span });
            }
            // An HTML block arrives as one `Html` event per line; keep it whole so it is
            // sanitised as a unit (§6.7) instead of line by line.
            Event::Start(Tag::HtmlBlock) => {
                let span = lines.span(range);
                let mut buf = String::new();
                for (ev, _) in events.by_ref() {
                    match ev {
                        Event::End(TagEnd::HtmlBlock) => break,
                        Event::Html(t) | Event::Text(t) => buf.push_str(&t),
                        _ => {}
                    }
                }
                blocks.push(Node {
                    value: Block::Html(buf),
                    span,
                });
            }
            Event::Html(raw) | Event::InlineHtml(raw) => {
                blocks.push(Node {
                    value: Block::Html(raw.into_string()),
                    span: lines.span(range),
                });
            }
            Event::Rule => {
                pending_target = None;
                blocks.push(Node {
                    value: Block::ThematicBreak,
                    span: lines.span(range),
                });
            }
            _ => {}
        }
    }

    (frontmatter, blocks)
}

/// The events of one list item, up to (not including) its matching `End(Item)`.
fn collect_item_events<'a, I>(events: &mut I) -> Vec<(Event<'a>, Range<usize>)>
where
    I: Iterator<Item = (Event<'a>, Range<usize>)>,
{
    let mut out = Vec::new();
    let mut depth = 0usize;
    for (ev, range) in events.by_ref() {
        match &ev {
            Event::Start(Tag::Item) => depth += 1,
            Event::End(TagEnd::Item) if depth == 0 => break,
            Event::End(TagEnd::Item) => depth -= 1,
            _ => {}
        }
        out.push((ev, range));
    }
    out
}

/// In a tight list item pulldown-cmark emits inline events with no `Paragraph`
/// around them; wrap each top-level run of inline events in a synthetic paragraph so
/// the block parser sees the same shape as for loose items.
fn wrap_tight_inlines<'a>(item: Vec<(Event<'a>, Range<usize>)>) -> Vec<(Event<'a>, Range<usize>)> {
    let mut out = Vec::with_capacity(item.len() + 2);
    let mut run: Vec<(Event<'a>, Range<usize>)> = Vec::new();
    let mut block_depth = 0usize;
    let mut inline_depth = 0usize;
    for (ev, range) in item {
        if block_depth == 0 && (inline_depth > 0 || is_inline_event(&ev)) {
            match &ev {
                Event::Start(_) => inline_depth += 1,
                Event::End(_) => inline_depth = inline_depth.saturating_sub(1),
                _ => {}
            }
            run.push((ev, range));
            continue;
        }
        flush_inline_run(&mut run, &mut out);
        match &ev {
            Event::Start(_) => block_depth += 1,
            Event::End(_) => block_depth = block_depth.saturating_sub(1),
            _ => {}
        }
        out.push((ev, range));
    }
    flush_inline_run(&mut run, &mut out);
    out
}

fn flush_inline_run<'a>(
    run: &mut Vec<(Event<'a>, Range<usize>)>,
    out: &mut Vec<(Event<'a>, Range<usize>)>,
) {
    if let (Some(first), Some(last)) = (run.first(), run.last()) {
        let range = first.1.start..last.1.end;
        out.push((Event::Start(Tag::Paragraph), range.clone()));
        out.append(run);
        out.push((Event::End(TagEnd::Paragraph), range));
    }
}

const fn is_inline_event(ev: &Event<'_>) -> bool {
    matches!(
        ev,
        Event::Text(_)
            | Event::Code(_)
            | Event::InlineMath(_)
            | Event::InlineHtml(_)
            | Event::SoftBreak
            | Event::HardBreak
            | Event::FootnoteReference(_)
            | Event::Start(
                Tag::Emphasis
                    | Tag::Strong
                    | Tag::Strikethrough
                    | Tag::Link { .. }
                    | Tag::Image { .. }
            )
    )
}

fn collect_raw_paragraph_events<'a, I>(events: &mut I) -> Vec<(Event<'a>, Range<usize>)>
where
    I: Iterator<Item = (Event<'a>, Range<usize>)>,
{
    let mut out = Vec::new();
    for (ev, range) in events.by_ref() {
        let is_end = matches!(ev, Event::End(TagEnd::Paragraph));
        out.push((ev, range));
        if is_end {
            break;
        }
    }
    out
}

fn parse_target_line(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let inner = trimmed.strip_prefix('(')?.strip_suffix(")=")?.trim();
    if is_valid_myst_label(inner) {
        Some(inner.to_owned())
    } else {
        None
    }
}

fn is_valid_myst_label(label: &str) -> bool {
    let mut chars = label.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':' | '.' | '-'))
}

fn try_extract_display_math(
    para_events: &[(Event<'_>, Range<usize>)],
    pending_target: Option<String>,
    source_path: &str,
    span: Span,
    diagnostics: &mut Vec<DiagnosticIR>,
) -> Option<(String, Option<String>)> {
    let mut content: Vec<&Event<'_>> = para_events
        .iter()
        .map(|(ev, _)| ev)
        .filter(|ev| !matches!(ev, Event::End(TagEnd::Paragraph) | Event::SoftBreak))
        .collect();

    let mut leading_target = pending_target;
    if let Some(Event::Text(head)) = content.first()
        && let Some(lbl) = parse_target_line(head)
    {
        if leading_target.is_none() {
            leading_target = Some(lbl);
        }
        content.remove(0);
    }

    let (raw_tex, trailing_label) = match content.as_slice() {
        [Event::DisplayMath(tex)] => (tex.as_ref(), None),
        [Event::DisplayMath(tex), Event::Text(tail)] => {
            let trimmed = tail.trim();
            let inner = trimmed.strip_prefix('(')?.strip_suffix(')')?.trim();
            if is_valid_myst_label(inner) {
                (tex.as_ref(), Some(inner.to_owned()))
            } else {
                return None;
            }
        }
        _ => return None,
    };

    let label = match (leading_target, trailing_label) {
        (Some(a), Some(b)) if a != b => {
            diagnostics.push(make_diag(
                "SCOP-R403",
                SeverityIR::Error,
                format!("conflicting equation labels `{a}` and `{b}`"),
                source_path,
                span,
            ));
            Some(a)
        }
        (Some(a), _) => Some(a),
        (None, b) => b,
    };

    let cleaned_tex = strip_tex_label_commands(raw_tex, source_path, span, diagnostics);
    Some((cleaned_tex, label))
}

pub(crate) fn strip_tex_label_commands(
    tex: &str,
    source_path: &str,
    span: Span,
    diagnostics: &mut Vec<DiagnosticIR>,
) -> String {
    let mut out = String::with_capacity(tex.len());
    let mut rest = tex;
    let mut stripped = false;

    while let Some(pos) = rest.find(r"\label{") {
        out.push_str(&rest[..pos]);
        let after = &rest[pos + 7..];
        if let Some(close) = after.find('}') {
            stripped = true;
            rest = &after[close + 1..];
        } else {
            out.push_str(&rest[pos..]);
            rest = "";
            break;
        }
    }
    out.push_str(rest);

    if stripped {
        diagnostics.push(make_diag(
            "SCOP-P112",
            SeverityIR::Hint,
            "stripped `\\label{}` inside TeX; use MyST `$$ ... $$ (label)` or `:label:` syntax"
                .to_owned(),
            source_path,
            span,
        ));
    }
    out.trim().to_owned()
}

const fn map_alignment(a: Alignment) -> Align {
    match a {
        Alignment::None => Align::None,
        Alignment::Left => Align::Left,
        Alignment::Center => Align::Center,
        Alignment::Right => Align::Right,
    }
}

fn collect_table_row<'a, I>(
    events: &mut I,
    lines: &LineIndex<'_>,
    is_head: bool,
) -> Vec<Vec<Node<Inline>>>
where
    I: Iterator<Item = (Event<'a>, Range<usize>)>,
{
    let mut cells = Vec::new();
    while let Some((ev, _)) = events.next() {
        if is_head && matches!(ev, Event::End(TagEnd::TableHead)) {
            break;
        }
        if !is_head && matches!(ev, Event::End(TagEnd::TableRow)) {
            break;
        }
        if matches!(ev, Event::Start(Tag::TableCell)) {
            cells.push(collect_inlines(events, lines, InlineEnd::TableCell));
        }
    }
    cells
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
    Strikethrough,
    Link,
    Image,
    TableCell,
}

impl InlineEnd {
    const fn matches(self, ev: &Event<'_>) -> bool {
        match self {
            Self::Heading => matches!(ev, Event::End(TagEnd::Heading(_))),
            Self::Paragraph => matches!(ev, Event::End(TagEnd::Paragraph)),
            Self::Emphasis => matches!(ev, Event::End(TagEnd::Emphasis)),
            Self::Strong => matches!(ev, Event::End(TagEnd::Strong)),
            Self::Strikethrough => matches!(ev, Event::End(TagEnd::Strikethrough)),
            Self::Link => matches!(ev, Event::End(TagEnd::Link)),
            Self::Image => matches!(ev, Event::End(TagEnd::Image)),
            Self::TableCell => matches!(ev, Event::End(TagEnd::TableCell)),
        }
    }
}

fn collect_inlines<'a, I>(
    events: &mut I,
    lines: &LineIndex<'_>,
    end: InlineEnd,
) -> Vec<Node<Inline>>
where
    I: Iterator<Item = (Event<'a>, Range<usize>)>,
{
    let mut out: Vec<Node<Inline>> = Vec::new();
    while let Some((ev, range)) = events.next() {
        if end.matches(&ev) {
            break;
        }
        let span = lines.span(range.clone());
        match ev {
            Event::Text(t) => push_text(&mut out, t.as_ref(), span),
            Event::Code(c) => {
                if let Some(role_name) = try_consume_preceding_role(&mut out, lines, range.start) {
                    out.push(Node {
                        value: Inline::Role {
                            name: role_name,
                            content: c.into_string(),
                        },
                        span,
                    });
                } else {
                    out.push(Node {
                        value: Inline::Code(c.into_string()),
                        span,
                    });
                }
            }
            Event::InlineMath(tex) => out.push(Node {
                value: Inline::Math(tex.into_string()),
                span,
            }),
            Event::InlineHtml(html) => out.push(Node {
                value: Inline::Html(html.into_string()),
                span,
            }),
            Event::FootnoteReference(name) => out.push(Node {
                value: Inline::FootnoteRef(name.into_string()),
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
            Event::Start(Tag::Strikethrough) => {
                let inner = collect_inlines(events, lines, InlineEnd::Strikethrough);
                out.push(Node {
                    value: Inline::Strike(inner),
                    span,
                });
            }
            Event::Start(Tag::Link {
                dest_url, title, ..
            }) => {
                let inner = collect_inlines(events, lines, InlineEnd::Link);
                let title_opt = if title.is_empty() {
                    None
                } else {
                    Some(title.into_string())
                };
                out.push(Node {
                    value: Inline::Link {
                        href: dest_url.into_string(),
                        title: title_opt,
                        children: inner,
                    },
                    span,
                });
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                let inner = collect_inlines(events, lines, InlineEnd::Image);
                let alt = flatten_inline_nodes(&inner);
                out.push(Node {
                    value: Inline::Image {
                        src: dest_url.into_string(),
                        alt,
                    },
                    span,
                });
            }
            _ => {}
        }
    }
    out
}

fn try_consume_preceding_role(
    out: &mut Vec<Node<Inline>>,
    lines: &LineIndex<'_>,
    code_start_byte: usize,
) -> Option<String> {
    let last = out.last_mut()?;
    let Inline::Text(txt) = &mut last.value else {
        return None;
    };
    let open_brace = txt.rfind('{')?;
    let role_part = txt.get(open_brace + 1..txt.len().checked_sub(1)?)?;
    if !txt.ends_with('}') || !is_valid_role_name(role_part) {
        return None;
    }

    // Check raw source before `{` to ensure it wasn't escaped with `\{role}`
    let role_len_bytes = role_part.len() + 2;
    if let Some(brace_pos) = code_start_byte.checked_sub(role_len_bytes)
        && brace_pos > 0
        && lines.src.as_bytes().get(brace_pos - 1) == Some(&b'\\')
    {
        return None;
    }

    let role_name = role_part.to_owned();
    txt.truncate(open_brace);
    if txt.is_empty() {
        out.pop();
    }
    Some(role_name)
}

fn is_valid_role_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b':'))
}

fn push_text(out: &mut Vec<Node<Inline>>, text: &str, span: Span) {
    if text == "]" && fold_undefined_footnote_ref(out, span) {
        return;
    }
    push_text_with_citations(out, text, span);
}

/// pulldown-cmark leaves a footnote reference without a definition as the text run
/// `[`, `^label`, `]`. Turn it back into a `FootnoteRef` so the engine reports
/// `SCOP-R402` at its position instead of showing literal text silently.
fn fold_undefined_footnote_ref(out: &mut Vec<Node<Inline>>, close: Span) -> bool {
    let n = out.len();
    if n < 2 {
        return false;
    }
    let (Inline::Text(open), Inline::Text(label)) = (&out[n - 2].value, &out[n - 1].value) else {
        return false;
    };
    let Some(label) = label.strip_prefix('^') else {
        return false;
    };
    if open != "[" || label.is_empty() || label.chars().any(char::is_whitespace) {
        return false;
    }
    let label = label.to_owned();
    let start = out[n - 2].span;
    out.truncate(n - 2);
    out.push(Node {
        value: Inline::FootnoteRef(label),
        span: Span {
            start_byte: start.start_byte,
            end_byte: close.end_byte,
            line: start.line,
            col: start.col,
            end_line: close.end_line,
            end_col: close.end_col,
        },
    });
    true
}

fn push_text_with_citations(out: &mut Vec<Node<Inline>>, text: &str, span: Span) {
    let mut rest = text;
    while let Some(open) = rest.find("[@") {
        let before = &rest[..open];
        if !before.is_empty() {
            out.push(Node {
                value: Inline::Text(before.to_owned()),
                span,
            });
        }
        let after = &rest[open + 1..];
        if let Some(close) = after.find(']') {
            let inside = &after[..close];
            let keys: Vec<String> = inside
                .split(';')
                .filter_map(|part| part.trim().strip_prefix('@'))
                .map(|k| k.trim().to_owned())
                .filter(|k| !k.is_empty())
                .collect();
            if !keys.is_empty() {
                out.push(Node {
                    value: Inline::Cite {
                        keys,
                        bracketed: true,
                    },
                    span,
                });
                rest = &after[close + 1..];
                continue;
            }
        }
        out.push(Node {
            value: Inline::Text("[@".to_owned()),
            span,
        });
        rest = &rest[open + 2..];
    }
    if !rest.is_empty() {
        out.push(Node {
            value: Inline::Text(rest.to_owned()),
            span,
        });
    }
}

fn flatten_inline_nodes(nodes: &[Node<Inline>]) -> String {
    let mut s = String::new();
    for n in nodes {
        match &n.value {
            Inline::Text(t) | Inline::Code(t) | Inline::Math(t) => s.push_str(t),
            Inline::Emph(c)
            | Inline::Strong(c)
            | Inline::Strike(c)
            | Inline::Link { children: c, .. } => {
                s.push_str(&flatten_inline_nodes(c));
            }
            Inline::SoftBreak | Inline::HardBreak => s.push(' '),
            _ => {}
        }
    }
    s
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

fn is_container_directive(name: &str) -> bool {
    matches!(
        name,
        "portal"
            | "note"
            | "tip"
            | "important"
            | "warning"
            | "caution"
            | "danger"
            | "attention"
            | "hint"
            | "error"
            | "seealso"
            | "admonition"
    )
}

fn parse_directive_body(
    name: &str,
    argument: Option<String>,
    raw_body: &str,
    directive_span: Span,
    source_path: &str,
    diagnostics: &mut Vec<DiagnosticIR>,
) -> DirectiveNode {
    let mut options = Vec::new();
    let mut seen_keys = BTreeSet::new();
    let mut body_lines = Vec::new();
    let mut in_options = true;
    let mut option_line_count = 0u32;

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
                option_line_count += 1;
                if !seen_keys.insert(key.to_owned()) {
                    diagnostics.push(make_diag(
                        "SCOP-P109",
                        SeverityIR::Warning,
                        format!("duplicate option `:{key}:` in `{{{name}}}` directive"),
                        source_path,
                        directive_span,
                    ));
                }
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
    } else if is_container_directive(name) {
        let inner_lines = LineIndex::new(
            &joined,
            &[],
            directive_span.line.saturating_add(option_line_count),
        );
        let (_, parsed_blocks) =
            parse_block_stream(&joined, source_path, &inner_lines, diagnostics, false);
        DirectiveBody::Parsed(parsed_blocks)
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
