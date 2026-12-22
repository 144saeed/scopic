//! `scopic-shell` — Embedded compiled Web Shell assets (L0, AP-3).
//!
//! Vendored runtimes are pinned in `runtimes/runtimes.toml` (§2.4).

use std::sync::OnceLock;

/// Minified JavaScript bundle compiled from `web/src/main.ts`.
pub const SHELL_JS: &str = include_str!("../dist/app.js");

/// Minified CSS stylesheet compiled from `web/src/styles/main.css`.
pub const SHELL_CSS: &str = include_str!("../dist/app.css");

/// Vendored minified `KaTeX` JavaScript runtime for offline math rendering.
pub const KATEX_JS: &str = include_str!("../runtimes/katex/katex.min.js");

/// Vendored minified `KaTeX` CSS stylesheet (upstream, references `fonts/*.woff2|woff|ttf`).
pub const KATEX_CSS: &str = include_str!("../runtimes/katex/katex.min.css");

/// `KaTeX` licence text, shipped with every Bundle that embeds the runtime.
pub const KATEX_LICENSE: &str = include_str!("../runtimes/katex/LICENSE");

/// Pinned `KaTeX` version (must match `runtimes/runtimes.toml`).
pub const KATEX_VERSION: &str = "0.19.1";

/// `KaTeX` `woff2` fonts as `(file name, bytes)`, sorted by name. Only `woff2` is shipped (§11.5).
pub static KATEX_FONTS: &[(&str, &[u8])] = &[
    (
        "KaTeX_AMS-Regular.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_AMS-Regular.woff2"),
    ),
    (
        "KaTeX_Caligraphic-Bold.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_Caligraphic-Bold.woff2"),
    ),
    (
        "KaTeX_Caligraphic-Regular.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_Caligraphic-Regular.woff2"),
    ),
    (
        "KaTeX_Fraktur-Bold.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_Fraktur-Bold.woff2"),
    ),
    (
        "KaTeX_Fraktur-Regular.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_Fraktur-Regular.woff2"),
    ),
    (
        "KaTeX_Main-Bold.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_Main-Bold.woff2"),
    ),
    (
        "KaTeX_Main-BoldItalic.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_Main-BoldItalic.woff2"),
    ),
    (
        "KaTeX_Main-Italic.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_Main-Italic.woff2"),
    ),
    (
        "KaTeX_Main-Regular.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_Main-Regular.woff2"),
    ),
    (
        "KaTeX_Math-BoldItalic.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_Math-BoldItalic.woff2"),
    ),
    (
        "KaTeX_Math-Italic.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_Math-Italic.woff2"),
    ),
    (
        "KaTeX_SansSerif-Bold.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_SansSerif-Bold.woff2"),
    ),
    (
        "KaTeX_SansSerif-Italic.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_SansSerif-Italic.woff2"),
    ),
    (
        "KaTeX_SansSerif-Regular.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_SansSerif-Regular.woff2"),
    ),
    (
        "KaTeX_Script-Regular.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_Script-Regular.woff2"),
    ),
    (
        "KaTeX_Size1-Regular.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_Size1-Regular.woff2"),
    ),
    (
        "KaTeX_Size2-Regular.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_Size2-Regular.woff2"),
    ),
    (
        "KaTeX_Size3-Regular.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_Size3-Regular.woff2"),
    ),
    (
        "KaTeX_Size4-Regular.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_Size4-Regular.woff2"),
    ),
    (
        "KaTeX_Typewriter-Regular.woff2",
        include_bytes!("../runtimes/katex/fonts/KaTeX_Typewriter-Regular.woff2"),
    ),
];

/// Pinned Mermaid version (must match `runtimes/runtimes.toml`).
pub const MERMAID_VERSION: &str = "13.0.0";

/// A script-only runtime: one minified file that defines a global, loaded lazily by the
/// shell from an inert `<script type="text/plain" id="scopic-rt-{name}">` holder (§11.4).
#[derive(Debug, Clone, Copy)]
pub struct JsRuntime {
    pub kind: RuntimeKindName,
    /// File stem and holder id suffix: `rt/{name}.js`, `#scopic-rt-{name}`.
    pub name: &'static str,
    /// The script, DEFLATE-compressed at build time (`build.rs`; §16.1 size target).
    js_z: &'static [u8],
    js_cache: &'static OnceLock<String>,
    pub version: &'static str,
    /// Display name, SPDX id and licence text for `THIRD_PARTY_LICENSES.txt`.
    pub title: &'static str,
    pub spdx: &'static str,
    pub license: &'static str,
}

