//! Anchor resolution chain (§7.4) and the lazy body-hash index (§7.6).
//!
//! Symbol anchors: **S1** the symbol path in the target file → **S1b** the last
//! acknowledged location in `scop.lock` (`file` + `path`, written by `--ack`) →
//! **S2** a unique same-name definition in the same file → **S3** the baseline's
//! `body_hash` repository-wide (same language) → **S4** Broken, with the last-known
//! region as a stale slice when it still fits the file.
//!
//! Region anchors (S4): compare the normalised `region_hash`; if it differs, slide a
//! window of the same height over the file looking for the baseline's hash.

use super::{EngineRenderCtx, Pick, broken_anchor, fresh_anchor, target_string};
use crate::Relocation;
use rayon::prelude::*;
use scopic_drift::{
    AnchorKind, Baseline, LockAnchor, NORMALIZER_VERSION, compare_with_baseline, find_region,
    region_hash,
};
use scopic_ir::{
    AnchorIR, AnchorTargetIR, CodeSliceIR, DiagnosticIR, DriftStateIR, HlLineIR, RelPath,
    SeverityIR, SourceSpanIR, SpanOriginIR, SymbolLocIR,
};
use scopic_myst::Span;
use scopic_plugin_api::{
    AnchorOpts, Extractor, FileSymbols, NormalizeOpts, SourceFile, SymbolRecord,
};
use scopic_source::{FileFilter, hash128};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Files larger than this are skipped by the repository-wide search (`SCOP-A507`).
const MAX_INDEXED_FILE: usize = 2 * 1024 * 1024;
/// A NUL byte in this prefix marks a binary file.
const BINARY_SNIFF: usize = 8 * 1024;
/// `:context:` upper bound (§6.5.2).
const MAX_ANCHOR_CONTEXT: u32 = 10;

/// One definition in the body-hash index.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct IndexedSymbol {
    file: RelPath,
    lines: (u32, u32),
    qualified: String,
}

/// Memoised for one compile: built per language on the first anchor that reaches S3.
#[derive(Default)]
pub(super) struct DriftIndex {
    files: Option<Vec<RelPath>>,
    by_lang: BTreeMap<String, BTreeMap<String, Vec<IndexedSymbol>>>,
}

/// A symbol located in a parsed file.
struct Located {
    src: SourceFile,
    rec: SymbolRecord,
}

/// The anchor being resolved.
#[derive(Clone, Copy)]
struct AnchorId<'x> {
    key: &'x str,
    name: &'x str,
    target: &'x AnchorTargetIR,
}

/// Per-file index results: `(body_hash, hit)` pairs, or why the file was skipped.
type IndexResult = Result<Vec<(String, IndexedSymbol)>, (RelPath, &'static str)>;

/// How a symbol anchor was resolved.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Via {
    /// S1 or S1b: compare with the baseline.
    Path,
    /// S2: same file, same name.
    SameFile,
    /// S3: same normalised body elsewhere.
    BodyHash,
}

