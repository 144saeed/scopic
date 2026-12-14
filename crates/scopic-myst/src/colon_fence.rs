/// Preprocesses MyST colon-fences (`:::{name} ... :::`) into backtick fences and strips
/// `%` line comments outside code/math fences, preserving an exact 1-based original line map.
#[derive(Debug)]
pub struct PreprocessedSource {
    pub text: String,
    /// Maps 0-based preprocessed line index -> 1-based original line number.
    pub line_map: Vec<u32>,
}

#[must_use]
pub fn preprocess_myst(normalized: &str) -> PreprocessedSource {
    let raw_lines: Vec<&str> = normalized.split('\n').collect();
    let mut out_lines = Vec::with_capacity(raw_lines.len());
    let mut line_map = Vec::with_capacity(raw_lines.len());

    let mut in_backtick_fence: Option<usize> = None;
    let mut colon_stack: Vec<usize> = Vec::new();
    let mut in_dollar_block = false;

    for (idx, &line) in raw_lines.iter().enumerate() {
        let orig_line = u32::try_from(idx + 1).unwrap_or(u32::MAX);
        let trimmed_start = line.trim_start();
        let indent_len = line.len() - trimmed_start.len();
        let indent = &line[..indent_len];

        // 1. Inside an existing backtick fence: emit verbatim until closing fence
        if let Some(fence_len) = in_backtick_fence {
            let ticks = count_leading_char(trimmed_start, '`');
            if ticks >= fence_len && trimmed_start[ticks..].trim().is_empty() {
                in_backtick_fence = None;
            }
            out_lines.push(line.to_owned());
            line_map.push(orig_line);
            continue;
        }

        // 2. Opening a backtick fence
        let ticks = count_leading_char(trimmed_start, '`');
        if ticks >= 3 {
            let info = &trimmed_start[ticks..];
            if !info.contains('`') {
                in_backtick_fence = Some(ticks);
                out_lines.push(line.to_owned());
                line_map.push(orig_line);
                continue;
            }
        }

        // 3. Track $$ display math fences
        if trimmed_start == "$$"
            || (trimmed_start.starts_with("$$") && !trimmed_start[2..].contains("$$"))
        {
            in_dollar_block = !in_dollar_block;
            out_lines.push(line.to_owned());
            line_map.push(orig_line);
            continue;
        }

        // 4. Strip MyST line comments (`% ...`) outside fences and math blocks
        if !in_dollar_block && trimmed_start.starts_with('%') {
            continue;
        }

        // 5. Handle MyST colon fences (`:::{directive} ...` and closing `:::`)
        let colons = count_leading_char(trimmed_start, ':');
        if colons >= 3 {
            let after_colons = &trimmed_start[colons..];
            if after_colons.trim().is_empty() {
                if let Some(tick_len) = colon_stack.pop() {
                    let closing = format!("{indent}{}", "`".repeat(tick_len));
                    out_lines.push(closing);
                    line_map.push(orig_line);
                    continue;
                }
            } else if after_colons.trim_start().starts_with('{') {
                // Choose a backtick fence length guaranteed not to collide with nested fences
                let tick_len = 4 + colon_stack.len() * 2;
                colon_stack.push(tick_len);
                let opening = format!("{indent}{}{after_colons}", "`".repeat(tick_len));
                out_lines.push(opening);
                line_map.push(orig_line);
                continue;
            }
        }

        out_lines.push(line.to_owned());
        line_map.push(orig_line);
    }

    PreprocessedSource {
        text: out_lines.join("\n"),
        line_map,
    }
}

fn count_leading_char(s: &str, ch: char) -> usize {
    s.chars().take_while(|&c| c == ch).count()
}