/// `RuntimeKindIR` as a plain name, so this L0 crate stays free of `scopic-ir`.
/// Matches the IR's kebab-case serialisation (`mermaid`, `plotly-basic`, …).
pub type RuntimeKindName = &'static str;

/// Pinned Plotly version, shared by the three partial bundles.
pub const PLOTLY_VERSION: &str = "4.3.1";

/// Pinned Vega version (the runtime also carries Vega-Lite, vega-embed and
/// vega-interpreter; see `runtimes.toml`).
pub const VEGA_VERSION: &str = "6.4.3";

/// Trace types of `plotly-basic` (from the package README; §11.6).
pub const PLOTLY_BASIC_TRACES: &[&str] = &["bar", "pie", "scatter"];

/// Trace types of `plotly-cartesian` (a superset of basic; from the package README).
pub const PLOTLY_CARTESIAN_TRACES: &[&str] = &[
    "bar",
    "box",
    "contour",
    "heatmap",
    "histogram",
    "histogram2d",
    "histogram2dcontour",
    "image",
    "pie",
    "scatter",
    "scatterternary",
    "violin",
];

const PLOTLY_LICENSE: &str = include_str!("../runtimes/plotly/LICENSE");

macro_rules! compressed {
    ($name:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".js.z"))
    };
}

static MERMAID_JS: OnceLock<String> = OnceLock::new();
static PLOTLY_BASIC_JS: OnceLock<String> = OnceLock::new();
static PLOTLY_CARTESIAN_JS: OnceLock<String> = OnceLock::new();
static PLOTLY_FULL_JS: OnceLock<String> = OnceLock::new();
static VEGA_JS: OnceLock<String> = OnceLock::new();

/// Script-only runtimes, sorted by `name` (KaTeX, with CSS and fonts, is separate).
pub static JS_RUNTIMES: &[JsRuntime] = &[
    JsRuntime {
        kind: "mermaid",
        name: "mermaid",
        js_z: compressed!("mermaid"),
        js_cache: &MERMAID_JS,
        version: MERMAID_VERSION,
        title: "Mermaid",
        spdx: "MIT",
        license: include_str!("../runtimes/mermaid/LICENSE"),
    },
    JsRuntime {
        kind: "plotly-basic",
        name: "plotly-basic",
        js_z: compressed!("plotly-basic"),
        js_cache: &PLOTLY_BASIC_JS,
        version: PLOTLY_VERSION,
        title: "Plotly.js (basic)",
        spdx: "MIT",
        license: PLOTLY_LICENSE,
    },
    JsRuntime {
        kind: "plotly-cartesian",
        name: "plotly-cartesian",
        js_z: compressed!("plotly-cartesian"),
        js_cache: &PLOTLY_CARTESIAN_JS,
        version: PLOTLY_VERSION,
        title: "Plotly.js (cartesian)",
        spdx: "MIT",
        license: PLOTLY_LICENSE,
    },
    JsRuntime {
        kind: "plotly-full",
        name: "plotly-full",
        js_z: compressed!("plotly-full"),
        js_cache: &PLOTLY_FULL_JS,
        version: PLOTLY_VERSION,
        title: "Plotly.js",
        spdx: "MIT",
        license: PLOTLY_LICENSE,
    },
    JsRuntime {
        kind: "vega",
        name: "vega",
        // One script, in dependency order (joined in build.rs with `\n;\n`).
        js_z: compressed!("vega"),
        js_cache: &VEGA_JS,
        version: VEGA_VERSION,
        title: "Vega 6.4.3, Vega-Lite 6.5.0, vega-embed 8.0.0, vega-interpreter 2.3.3",
        spdx: "BSD-3-Clause",
        license: concat!(
            "-- vega --\n",
            include_str!("../runtimes/vega/LICENSE-vega"),
            "\n-- vega-lite --\n",
            include_str!("../runtimes/vega/LICENSE-vega-lite"),
            "\n-- vega-embed --\n",
            include_str!("../runtimes/vega/LICENSE-vega-embed"),
            "\n-- vega-interpreter --\n",
            include_str!("../runtimes/vega/LICENSE-vega-interpreter")
        ),
    },
];

impl JsRuntime {
    /// The script, inflated once on first use.
    ///
    /// # Panics
    /// Only if the build-time compressed copy is corrupt (a broken build).
    #[must_use]
    pub fn js(&self) -> &'static str {
        self.js_cache.get_or_init(|| {
            let bytes = miniz_oxide::inflate::decompress_to_vec(self.js_z)
                .expect("runtime compressed by build.rs");
            String::from_utf8(bytes).expect("runtime is UTF-8")
        })
    }
}