impl EngineRenderCtx<'_> {
    pub(super) fn resolve_symbol_anchor(
        &mut self,
        target: &AnchorTargetIR,
        key: &str,
        name: &str,
        opts: &AnchorOpts,
        span: Span,
    ) -> AnchorIR {
        let AnchorTargetIR::Symbol { file, path } = target else {
            unreachable!("only symbol anchors resolve here");
        };
        let Some(ext) = self.anchor_extractor(file, opts) else {
            self.push_anchor_error(
                "SCOP-A506",
                format!("no symbol extractor registered for `{file}` (use a region anchor)"),
                span,
            );
            return broken_anchor(key.to_owned(), name, target.clone());
        };
        let base = self.baseline_for(key, target, AnchorKind::Symbol);

        let Ok(here) = self.parse_file(file, ext) else {
            self.push_anchor_error(
                "SCOP-A501",
                format!("failed to parse `{file}` for anchor `{name}`"),
                span,
            );
            return broken_anchor(key.to_owned(), name, target.clone());
        };
        let id = AnchorId { key, name, target };

        // S1
        if let Some((src, syms)) = &here {
            match self.pick_symbol(syms, ext, path, file, span) {
                Pick::Found(rec) => {
                    let found = Located {
                        src: src.clone(),
                        rec: rec.clone(),
                    };
                    return self.finish_symbol(&id, ext, &found, Via::Path, span);
                }
                Pick::Reported => return broken_anchor(key.to_owned(), name, target.clone()),
                Pick::NotFound => {}
            }
        }
        // S1b: the location recorded by the last `--ack`.
        if let Some(found) = base.as_ref().and_then(|b| self.at_acked_location(b, ext)) {
            return self.finish_symbol(&id, ext, &found, Via::Path, span);
        }
        // S2
        if let Some((src, syms)) = &here
            && let Some(rec) = same_name_definition(syms, ext, path)
        {
            let found = Located {
                src: src.clone(),
                rec: rec.clone(),
            };
            return self.finish_symbol(&id, ext, &found, Via::SameFile, span);
        }
        // S3
        if let Some(hash) = base.as_ref().and_then(|b| b.body_hash.clone()) {
            let matches = self.body_hash_matches(ext, &hash);
            if let [only] = matches.as_slice()
                && let Some(found) = self.locate(only, ext)
            {
                return self.finish_symbol(&id, ext, &found, Via::BodyHash, span);
            }
            if matches.len() > 1 {
                return self.ambiguous_body(key, name, target, &matches, span);
            }
        }
        // S4
        let message = if here.is_some() {
            format!("symbol `{path}` not found in `{file}`")
        } else {
            format!("target file `{file}` not found for anchor `{name}`")
        };
        self.push_anchor_error("SCOP-A501", message, span);
        let mut anchor = broken_anchor(key.to_owned(), name, target.clone());
        anchor.slice = base.as_ref().and_then(|b| self.stale_slice(b, ext));
        anchor
    }

    /// Build the anchor at `found` and settle its drift state.
    fn finish_symbol(
        &mut self,
        id: &AnchorId<'_>,
        ext: &dyn Extractor,
        found: &Located,
        via: Via,
        span: Span,
    ) -> AnchorIR {
        let AnchorId { key, name, target } = *id;
        let rec = &found.rec;
        let record = LockAnchor {
            key: key.to_owned(),
            target: target_string(target),
            kind: AnchorKind::Symbol,
            lang: Some(ext.id().to_owned()),
            file: found.src.path.clone(),
            path: Some(rec.qualified.clone()),
            body_hash: Some(rec.body_hash.clone()),
            normalizer: NORMALIZER_VERSION,
            lines: [rec.lines.0, rec.lines.1],
            region_hash: None,
            acked_rev: None,
        };
        let mut anchor = fresh_anchor(
            key.to_owned(),
            name,
            target.clone(),
            CodeSliceIR {
                file: found.src.path.clone(),
                lang: Some(ext.id().to_owned()),
                start_line: rec.lines.0,
                end_line: rec.lines.1,
                symbol_kind: Some(rec.kind),
                qualified_path: Some(rec.qualified.clone()),
                signature_lines: Some(
                    rec.signature_end_line
                        .saturating_sub(rec.lines.0)
                        .saturating_add(1),
                ),
                lines: slice_lines(
                    &self.highlight_file(ext, &found.src.content_hash, &found.src.bytes),
                    rec.lines.0,
                    rec.lines.1,
                ),
                emphasize: Vec::new(),
                stale: false,
            },
        );
        if via == Via::Path {
            self.apply_baseline(&mut anchor, record, span);
        } else {
            let to = SymbolLocIR {
                file: record.file.clone(),
                path: rec.qualified.clone(),
                start_line: rec.lines.0,
            };
            let base = self.baseline_for(key, target, AnchorKind::Symbol);
            let same_body = base.is_some_and(|b| b.body_hash == record.body_hash);
            self.relocated(&mut anchor, record, to, same_body, span);
        }
        anchor
    }

    /// Moved (same body as the baseline) or Changed, with `relocated_to`.
    fn relocated(
        &mut self,
        anchor: &mut AnchorIR,
        record: LockAnchor,
        to: SymbolLocIR,
        same_body: bool,
        span: Span,
    ) {
        anchor.drift.baselined = self
            .lock
            .is_some_and(|l| l.anchors.contains_key(&record.key));
        let at = if to.path.starts_with('L') {
            format!("{}:{}", to.file, to.path)
        } else {
            format!("{}#{} (line {})", to.file, to.path, to.start_line)
        };
        let help = Some(if same_body {
            "rewrite the anchor with `scopic check --fix-moved`, or keep it and accept the new location with `scopic check --ack <anchor-key>`"
        } else {
            "check the anchor, then accept the new location with `scopic check --ack <anchor-key>`"
        });
        let related = vec![target_span(&record)];
        if same_body {
            anchor.drift.state = DriftStateIR::Moved;
            let to_arg = if to.path.starts_with('L') {
                format!("{}:{}", to.file, to.path)
            } else {
                format!("{}#{}", to.file, to.path)
            };
            self.relocations.push(Relocation {
                key: record.key.clone(),
                port_file: self.source_path.clone(),
                line: span.line,
                from: record.target.clone(),
                to: to_arg,
            });
            self.push_anchor_diag(
                "SCOP-A503",
                SeverityIR::Info,
                format!(
                    "anchor `{}` moved: `{}` is now at {at}",
                    record.key, record.target
                ),
                span,
                help,
                related,
            );
        } else {
            anchor.drift.state = DriftStateIR::Changed;
            self.push_anchor_diag(
                "SCOP-A502",
                SeverityIR::Warning,
                format!(
                    "anchor `{}`: `{}` not found; the closest match at {at} has different code",
                    record.key, record.target
                ),
                span,
                help,
                related,
            );
        }
        anchor.drift.relocated_to = Some(to);
        self.observed.push(record);
    }

    /// S3 found the baseline body more than once → Broken + `SCOP-A508`.
    fn ambiguous_body(
        &mut self,
        key: &str,
        name: &str,
        target: &AnchorTargetIR,
        matches: &[IndexedSymbol],
        span: Span,
    ) -> AnchorIR {
        let mut anchor = broken_anchor(key.to_owned(), name, target.clone());
        anchor.drift.candidates = matches
            .iter()
            .map(|m| SymbolLocIR {
                file: m.file.clone(),
                path: m.qualified.clone(),
                start_line: m.lines.0,
            })
            .collect();
        let list: Vec<String> = matches
            .iter()
            .map(|m| format!("{}:{} {}", m.file, m.lines.0, m.qualified))
            .collect();
        let related = matches
            .iter()
            .map(|m| SourceSpanIR {
                file: m.file.clone(),
                origin: SpanOriginIR::Target,
                line: m.lines.0,
                col: 1,
                end_line: m.lines.1,
                end_col: 1,
            })
            .collect();
        self.push_anchor_diag(
            "SCOP-A508",
            SeverityIR::Error,
            format!(
                "anchor `{key}`: `{}` not found and its code now exists {} times: {}",
                target_string(target),
                matches.len(),
                list.join("; ")
            ),
            span,
            Some("point the anchor at one of the candidates"),
            related,
        );
        anchor
    }

    /// Compare a resolved anchor with `scop.lock` (§7.4): unbaselined → `SCOP-A504`
    /// (severity per `[drift].unbaselined`), different hash → Changed + `SCOP-A502`.
    pub(super) fn apply_baseline(&mut self, anchor: &mut AnchorIR, record: LockAnchor, span: Span) {
        let lock = self.lock;
        let base = lock.and_then(|l| l.anchors.get(&record.key));
        match compare_with_baseline(&record, base) {
            outcome @ (Baseline::Unbaselined | Baseline::Retargeted) => {
                self.unbaselined.push(record.key.clone());
                let severity = match self.config.drift.unbaselined.as_str() {
                    "ignore" => None,
                    "error" => Some(SeverityIR::Error),
                    _ => Some(SeverityIR::Warning),
                };
                let message = match (outcome, base) {
                    (Baseline::Retargeted, Some(b)) => format!(
                        "anchor `{}` has no baseline: its scop.lock entry records `{}`",
                        record.key, b.target
                    ),
                    _ => format!("anchor `{}` has no baseline in scop.lock", record.key),
                };
                if let Some(severity) = severity {
                    self.push_anchor_diag(
                        "SCOP-A504",
                        severity,
                        message,
                        span,
                        Some("run `scopic check --baseline` and commit scop.lock"),
                        Vec::new(),
                    );
                }
            }
            Baseline::Fresh => anchor.drift.baselined = true,
            Baseline::Changed => {
                anchor.drift.baselined = true;
                anchor.drift.state = DriftStateIR::Changed;
                let related = vec![target_span(&record)];
                self.push_anchor_diag(
                    "SCOP-A502",
                    SeverityIR::Warning,
                    format!(
                        "anchor `{}` changed since it was acknowledged (`{}`)",
                        record.key, record.target
                    ),
                    span,
                    Some(
                        "review the code and the prose, then run `scopic check --ack <anchor-key>`",
                    ),
                    related,
                );
            }
        }
        self.observed.push(record);
    }

    /// `FileSymbols` of a source file, memoised by content hash (§10.4).
    pub(super) fn file_symbols(
        &self,
        ext: &dyn Extractor,
        src: &SourceFile,
    ) -> Result<Arc<FileSymbols>, ()> {
        let opts = NormalizeOpts {
            ignore_comments: self.config.drift.ignore_comments,
        };
        let extract = || ext.extract(src, &opts);
        match self.cache {
            Some(c) => c.symbols(&src.content_hash, ext.id(), opts.ignore_comments, extract),
            None => extract().map(Arc::new),
        }
        .map_err(|_| ())
    }

    /// The whole file highlighted, memoised by content hash (§7.8, §10.4).
    fn highlight_file(&self, ext: &dyn Extractor, hash: &str, bytes: &[u8]) -> Arc<Vec<HlLineIR>> {
        let run = || ext.highlight_text(&String::from_utf8_lossy(bytes));
        match self.cache {
            Some(c) => c.highlight(hash, ext.id(), run),
            None => Arc::new(run()),
        }
    }

    /// The lock entry for `key` if it describes this anchor (same target and kind).
    fn baseline_for(
        &self,
        key: &str,
        target: &AnchorTargetIR,
        kind: AnchorKind,
    ) -> Option<LockAnchor> {
        let lock = self.lock?;
        let b = lock.anchors.get(key)?;
        (b.kind == kind && b.target == target_string(target)).then(|| b.clone())
    }

    /// `Ok(None)`: the file does not exist. `Err`: it exists but cannot be parsed.
    fn parse_file(
        &self,
        file: &RelPath,
        ext: &dyn Extractor,
    ) -> Result<Option<(SourceFile, Vec<SymbolRecord>)>, ()> {
        let Ok(bytes) = self.source.read(file) else {
            return Ok(None);
        };
        let src = SourceFile {
            path: file.clone(),
            content_hash: hash128(&bytes),
            bytes,
        };
        let syms = self.file_symbols(ext, &src)?;
        Ok(Some((src, syms.symbols.clone())))
    }

    /// S1b: `file` + `path` from the baseline, matched exactly.
    fn at_acked_location(&self, base: &LockAnchor, ext: &dyn Extractor) -> Option<Located> {
        let path = base.path.as_deref()?;
        let (src, syms) = self.parse_file(&base.file, ext).ok()??;
        let rec = syms.into_iter().find(|r| r.qualified == path)?;
        Some(Located { src, rec })
    }

    /// Re-read an index hit as a full record.
    fn locate(&self, hit: &IndexedSymbol, ext: &dyn Extractor) -> Option<Located> {
        let (src, syms) = self.parse_file(&hit.file, ext).ok()??;
        let rec = syms
            .into_iter()
            .find(|r| r.qualified == hit.qualified && r.lines == hit.lines)?;
        Some(Located { src, rec })
    }

    /// S3: definitions of this language whose normalised body hash is `hash`.
    fn body_hash_matches(&mut self, ext: &dyn Extractor, hash: &str) -> Vec<IndexedSymbol> {
        let index = self.drift_index;
        if !index.borrow().by_lang.contains_key(ext.id()) {
            let built = self.build_lang_index(ext);
            index
                .borrow_mut()
                .by_lang
                .insert(ext.id().to_owned(), built);
        }
        index.borrow().by_lang[ext.id()]
            .get(hash)
            .cloned()
            .unwrap_or_default()
    }

    /// Parse every `[sources]` file of `ext`'s language in parallel (§7.6).
    fn build_lang_index(&mut self, ext: &dyn Extractor) -> BTreeMap<String, Vec<IndexedSymbol>> {
        let index = self.drift_index;
        if index.borrow().files.is_none() {
            let sources = &self.config.sources;
            let filter = FileFilter {
                include: sources.include.clone(),
                exclude: sources.exclude.clone(),
                respect_gitignore: sources.respect_gitignore,
            };
            let files = self.source.list_files(&filter).unwrap_or_default();
            index.borrow_mut().files = Some(files);
        }
        let files: Vec<RelPath> = index
            .borrow()
            .files
            .iter()
            .flatten()
            .filter(|f| {
                self.registry
                    .extractor_for(f, &self.config.sources.languages)
                    .is_some_and(|e| e.id() == ext.id())
            })
            .cloned()
            .collect();

        let opts = NormalizeOpts {
            ignore_comments: self.config.drift.ignore_comments,
        };
        let source = self.source;
        let cache = self.cache;
        let results: Vec<IndexResult> = files
            .par_iter()
            .map(|file| {
                let bytes = source
                    .read(file)
                    .map_err(|_| (file.clone(), "unreadable"))?;
                if bytes.len() > MAX_INDEXED_FILE {
                    return Err((file.clone(), "larger than 2 MiB"));
                }
                if bytes.iter().take(BINARY_SNIFF).any(|&b| b == 0) {
                    return Err((file.clone(), "binary"));
                }
                let src = SourceFile {
                    path: file.clone(),
                    content_hash: hash128(&bytes),
                    bytes,
                };
                let extract = || ext.extract(&src, &opts);
                let syms = match cache {
                    Some(c) => {
                        c.symbols(&src.content_hash, ext.id(), opts.ignore_comments, extract)
                    }
                    None => extract().map(Arc::new),
                }
                .map_err(|_| (file.clone(), "unparsable"))?;
                Ok(syms
                    .symbols
                    .iter()
                    .filter(|r| r.is_definition)
                    .map(|r| {
                        let hit = IndexedSymbol {
                            file: file.clone(),
                            lines: r.lines,
                            qualified: r.qualified.clone(),
                        };
                        (r.body_hash.clone(), hit)
                    })
                    .collect())
            })
            .collect();

        let mut map: BTreeMap<String, Vec<IndexedSymbol>> = BTreeMap::new();
        for result in results {
            match result {
                Ok(hits) => {
                    for (hash, hit) in hits {
                        map.entry(hash).or_default().push(hit);
                    }
                }
                Err((file, why)) => self.diagnostics.push(DiagnosticIR {
                    code: "SCOP-A507".to_owned(),
                    severity: SeverityIR::Warning,
                    message: format!("`{file}` skipped by the drift search ({why})"),
                    port: Some(self.port_id.clone()),
                    block: None,
                    span: Some(SourceSpanIR {
                        file,
                        origin: SpanOriginIR::Target,
                        line: 1,
                        col: 1,
                        end_line: 1,
                        end_col: 1,
                    }),
                    help: None,
                    related: Vec::new(),
                }),
            }
        }
        for hits in map.values_mut() {
            hits.sort();
        }
        map
    }

    /// S4 for symbol anchors: the last-known lines, if the file still has them.
    fn stale_slice(&self, base: &LockAnchor, ext: &dyn Extractor) -> Option<CodeSliceIR> {
        let bytes = self.source.read(&base.file).ok()?;
        let text = String::from_utf8_lossy(&bytes);
        let total = u32::try_from(text.lines().count()).ok()?;
        let [start, end] = base.lines;
        if start == 0 || end < start || end > total {
            return None;
        }
        Some(CodeSliceIR {
            file: base.file.clone(),
            lang: Some(ext.id().to_owned()),
            start_line: start,
            end_line: end,
            symbol_kind: None,
            qualified_path: base.path.clone(),
            signature_lines: None,
            lines: slice_lines(
                &self.highlight_file(ext, &hash128(&bytes), &bytes),
                start,
                end,
            ),
            emphasize: Vec::new(),
            stale: true,
        })
    }

    /// File and region anchors (§6.5.2, §7.4 S4): whole file, or `L<start>-L<end>`
    /// plus `:context:` lines, highlighted through the file's (or `:lang:`) extractor.
    pub(super) fn resolve_lines_anchor(
        &mut self,
        target: &AnchorTargetIR,
        key: &str,
        name: &str,
        opts: &AnchorOpts,
        span: Span,
    ) -> AnchorIR {
        let (file, region) = match target {
            AnchorTargetIR::File { file } => (file, None),
            AnchorTargetIR::Region { file, start, end } => (file, Some((*start, *end))),
            AnchorTargetIR::Symbol { .. } => unreachable!("symbol anchors resolve elsewhere"),
        };
        let Ok(bytes) = self.source.read(file) else {
            self.push_anchor_error("SCOP-A501", format!("target file `{file}` not found"), span);
            return broken_anchor(key.to_owned(), name, target.clone());
        };
        let text = String::from_utf8_lossy(&bytes);
        let src_lines: Vec<&str> = text.lines().collect();
        let total = u32::try_from(src_lines.len()).unwrap_or(u32::MAX);
        let kind = if region.is_some() {
            AnchorKind::Region
        } else {
            AnchorKind::File
        };
        let (start, end) = match region {
            None => (1, total.max(1)),
            Some((start, end)) if start == 0 || end < start || end > total => {
                self.push_anchor_error(
                    "SCOP-A509",
                    format!(
                        "region `L{start}-L{end}` of anchor `{name}` is outside `{file}` ({total} lines)"
                    ),
                    span,
                );
                return broken_anchor(key.to_owned(), name, target.clone());
            }
            Some(r) => r,
        };
        let ext = self.anchor_extractor(file, opts);
        let lang = ext.map(|e| e.id().to_owned()).or_else(|| opts.lang.clone());
        let mut record = LockAnchor {
            key: key.to_owned(),
            target: target_string(target),
            kind,
            lang: lang.clone(),
            file: file.clone(),
            path: None,
            body_hash: None,
            normalizer: NORMALIZER_VERSION,
            lines: [start, end],
            region_hash: Some(window_hash(&src_lines, start, end)),
            acked_rev: None,
        };

        let moved = self.slide_region(key, target, &src_lines, start, &mut record);

        let [show_start, show_end] = record.lines;
        let context = if region.is_some() {
            opts.context.min(MAX_ANCHOR_CONTEXT)
        } else {
            0
        };
        let view_start = show_start.saturating_sub(context).max(1);
        let view_end = show_end.saturating_add(context).min(total);
        let all = match ext {
            Some(ext) => self.highlight_file(ext, &hash128(&bytes), &bytes),
            None => Arc::new(scopic_plugin_api::plain_lines(&text)),
        };
        let mut anchor = fresh_anchor(
            key.to_owned(),
            name,
            target.clone(),
            CodeSliceIR {
                file: file.clone(),
                lang,
                start_line: view_start,
                end_line: view_end,
                symbol_kind: None,
                qualified_path: None,
                signature_lines: None,
                lines: slice_lines(&all, view_start, view_end),
                emphasize: Vec::new(),
                stale: false,
            },
        );
        match moved {
            Some(at) => {
                let to = SymbolLocIR {
                    file: file.clone(),
                    path: format!("L{at}-L{}", record.lines[1]),
                    start_line: at,
                };
                self.relocated(&mut anchor, record, to, true, span);
            }
            None => self.apply_baseline(&mut anchor, record, span),
        }
        anchor
    }
}

