use std::collections::HashSet;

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
        // html5ever keeps SVG's camelCase names (`clipPath`, `viewBox`) in foreign content.
        "clipPath",
        "clippath",
        "mask",
        "linearGradient",
        "lineargradient",
        "radialGradient",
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
        "viewBox",
        "viewbox",
        "preserveAspectRatio",
        "gradientUnits",
        "gradientTransform",
        "patternUnits",
        "markerWidth",
        "markerHeight",
        "refX",
        "refY",
        "orient",
        "fill-rule",
        "stroke-linecap",
        "stroke-linejoin",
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
    with_svg_namespace(&builder.clean(&raw).to_string())
}

/// A standalone SVG (served as `image/svg+xml`) only renders with the SVG namespace on
/// its root; the HTML sanitiser drops `xmlns`, so put it back.
fn with_svg_namespace(svg: &str) -> String {
    const NS: &str = r#" xmlns="http://www.w3.org/2000/svg""#;
    let Some(start) = svg.find("<svg") else {
        return svg.to_owned();
    };
    let tag_end = svg[start..].find('>').map_or(svg.len(), |i| start + i);
    if svg[start..tag_end].contains("xmlns=") {
        return svg.to_owned();
    }
    let at = start + "<svg".len();
    format!("{}{NS}{}", &svg[..at], &svg[at..])
}

#[cfg(test)]
mod tests {
    use super::sanitize_svg_bytes;

    #[test]
    fn svg_keeps_namespace_and_camel_case_but_loses_scripts() {
        let raw =
            br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" onload="alert(1)">
<script>alert(2)</script><defs><clipPath id="c"><rect width="5" height="5"/></clipPath>
<linearGradient id="g"><stop offset="0" stop-color="red"/></linearGradient></defs>
<rect clip-path="url(#c)" width="10" height="10" fill="url(#g)"/></svg>"#;
        let out = sanitize_svg_bytes(raw);
        assert!(
            out.starts_with(r#"<svg xmlns="http://www.w3.org/2000/svg""#),
            "{out}"
        );
        assert!(out.contains(r#"viewBox="0 0 10 10""#), "{out}");
        assert!(
            out.contains("<clipPath") && out.contains("<linearGradient"),
            "{out}"
        );
        assert!(!out.contains("script") && !out.contains("onload"), "{out}");
        assert_eq!(out.matches("xmlns=").count(), 1);
    }

    /// RUSTSEC-2026-0716 (ammonia < 4.2.7): SVG animation elements such as `set` can
    /// rewrite `href` to a script URL. They are not on the allowlist and must go,
    /// whatever namespace they claim.
    #[test]
    fn svg_animation_elements_cannot_inject_script_urls() {
        let raw = br##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink">
<a href="#x"><set attributeName="href" to="javascript:alert(1)"/><text>x</text></a>
<use xlink:href="#y"><set attributeName="xlink:href" to="javascript:alert(2)"/></use>
<animate attributeName="href" values="javascript:alert(3)"/>
<math><set attributeName="href" to="javascript:alert(4)"/></math></svg>"##;
        let out = sanitize_svg_bytes(raw);
        assert!(!out.contains("<set") && !out.contains("<animate"), "{out}");
        assert!(!out.contains("javascript"), "{out}");
    }
}
