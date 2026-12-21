//! README seeding (§5.8.1): the README's H1 becomes the Root title, the rest its body.
//!
//! A Port lives in `.scopic/`, not next to the README, so anything that points at a
//! repository path would break: relative links keep only their text, and images
//! (badges, screenshots) are dropped — a Bundle must not fetch remote images either.

/// The seeded Root: title (from the first H1, if any) and body.
#[derive(Debug, PartialEq, Eq)]
pub struct Seed {
    pub title: Option<String>,
    pub body: String,
}

#[must_use]
pub fn seed(readme: &str) -> Seed {
    let text = readme.replace("\r\n", "\n");
    let lines: Vec<&str> = text.lines().collect();
    let mut title = None;
    let mut out: Vec<String> = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    let mut extra_h1 = false;

    // First pass: find the title H1 and whether more H1s follow (then every heading
    // moves down one level, so sections stay below the title).
    let mut title_line = None;
    let mut in_fence = None;
    for (i, line) in lines.iter().enumerate() {
        if toggle_fence(line, &mut in_fence) || in_fence.is_some() {
            continue;
        }
        if let Some(h) = h1(line, lines.get(i + 1).copied()) {
            if title_line.is_none() {
                title_line = Some(i);
                title = Some(plain(&h));
            } else {
                extra_h1 = true;
            }
        }
    }

    let mut skip_underline = false;
    for (i, line) in lines.iter().enumerate() {
        if skip_underline {
            skip_underline = false;
            continue;
        }
        let was_in_fence = fence.is_some();
        if toggle_fence(line, &mut fence) || was_in_fence {
            out.push((*line).to_owned());
            continue;
        }
        if Some(i) == title_line {
            skip_underline = is_setext(lines.get(i + 1).copied(), '=');
            continue;
        }
        if let Some(next) = lines.get(i + 1).copied()
            && !line.trim().is_empty()
            && (is_setext(Some(next), '=') || is_setext(Some(next), '-'))
            && !line.trim_start().starts_with(['-', '*', '+', '|'])
        {
            let level = if is_setext(Some(next), '=') { 1 } else { 2 };
            let level = if extra_h1 { level + 1 } else { level };
            out.push(format!(
                "{} {}",
                "#".repeat(level),
                rewrite_inline(line.trim())
            ));
            skip_underline = true;
            continue;
        }
        if extra_h1 && let Some(level) = atx_level(line) {
            let shifted = (level + 1).min(6);
            let rest = line.trim_start()[level..].trim_start();
            out.push(format!("{} {}", "#".repeat(shifted), rewrite_inline(rest)));
            continue;
        }
        if line.trim_start().starts_with('%') {
            // A MyST comment: keep the text visible.
            out.push(format!("\\{}", line.trim_start()));
            continue;
        }
        let rewritten = rewrite_inline(line);
        if rewritten != *line && only_tags(&rewritten) {
            // Only the wrapper of a removed image is left (`<p align="center"></p>`).
            continue;
        }
        out.push(rewritten);
    }

    // Trim leading/trailing blank lines and collapse runs left by removed badges.
    let mut body = String::new();
    let mut blank = true;
    for l in &out {
        let empty = l.trim().is_empty();
        if empty && blank {
            continue;
        }
        body.push_str(l.trim_end());
        body.push('\n');
        blank = empty;
    }
    while body.ends_with("\n\n") {
        body.pop();
    }
    Seed {
        title,
        body: body.trim_start_matches('\n').to_owned(),
    }
}

/// The line holds nothing but HTML tags and whitespace.
fn only_tags(line: &str) -> bool {
    let mut depth = 0usize;
    let mut tags = false;
    for c in line.chars() {
        match c {
            '<' => {
                depth += 1;
                tags = true;
            }
            '>' if depth > 0 => depth -= 1,
            c if depth == 0 && !c.is_whitespace() => return false,
            _ => {}
        }
    }
    tags || line.trim().is_empty()
}

/// `true` when the line opens or closes a fenced code block (backticks or tildes).
fn toggle_fence(line: &str, fence: &mut Option<(char, usize)>) -> bool {
    let t = line.trim_start();
    let Some(c) = t.chars().next().filter(|c| *c == '`' || *c == '~') else {
        return false;
    };
    let n = t.chars().take_while(|x| *x == c).count();
    if n < 3 {
        return false;
    }
    match *fence {
        None => {
            *fence = Some((c, n));
            true
        }
        Some((fc, fnum)) if fc == c && n >= fnum && t[n..].trim().is_empty() => {
            *fence = None;
            true
        }
        Some(_) => false,
    }
}

fn atx_level(line: &str) -> Option<usize> {
    let t = line.trim_start();
    if line.len() - t.len() > 3 {
        return None;
    }
    let n = t.chars().take_while(|c| *c == '#').count();
    ((1..=6).contains(&n) && (t.len() == n || t[n..].starts_with([' ', '\t']))).then_some(n)
}

fn is_setext(line: Option<&str>, c: char) -> bool {
    line.is_some_and(|l| {
        let t = l.trim();
        t.len() >= 2 && t.chars().all(|x| x == c)
    })
}

