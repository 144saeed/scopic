//! Target identity checks for external maps (§9.3, R-E2/R-E3).

use scopic_config::MapConfig;
use scopic_ir::{DiagnosticIR, SeverityIR, SourceSpanIR, SpanOriginIR};
use scopic_source::TargetIdentity;
use scopic_source::git::normalize_remote;

/// `SCOP-B606` (revision ≠ pin, or an external map without a pin), `SCOP-B609`
/// (remote ≠ recorded remote) and `SCOP-B611` (target not in a Git repository).
pub(super) fn target_diagnostics(config: &MapConfig, id: &TargetIdentity) -> Vec<DiagnosticIR> {
    let t = &config.target;
    let pinned = t
        .revision
        .as_deref()
        .map(str::trim)
        .filter(|r| !r.is_empty());
    let mut out = Vec::new();
    let mut push = |code: &str, severity, message: String, help: &str| {
        out.push(DiagnosticIR {
            code: code.to_owned(),
            severity,
            message,
            port: None,
            block: None,
            // `scop.toml` spans are not tracked per key; the help names the fix.
            span: Some(toml_span()),
            help: Some(help.to_owned()),
            related: Vec::new(),
        });
    };

    if !id.is_git {
        if id.external || pinned.is_some() {
            push(
                "SCOP-B611",
                SeverityIR::Info,
                "the target is not in a Git repository: its revision cannot be recorded or checked"
                    .to_owned(),
                "drift is still computed against the files as they are",
            );
        }
        return out;
    }

    let policy = match t.pin_policy.as_str() {
        "error" => Some(SeverityIR::Error),
        "ignore" => None,
        _ => Some(SeverityIR::Warning),
    };
    match (pinned, id.revision.as_deref(), policy) {
        (Some(pin), Some(head), Some(sev)) if !same_revision(pin, head) => push(
            "SCOP-B606",
            sev,
            format!(
                "the target is at {}, but the map is pinned to {}",
                short(head),
                short(pin)
            ),
            "drift below is against the target as provided; once the map is updated, \
             run `scopic check --repin`",
        ),
        (None, Some(_), Some(_)) if id.external => push(
            "SCOP-B606",
            SeverityIR::Warning,
            "this external map records no target revision".to_owned(),
            "run `scopic check --repin` to pin the revision it is written against",
        ),
        _ => {}
    }

    if let (Some(recorded), Some(actual)) = (t.remote.as_deref(), id.remote.as_deref())
        && normalize_remote(recorded) != normalize_remote(actual)
    {
        push(
            "SCOP-B609",
            SeverityIR::Warning,
            format!("the target's remote is `{actual}`, but the map records `{recorded}`"),
            "is this the same repository? `scopic check --repin` records the new remote",
        );
    }
    out
}

/// A pin may be abbreviated (at least 7 hex digits).
fn same_revision(pin: &str, head: &str) -> bool {
    let pin = pin.to_ascii_lowercase();
    pin.len() >= 7 && head.to_ascii_lowercase().starts_with(&pin)
}

fn short(rev: &str) -> &str {
    &rev[..rev.len().min(12)]
}

fn toml_span() -> SourceSpanIR {
    SourceSpanIR {
        file: "scop.toml".to_owned(),
        origin: SpanOriginIR::Map,
        line: 1,
        col: 1,
        end_line: 1,
        end_col: 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(target: &str) -> MapConfig {
        MapConfig::from_toml_str(&format!(
            "format_version = 1\n[map]\ntitle = \"T\"\n[target]\n{target}"
        ))
        .expect("config")
    }

    fn codes(c: &MapConfig, id: &TargetIdentity) -> Vec<(String, SeverityIR)> {
        target_diagnostics(c, id)
            .into_iter()
            .map(|d| (d.code, d.severity))
            .collect()
    }

    #[test]
    fn pin_policy_abbreviations_remotes_and_non_git_targets() {
        let git = |rev: &str, remote: &str| TargetIdentity {
            revision: Some(rev.to_owned()),
            remote: Some(remote.to_owned()),
            is_git: true,
            external: true,
            ..TargetIdentity::default()
        };
        let head = git("abcdef1234567890", "https://github.com/a/b");
        let w = SeverityIR::Warning;
        let none: Vec<(String, SeverityIR)> = Vec::new();
        // Abbreviated pin, same remote in another form: clean.
        let ok = config("revision = \"abcdef1\"\nremote = \"git@github.com:a/b.git\"\n");
        assert_eq!(codes(&ok, &head), none);
        // Too-short pins never match.
        assert_eq!(
            codes(&config("revision = \"abc\"\n"), &head),
            [("SCOP-B606".into(), w)]
        );
        let other = "revision = \"0000000\"\n";
        assert_eq!(codes(&config(other), &head), [("SCOP-B606".into(), w)]);
        let err = format!("{other}pin_policy = \"error\"\n");
        assert_eq!(
            codes(&config(&err), &head),
            [("SCOP-B606".into(), SeverityIR::Error)]
        );
        assert_eq!(
            codes(&config(&format!("{other}pin_policy = \"ignore\"\n")), &head),
            none
        );
        // An external map without a pin; an in-repo map without one is fine.
        assert_eq!(codes(&config(""), &head), [("SCOP-B606".into(), w)]);
        let in_repo = TargetIdentity {
            external: false,
            ..head.clone()
        };
        assert_eq!(codes(&config(""), &in_repo), none);
        // Remote mismatch.
        let fork = config("revision = \"abcdef1\"\nremote = \"https://github.com/x/b\"\n");
        assert_eq!(codes(&fork, &head), [("SCOP-B609".into(), w)]);
        // Not a Git repository: info for external maps or pinned in-repo maps only.
        let plain = TargetIdentity::default();
        assert_eq!(codes(&config(""), &plain), none);
        assert_eq!(
            codes(&config("revision = \"abcdef1\"\n"), &plain),
            [("SCOP-B611".into(), SeverityIR::Info)]
        );
    }
}