impl EngineRenderCtx<'_> {
    /// S4 sliding window: when the region's hash differs from the baseline, look for
    /// the baseline's code at another position. Updates `record` to the position
    /// found; returns it when this is a new move (not an acknowledged relocation).
    fn slide_region(
        &self,
        key: &str,
        target: &AnchorTargetIR,
        src_lines: &[&str],
        start: u32,
        record: &mut LockAnchor,
    ) -> Option<u32> {
        let base = self.baseline_for(key, target, AnchorKind::Region)?;
        let want = base.region_hash.as_deref()?;
        if record.region_hash.as_deref() == Some(want) {
            return None;
        }
        let height = base.lines[1]
            .saturating_sub(base.lines[0])
            .saturating_add(1);
        let hits = find_region(src_lines, height, want);
        let (at, is_move) = if hits.contains(&base.lines[0]) {
            (base.lines[0], false)
        } else {
            let nearest = hits.iter().min_by_key(|h| (h.abs_diff(start), **h))?;
            (*nearest, true)
        };
        record.lines = [at, at + height - 1];
        record.region_hash.clone_from(&base.region_hash);
        is_move.then_some(at)
    }
}

/// S2: the unique definition whose unqualified name equals the anchor's last segment.
fn same_name_definition<'s>(
    syms: &'s [SymbolRecord],
    ext: &dyn Extractor,
    path: &str,
) -> Option<&'s SymbolRecord> {
    let (base, _) = scopic_plugin_api::split_ordinal(path);
    let segments = ext.split_path(base);
    let last = segments.last()?;
    let same = |n: &str| {
        if ext.case_sensitive() {
            n == *last
        } else {
            n.eq_ignore_ascii_case(last)
        }
    };
    let mut hits = syms.iter().filter(|r| r.is_definition && same(&r.name));
    let first = hits.next()?;
    hits.next().is_none().then_some(first)
}

fn window_hash(lines: &[&str], start: u32, end: u32) -> String {
    let from = start.saturating_sub(1) as usize;
    let to = (end as usize).min(lines.len());
    region_hash(&lines.get(from..to).unwrap_or_default().join("\n"))
}

fn slice_lines(all: &[HlLineIR], start: u32, end: u32) -> Vec<HlLineIR> {
    all.iter()
        .skip(start.saturating_sub(1) as usize)
        .take(end.saturating_sub(start) as usize + 1)
        .cloned()
        .collect()
}

fn target_span(record: &LockAnchor) -> SourceSpanIR {
    SourceSpanIR {
        file: record.file.clone(),
        origin: SpanOriginIR::Target,
        line: record.lines[0],
        col: 1,
        end_line: record.lines[1],
        end_col: 1,
    }
}