/// The text of an H1 (ATX or setext).
fn h1(line: &str, next: Option<&str>) -> Option<String> {
    if atx_level(line) == Some(1) {
        let text = line.trim_start()[1..].trim().trim_end_matches('#').trim();
        return (!text.is_empty()).then(|| text.to_owned());
    }
    (!line.trim().is_empty() && atx_level(line).is_none() && is_setext(next, '='))
        .then(|| line.trim().to_owned())
}

/// Inline Markdown → plain text for a title (links keep their text, marks go).
fn plain(text: &str) -> String {
    let rewritten = rewrite_inline(text);
    let mut out = String::new();
    let mut chars = rewritten.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '*' | '_' | '`' => {}
            '[' => {
                // `[text](url)` was already reduced to text for relative links; drop
                // the URL part of the remaining (external) ones.
                let mut inner = String::new();
                for d in chars.by_ref() {
                    if d == ']' {
                        break;
                    }
                    inner.push(d);
                }
                if chars.peek() == Some(&'(') {
                    for d in chars.by_ref() {
                        if d == ')' {
                            break;
                        }
                    }
                }
                out.push_str(&inner);
            }
            c => out.push(c),
        }
    }
    let out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    out.trim_matches(|c: char| c == '<' || c == '>').to_owned()
}

/// Drop images (and links that only wrap an image, i.e. badges) and reduce relative
/// links to their text. External `http(s)`/`mailto` links are kept.
fn rewrite_inline(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut code = false;
    while i < line.len() {
        let c = bytes[i];
        if c == b'`' {
            code = !code;
            out.push('`');
            i += 1;
            continue;
        }
        if !code
            && c == b'<'
            && line
                .get(i..i + 4)
                .is_some_and(|t| t.eq_ignore_ascii_case("<img"))
        {
            // An HTML image (centered logos): dropped like Markdown images.
            i = line[i..].find('>').map_or(line.len(), |e| i + e + 1);
            continue;
        }
        if !code {
            let image = c == b'!' && bytes.get(i + 1) == Some(&b'[');
            let start = if image { i + 1 } else { i };
            if (image || c == b'[')
                && let Some((text, url, end)) = link_at(line, start)
            {
                if image {
                    // Images (badges, screenshots) point at repository paths or remote
                    // hosts; a Bundle must not fetch either (NFR-9).
                    i = end;
                    continue;
                }
                let inner = rewrite_inline(text);
                if inner.trim().is_empty() {
                    // A badge: a link around an image only.
                } else if is_external(url) {
                    let target = &line[start + 1 + text.len() + 1..end];
                    out.push('[');
                    out.push_str(&inner);
                    out.push(']');
                    out.push_str(target);
                } else {
                    out.push_str(&inner);
                }
                i = end;
                continue;
            }
        }
        let ch = line[i..].chars().next().unwrap_or_default();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// `[text](url)` at `start` (which holds `[`): returns text, url and the end index.
fn link_at(line: &str, start: usize) -> Option<(&str, &str, usize)> {
    let rest = &line[start + 1..];
    let mut depth = 0usize;
    let mut close = None;
    for (j, ch) in rest.char_indices() {
        match ch {
            '[' => depth += 1,
            ']' if depth == 0 => {
                close = Some(j);
                break;
            }
            ']' => depth -= 1,
            _ => {}
        }
    }
    let close = close?;
    let after = &rest[close + 1..];
    let inner = after.strip_prefix('(')?;
    let mut depth = 0usize;
    let end = inner.char_indices().find_map(|(j, ch)| match ch {
        '(' => {
            depth += 1;
            None
        }
        ')' if depth == 0 => Some(j),
        ')' => {
            depth -= 1;
            None
        }
        _ => None,
    })?;
    let url = inner[..end].split_whitespace().next().unwrap_or_default();
    let total = start + 1 + close + 1 + 1 + end + 1;
    Some((&rest[..close], url, total))
}

fn is_external(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn h1_becomes_the_title_and_paths_are_neutralised() {
        let s = seed(
            "<p align=\"center\"><img src=\"logo.png\" width=\"9\"></p>\n\
             # My *Solver*\r\n\
             [![CI](https://ci/badge.svg)](https://ci) ![logo](docs/logo.png)\n\
             \n\
             See [the guide](docs/guide.md) and [the site](https://example.org).\n\
             \n\
             ```sh\n\
             # not a heading\n\
             ![x](y.png)\n\
             ```\n\
             % percent\n\
             ## Usage\n",
        );
        assert_eq!(s.title.as_deref(), Some("My Solver"));
        assert_eq!(
            s.body,
            "See the guide and [the site](https://example.org).\n\n\
             ```sh\n# not a heading\n![x](y.png)\n```\n\\% percent\n## Usage\n"
        );
    }

    #[test]
    fn more_h1s_shift_every_heading_down() {
        let s = seed("Title\n=====\n\nIntro\n\n# Install\n## Linux\nSetext\n------\n");
        assert_eq!(s.title.as_deref(), Some("Title"));
        assert_eq!(s.body, "Intro\n\n## Install\n### Linux\n### Setext\n");

        let none = seed("just text\n");
        assert_eq!(none.title, None);
        assert_eq!(none.body, "just text\n");
    }
}
