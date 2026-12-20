//! Incremental cache (§10.4, ADR-0002): memoisation only.
//!
//! Every entry is keyed by the **content hash** of its input (plus the parser,
//! extractor or option that shapes the result), so a hit returns exactly what a
//! cold compile would compute: incremental ≡ cold by construction, and checked by
//! the property test. Entries not used by the latest compile are dropped at its end,
//! so the cache tracks the working tree instead of growing with every edit.
//!
//! What is cached: Port ASTs, `FileSymbols`, whole-file highlighting. Per-Port
//! fingerprints that skip whole Port compiles are a later step (they need the full
//! dependency set of §10.4 to stay exact).

use scopic_ir::HlLineIR;
use scopic_myst::PortAst;
use scopic_plugin_api::FileSymbols;
use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::sync::{Arc, Mutex};

/// `(content hash, map-relative path)` — spans carry the path.
type AstKey = (String, String);
/// `(content hash, extractor id, ignore_comments)`.
type SymbolsKey = (String, String, bool);
/// `(content hash, extractor id)`.
type HighlightKey = (String, String);

/// Hit/miss counters (tests, `--verbose` timing).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheStats {
    pub hits: u64,
    pub misses: u64,
}

/// Reused across compiles of one `serve` session; `Sync`, so rayon workers share it.
#[derive(Default)]
pub struct CompileCache {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    asts: Table<AstKey, Arc<PortAst>>,
    symbols: Table<SymbolsKey, Arc<FileSymbols>>,
    highlights: Table<HighlightKey, Arc<Vec<HlLineIR>>>,
    stats: CacheStats,
}

/// A map that remembers which keys the current compile used.
struct Table<K, V> {
    map: HashMap<K, V>,
    used: HashSet<K>,
}

impl<K, V> Default for Table<K, V> {
    fn default() -> Self {
        Self {
            map: HashMap::new(),
            used: HashSet::new(),
        }
    }
}

impl<K: Hash + Eq + Clone, V: Clone> Table<K, V> {
    fn get(&mut self, key: &K) -> Option<V> {
        let hit = self.map.get(key).cloned();
        if hit.is_some() {
            self.used.insert(key.clone());
        }
        hit
    }

    fn put(&mut self, key: K, value: V) {
        self.used.insert(key.clone());
        self.map.insert(key, value);
    }

    fn retain_used(&mut self) {
        let used = std::mem::take(&mut self.used);
        self.map.retain(|k, _| used.contains(k));
    }
}

impl CompileCache {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Counters since creation.
    #[must_use]
    pub fn stats(&self) -> CacheStats {
        self.lock().stats
    }

    /// Number of cached entries (ASTs, symbol tables, highlighted files).
    #[must_use]
    pub fn len(&self) -> (usize, usize, usize) {
        let inner = self.lock();
        (
            inner.asts.map.len(),
            inner.symbols.map.len(),
            inner.highlights.map.len(),
        )
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == (0, 0, 0)
    }

    pub(crate) fn ast(&self, hash: &str, path: &str, parse: impl FnOnce() -> PortAst) -> PortAst {
        let key = (hash.to_owned(), path.to_owned());
        if let Some(hit) = self.hit(|i| i.asts.get(&key)) {
            return (*hit).clone();
        }
        let ast = parse();
        self.lock().asts.put(key, Arc::new(ast.clone()));
        ast
    }

    pub(crate) fn symbols<E>(
        &self,
        hash: &str,
        extractor: &str,
        ignore_comments: bool,
        extract: impl FnOnce() -> Result<FileSymbols, E>,
    ) -> Result<Arc<FileSymbols>, E> {
        let key = (hash.to_owned(), extractor.to_owned(), ignore_comments);
        if let Some(hit) = self.hit(|i| i.symbols.get(&key)) {
            return Ok(hit);
        }
        let syms = Arc::new(extract()?);
        self.lock().symbols.put(key, Arc::clone(&syms));
        Ok(syms)
    }

    pub(crate) fn highlight(
        &self,
        hash: &str,
        extractor: &str,
        run: impl FnOnce() -> Vec<HlLineIR>,
    ) -> Arc<Vec<HlLineIR>> {
        let key = (hash.to_owned(), extractor.to_owned());
        if let Some(hit) = self.hit(|i| i.highlights.get(&key)) {
            return hit;
        }
        let lines = Arc::new(run());
        self.lock().highlights.put(key, Arc::clone(&lines));
        lines
    }

    /// Drop entries the finished compile did not use.
    pub(crate) fn end_compile(&self) {
        let mut inner = self.lock();
        inner.asts.retain_used();
        inner.symbols.retain_used();
        inner.highlights.retain_used();
    }

    fn hit<V>(&self, get: impl FnOnce(&mut Inner) -> Option<V>) -> Option<V> {
        let mut inner = self.lock();
        let found = get(&mut inner);
        if found.is_some() {
            inner.stats.hits += 1;
        } else {
            inner.stats.misses += 1;
        }
        found
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        match self.inner.lock() {
            Ok(g) => g,
            Err(poisoned) => poisoned.into_inner(),
        }
    }
}
