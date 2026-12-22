//! Compresses the script-only runtimes (§16.1: a binary of at most 30 `MiB`, with
//! compressed runtimes). Each becomes `$OUT_DIR/<name>.js.z` (raw DEFLATE); `JsRuntime::js`
//! inflates it once, on first use.

use std::path::Path;
use std::{env, fs};

/// `(name, files concatenated in order)`. Vega's four files form one script, joined
/// with `\n;\n` exactly as before compression.
const RUNTIMES: &[(&str, &[&str])] = &[
    ("mermaid", &["mermaid/mermaid.min.js"]),
    ("plotly-basic", &["plotly/plotly-basic.min.js"]),
    ("plotly-cartesian", &["plotly/plotly-cartesian.min.js"]),
    ("plotly-full", &["plotly/plotly.min.js"]),
    (
        "vega",
        &[
            "vega/vega.min.js",
            "vega/vega-lite.min.js",
            "vega/vega-interpreter.iife.js",
            "vega/vega-embed.min.js",
        ],
    ),
];

fn main() {
    let out = env::var("OUT_DIR").expect("OUT_DIR");
    for (name, files) in RUNTIMES {
        let mut js = String::new();
        for (i, f) in files.iter().enumerate() {
            let path = Path::new("runtimes").join(f);
            println!("cargo::rerun-if-changed={}", path.display());
            let text = fs::read_to_string(&path).expect("vendored runtime");
            if i > 0 {
                js.push_str("\n;\n");
            }
            js.push_str(&text);
        }
        if files.len() > 1 {
            js.push('\n');
        }
        let z = miniz_oxide::deflate::compress_to_vec(js.as_bytes(), 9);
        fs::write(Path::new(&out).join(format!("{name}.js.z")), z).expect("write");
    }
    println!("cargo::rerun-if-changed=build.rs");
}
