//! Target licence detection (§9.4, R-E4).
//!
//! Order: `[target].license` override → manifest fields (`Cargo.toml`
//! `package.license`, `package.json` `license`, `pyproject.toml` `project.license`)
//! → `LICENSE*` / `COPYING*` text fingerprints → `"unknown"`.

use camino::Utf8Path;
use std::fs;

/// Returned when nothing identifies the licence.
pub const UNKNOWN: &str = "unknown";

/// SPDX id (or expression) of the target at `root`.
#[must_use]
pub fn detect(root: &Utf8Path, override_: Option<&str>) -> String {
    if let Some(o) = override_.map(str::trim).filter(|o| !o.is_empty()) {
        return o.to_owned();
    }
    from_manifests(root)
        .or_else(|| from_license_files(root))
        .unwrap_or_else(|| UNKNOWN.to_owned())
}

fn from_manifests(root: &Utf8Path) -> Option<String> {
    let read = |f: &str| fs::read_to_string(root.join(f)).ok();
    let nonempty = |s: &str| (!s.trim().is_empty()).then(|| s.trim().to_owned());
    if let Some(t) = read("Cargo.toml").and_then(|t| t.parse::<toml::Table>().ok()) {
        let lic = t
            .get("package")
            .and_then(|p| p.get("license"))
            .and_then(toml::Value::as_str)
            .and_then(nonempty);
        if lic.is_some() {
            return lic;
        }
    }
    if let Some(v) =
        read("package.json").and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
    {
        let lic = v
            .get("license")
            .and_then(serde_json::Value::as_str)
            .and_then(nonempty);
        if lic.is_some() {
            return lic;
        }
    }
    if let Some(t) = read("pyproject.toml").and_then(|t| t.parse::<toml::Table>().ok()) {
        let field = t.get("project").and_then(|p| p.get("license"));
        // PEP 639 string, or the older `{ text = "…" }` table.
        let lic = field
            .and_then(toml::Value::as_str)
            .or_else(|| {
                field
                    .and_then(|f| f.get("text"))
                    .and_then(toml::Value::as_str)
            })
            .and_then(nonempty);
        if lic.is_some() {
            return lic;
        }
    }
    None
}

/// Phrases that identify a licence text, most specific first (all must occur).
const FINGERPRINTS: &[(&str, &[&str])] = &[
    (
        "AGPL-3.0",
        &["gnu affero general public license", "version 3"],
    ),
    (
        "LGPL-3.0",
        &["gnu lesser general public license", "version 3"],
    ),
    (
        "LGPL-2.1",
        &["gnu lesser general public license", "version 2.1"],
    ),
    ("GPL-3.0", &["gnu general public license", "version 3"]),
    ("GPL-2.0", &["gnu general public license", "version 2"]),
    ("MPL-2.0", &["mozilla public license", "2.0"]),
    ("Apache-2.0", &["apache license", "version 2.0"]),
    (
        "BSD-3-Clause",
        &[
            "redistribution and use in source and binary forms",
            "neither the name",
        ],
    ),
    (
        "BSD-2-Clause",
        &[
            "redistribution and use in source and binary forms",
            "this list of conditions",
        ],
    ),
    (
        "MIT",
        &[
            "permission is hereby granted, free of charge",
            "the above copyright notice",
        ],
    ),
];

fn from_license_files(root: &Utf8Path) -> Option<String> {
    let mut files: Vec<String> = fs::read_dir(root)
        .ok()?
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| {
            let up = n.to_ascii_uppercase();
            up.starts_with("LICENSE") || up.starts_with("LICENCE") || up.starts_with("COPYING")
        })
        .collect();
    files.sort();
    let mut found: Vec<&str> = Vec::new();
    for f in &files {
        let Ok(text) = fs::read_to_string(root.join(f)) else {
            continue;
        };
        let head: String = text.chars().take(4000).collect::<String>().to_lowercase();
        let head = head.split_whitespace().collect::<Vec<_>>().join(" ");
        if let Some((id, _)) = FINGERPRINTS
            .iter()
            .find(|(_, needles)| needles.iter().all(|n| head.contains(n)))
            && !found.contains(id)
        {
            found.push(id);
        }
    }
    match found.len() {
        0 => None,
        // `LICENSE-MIT` + `LICENSE-APACHE` is the usual dual licence.
        _ => Some(found.join(" OR ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use camino::Utf8PathBuf;

    fn dir() -> (tempfile::TempDir, Utf8PathBuf) {
        let tmp = tempfile::tempdir().expect("tmp");
        let root = Utf8PathBuf::try_from(tmp.path().to_path_buf()).expect("utf-8");
        (tmp, root)
    }

    #[test]
    fn override_then_manifests_then_files() {
        let (_t, root) = dir();
        assert_eq!(detect(&root, None), UNKNOWN);
        fs::write(
            root.join("LICENSE"),
            "Copyright (c) 2026 X\n\nRedistribution and use in source and binary forms, with or\n\
             without modification ... this list of conditions ... Neither the name of ...",
        )
        .expect("license");
        assert_eq!(detect(&root, None), "BSD-3-Clause");
        fs::write(
            root.join("pyproject.toml"),
            "[project]\nlicense = { text = \"MIT\" }\n",
        )
        .expect("py");
        assert_eq!(detect(&root, None), "MIT");
        fs::write(root.join("package.json"), r#"{"license":"ISC"}"#).expect("pkg");
        assert_eq!(detect(&root, None), "ISC");
        fs::write(
            root.join("Cargo.toml"),
            "[package]\nlicense = \"MIT OR Apache-2.0\"\n",
        )
        .expect("cargo");
        assert_eq!(detect(&root, None), "MIT OR Apache-2.0");
        assert_eq!(detect(&root, Some("GPL-3.0-only")), "GPL-3.0-only");
    }

    #[test]
    fn dual_licence_files() {
        let (_t, root) = dir();
        fs::write(
            root.join("LICENSE-APACHE"),
            "                                 Apache License\n                           Version 2.0, January 2004",
        )
        .expect("apache");
        fs::write(
            root.join("LICENSE-MIT"),
            "Permission is hereby granted, free of charge, to any person ... The above copyright notice ...",
        )
        .expect("mit");
        assert_eq!(detect(&root, None), "Apache-2.0 OR MIT");
    }
}