/// The script-only runtime for an IR runtime kind name, if it is one.
#[must_use]
pub fn js_runtime(kind: &str) -> Option<&'static JsRuntime> {
    JS_RUNTIMES.iter().find(|r| r.kind == kind)
}

/// `KaTeX` CSS rewritten to reference only the `woff2` fonts, each at `font_url(file_name)`.
///
/// Upstream lists `woff2`, `woff` and `ttf` sources per `@font-face`; only `woff2` is
/// embedded, so the other two are dropped and every remaining URL is replaced. Pure string
/// rewriting, so the output is deterministic (NFR-8).
#[must_use]
pub fn katex_css_with_font_urls(font_url: impl Fn(&str) -> String) -> String {
    let mut css = KATEX_CSS.to_owned();
    for (file, _) in KATEX_FONTS {
        let stem = file.trim_end_matches(".woff2");
        css = css.replace(
            &format!(
                r#",url(fonts/{stem}.woff) format("woff"),url(fonts/{stem}.ttf) format("truetype")"#
            ),
            "",
        );
        css = css.replace(
            &format!("url(fonts/{file})"),
            &format!("url({})", font_url(file)),
        );
    }
    css
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    /// The build-time compressed scripts inflate to the vendored files, byte for byte.
    #[test]
    fn compressed_runtimes_round_trip() {
        let get = |k: &str| js_runtime(k).expect(k).js();
        assert_eq!(
            get("mermaid"),
            include_str!("../runtimes/mermaid/mermaid.min.js")
        );
        assert_eq!(
            get("plotly-basic"),
            include_str!("../runtimes/plotly/plotly-basic.min.js")
        );
        assert_eq!(
            get("plotly-full"),
            include_str!("../runtimes/plotly/plotly.min.js")
        );
        let vega = concat!(
            include_str!("../runtimes/vega/vega.min.js"),
            "\n;\n",
            include_str!("../runtimes/vega/vega-lite.min.js"),
            "\n;\n",
            include_str!("../runtimes/vega/vega-interpreter.iife.js"),
            "\n;\n",
            include_str!("../runtimes/vega/vega-embed.min.js"),
            "\n"
        );
        assert_eq!(get("vega"), vega);
        // The second call returns the cached string.
        assert!(std::ptr::eq(get("vega"), get("vega")));
    }

    /// DT-6: every vendored file matches the SHA-256 pinned in `runtimes.toml`, and the
    /// pinned versions match the constants.
    #[test]
    fn vendored_runtime_files_match_their_pins() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("runtimes");
        let pins: toml::Table = std::fs::read_to_string(dir.join("runtimes.toml"))
            .expect("runtimes.toml")
            .parse()
            .expect("valid toml");
        let mut checked = 0;
        for (name, entry) in &pins {
            let files = entry["files"].as_table().expect("files table");
            for (rel, want) in files {
                let bytes = std::fs::read(dir.join(rel)).expect(rel);
                let got = format!("{:x}", Sha256::digest(&bytes));
                assert_eq!(Some(got.as_str()), want.as_str(), "{name}: {rel}");
                checked += 1;
            }
        }
        assert!(checked > 20, "only {checked} files checked");
        assert_eq!(pins["katex"]["version"].as_str(), Some(KATEX_VERSION));
        for rt in JS_RUNTIMES {
            assert_eq!(
                pins[rt.name]["version"].as_str(),
                Some(rt.version),
                "{}",
                rt.name
            );
            assert_eq!(pins[rt.name]["spdx"].as_str(), Some(rt.spdx), "{}", rt.name);
        }
        let cartesian: std::collections::BTreeSet<_> = PLOTLY_CARTESIAN_TRACES.iter().collect();
        assert!(PLOTLY_BASIC_TRACES.iter().all(|t| cartesian.contains(t)));
        let names: Vec<&str> = JS_RUNTIMES.iter().map(|r| r.name).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        assert_eq!(names, sorted);
    }

    #[test]
    fn every_font_face_in_the_css_has_an_embedded_woff2() {
        let css = katex_css_with_font_urls(|f| format!("X/{f}"));
        assert!(!css.contains("url(fonts/"), "a font URL was not rewritten");
        assert!(!css.contains(".woff)") && !css.contains(".ttf)"));
        assert_eq!(css.matches("@font-face").count(), KATEX_FONTS.len());
        for (file, bytes) in KATEX_FONTS {
            assert!(css.contains(&format!("url(X/{file})")), "{file} unused");
            assert_eq!(&bytes[..4], b"wOF2", "{file} is not woff2");
        }
    }

    #[test]
    fn katex_version_matches_the_vendored_js() {
        assert!(KATEX_JS.contains(&format!("version:\"{KATEX_VERSION}\"")));
    }
}
