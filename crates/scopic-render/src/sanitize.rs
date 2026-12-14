use std::collections::HashSet;

/// Sanitize HTML using `ammonia` (§6.7, §14.4).
///
/// When `allow_raw_html` is `false`, uses `ammonia`'s strict default allowlist.
/// When `allow_raw_html` is `true`, permits common structural tags/attributes while
/// still stripping `<script>`, `on*=` event handlers, and `javascript:` URLs.
#[must_use]
pub fn sanitize_html_fragment(raw: &str, allow_raw_html: bool) -> String {
    if !allow_raw_html {
        return ammonia::clean(raw);
    }

    let mut builder = ammonia::Builder::default();
    builder.add_tags(&[
        "div",
        "span",
        "section",
        "article",
        "header",
        "footer",
        "figure",
        "figcaption",
        "details",
        "summary",
        "svg",
        "path",
        "g",
        "circle",
        "rect",
        "line",
        "text",
    ]);
    builder.add_generic_attributes(&["class", "id", "style", "role", "aria-label"]);
    builder.clean(raw).to_string()
}

/// Sanitize SVG content by stripping scripts, foreignObject, event handlers, and external hrefs (§6.5.5, §14.4).
#[must_use]
pub fn sanitize_svg_bytes(raw_bytes: &[u8]) -> String {
    let raw = String::from_utf8_lossy(raw_bytes);
    let mut builder = ammonia::Builder::empty();
    let svg_tags: HashSet<&str> = [
        "svg",
        "g",
        "defs",
        "title",
        "desc",
        "path",
        "rect",
        "circle",
        "ellipse",
        "line",
        "polyline",
        "polygon",
        "text",
        "tspan",
        "marker",
        "clippath",
        "mask",
        "lineargradient",
        "radialgradient",
        "stop",
        "pattern",
        "use",
    ]
    .into_iter()
    .collect();
    builder.tags(svg_tags);
    builder.add_generic_attributes(&[
        "id",
        "class",
        "viewbox",
        "width",
        "height",
        "x",
        "y",
        "x1",
        "y1",
        "x2",
        "y2",
        "cx",
        "cy",
        "r",
        "rx",
        "ry",
        "d",
        "points",
        "fill",
        "stroke",
        "stroke-width",
        "stroke-dasharray",
        "opacity",
        "fill-opacity",
        "stroke-opacity",
        "transform",
        "font-family",
        "font-size",
        "font-weight",
        "text-anchor",
        "dominant-baseline",
        "marker-start",
        "marker-end",
        "clip-path",
        "offset",
        "stop-color",
        "stop-opacity",
    ]);
    builder.clean(&raw).to_string()
}
