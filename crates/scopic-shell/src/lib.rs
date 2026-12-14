//! `scopic-shell` — Embedded compiled Web Shell assets (L0, AP-3).
//!
//! Vendored runtimes are pinned in `runtimes/runtimes.toml` (§2.4).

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
pub const KATEX_VERSION: &str = "0.16.21";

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
