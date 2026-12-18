use crate::extractor::Extractor;
use crate::renderer::{Renderer, RoleRenderer};
use scopic_ir::{Hash128, RelPath};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

/// Composition-root registry holding all active extractors and renderers (§8.4, AP-5).
#[derive(Default)]
pub struct Registry {
    extractors: Vec<Arc<dyn Extractor>>,
    by_extension: BTreeMap<String, usize>,
    by_lang_name: BTreeMap<String, usize>,
    renderers: BTreeMap<&'static str, Arc<dyn Renderer>>,
    roles: BTreeMap<&'static str, Arc<dyn RoleRenderer>>,
}

impl Registry {
    #[must_use]
    pub fn builder() -> RegistryBuilder {
        RegistryBuilder::default()
    }

    #[must_use]
    pub fn extractor_for(
        &self,
        path: &RelPath,
        overrides: &BTreeMap<String, String>,
    ) -> Option<&dyn Extractor> {
        let ext = Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)?;

        if let Some(lang_override) = overrides.get(&ext)
            && let Some(&idx) = self.by_lang_name.get(&lang_override.to_ascii_lowercase())
        {
            return Some(self.extractors[idx].as_ref());
        }

        self.by_extension
            .get(&ext)
            .map(|&idx| self.extractors[idx].as_ref())
    }

    /// Extractor for a fenced-code / `:lang:` language name: a registered language name
    /// (`rust`, `cpp`) or a file extension (`rs`, `py`), case-insensitive.
    #[must_use]
    pub fn extractor_for_lang(&self, lang: &str) -> Option<&dyn Extractor> {
        let key = lang.trim().to_ascii_lowercase();
        self.by_lang_name
            .get(&key)
            .or_else(|| self.by_extension.get(&key))
            .map(|&idx| self.extractors[idx].as_ref())
    }

    #[must_use]
    pub fn renderer(&self, name: &str) -> Option<&dyn Renderer> {
        self.renderers.get(name).map(AsRef::as_ref)
    }

    #[must_use]
    pub fn role(&self, name: &str) -> Option<&dyn RoleRenderer> {
        self.roles.get(name).map(AsRef::as_ref)
    }

    #[must_use]
    pub fn fingerprint(&self) -> Hash128 {
        let mut hasher = blake3::Hasher::new();
        for ext in &self.extractors {
            hasher.update(b"ext:");
            hasher.update(ext.id().as_bytes());
            hasher.update(&ext.version().to_le_bytes());
        }
        for (name, ren) in &self.renderers {
            hasher.update(b"ren:");
            hasher.update(name.as_bytes());
            hasher.update(&ren.version().to_le_bytes());
        }
        for name in self.roles.keys() {
            hasher.update(b"role:");
            hasher.update(name.as_bytes());
        }
        let hex = hasher.finalize().to_hex();
        hex.as_str()[..32].to_owned()
    }
}

#[derive(Default)]
pub struct RegistryBuilder {
    reg: Registry,
}

impl RegistryBuilder {
    /// Register an [`Extractor`].
    ///
    /// # Panics
    /// Panics if an extractor with the same id is registered twice.
    pub fn register_extractor<E: Extractor>(&mut self, extractor: E) -> &mut Self {
        let id = extractor.id();
        assert!(
            !self.reg.extractors.iter().any(|e| e.id() == id),
            "duplicate extractor registered: {id}"
        );
        let idx = self.reg.extractors.len();
        for spec in extractor.languages() {
            self.reg
                .by_lang_name
                .insert(spec.name.to_ascii_lowercase(), idx);
            for &ext in spec.extensions {
                let clean = ext.trim_start_matches('.').to_ascii_lowercase();
                self.reg.by_extension.insert(clean, idx);
            }
        }
        self.reg.extractors.push(Arc::new(extractor));
        self
    }

    /// Register a directive [`Renderer`].
    ///
    /// # Panics
    /// Panics if a renderer with the same name is registered twice.
    pub fn register_renderer<R: Renderer>(&mut self, renderer: R) -> &mut Self {
        let name = renderer.name();
        let prev = self.reg.renderers.insert(name, Arc::new(renderer));
        assert!(prev.is_none(), "duplicate renderer registered: {name}");
        self
    }

    /// Register an inline [`RoleRenderer`].
    ///
    /// # Panics
    /// Panics if a role with the same name is registered twice.
    pub fn register_role<R: RoleRenderer>(&mut self, role: R) -> &mut Self {
        let name = role.name();
        let prev = self.reg.roles.insert(name, Arc::new(role));
        assert!(prev.is_none(), "duplicate role registered: {name}");
        self
    }

    #[must_use]
    pub fn build(self) -> Registry {
        self.reg
    }
}
