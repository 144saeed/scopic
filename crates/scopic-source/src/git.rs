//! Target identity from Git metadata (§9.3, R-E2), read-only.
//!
//! A small reader for the files Git keeps in its directory: `HEAD`, loose refs,
//! `packed-refs`, `commondir` (linked worktrees) and `config` (remote URL). It never
//! runs `git` and never writes. Object reading (`--rev`, §9.2) is not needed for the
//! identity and is left to `GitRevisionSource`.

use camino::{Utf8Path, Utf8PathBuf};
use std::fs;

/// What the repository containing a target root says about itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GitInfo {
    /// The commit `HEAD` resolves to (40 or 64 lowercase hex).
    pub revision: Option<String>,
    /// `remote "origin"` URL, else the first remote's.
    pub remote: Option<String>,
}

/// The Git directory for `root`: `root/.git` (a directory, or a file with `gitdir:`),
/// searching parent directories as Git does. `None` outside a repository.
#[must_use]
pub fn git_dir(root: &Utf8Path) -> Option<Utf8PathBuf> {
    let start = root.canonicalize_utf8().ok()?;
    for dir in start.ancestors() {
        let dot = dir.join(".git");
        if dot.is_dir() && dot.join("HEAD").is_file() {
            return Some(dot);
        }
        if dot.is_file() {
            let text = fs::read_to_string(&dot).ok()?;
            let target = text.trim().strip_prefix("gitdir:")?.trim();
            let path = Utf8Path::new(target);
            let path = if path.is_absolute() {
                path.to_owned()
            } else {
                dir.join(path)
            };
            return path.join("HEAD").is_file().then_some(path);
        }
    }
    None
}

/// Identity of the repository containing `root`; `None` outside a repository.
#[must_use]
pub fn discover(root: &Utf8Path) -> Option<GitInfo> {
    let git = git_dir(root)?;
    // Linked worktrees keep refs and config in the common directory.
    let common = fs::read_to_string(git.join("commondir")).ok().map_or_else(
        || git.clone(),
        |c| {
            let p = Utf8Path::new(c.trim());
            if p.is_absolute() {
                p.to_owned()
            } else {
                git.join(p)
            }
        },
    );
    let head = fs::read_to_string(git.join("HEAD")).ok()?;
    let revision = resolve_head(head.trim(), &git, &common);
    let remote = fs::read_to_string(common.join("config"))
        .ok()
        .and_then(|c| remote_url(&c));
    Some(GitInfo { revision, remote })
}

fn is_object_id(s: &str) -> bool {
    matches!(s.len(), 40 | 64) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Follow `HEAD` (at most a few symbolic hops) to a commit id.
fn resolve_head(head: &str, git: &Utf8Path, common: &Utf8Path) -> Option<String> {
    let mut current = head.to_owned();
    for _ in 0..5 {
        if is_object_id(&current) {
            return Some(current.to_ascii_lowercase());
        }
        let name = current.strip_prefix("ref:")?.trim().to_owned();
        if name.contains("..") || name.starts_with('/') {
            return None;
        }
        let loose = [git.join(&name), common.join(&name)]
            .into_iter()
            .find_map(|p| fs::read_to_string(p).ok());
        current = match loose {
            Some(text) => text.trim().to_owned(),
            None => packed_ref(common, &name)?,
        };
    }
    None
}

fn packed_ref(common: &Utf8Path, name: &str) -> Option<String> {
    let text = fs::read_to_string(common.join("packed-refs")).ok()?;
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with('^'))
        .find_map(|l| {
            let (id, r) = l.split_once(' ')?;
            (r.trim() == name).then(|| id.to_owned())
        })
}

/// `url` of `[remote "origin"]`, else of the first remote section.
fn remote_url(config: &str) -> Option<String> {
    let mut section: Option<String> = None;
    let mut first: Option<String> = None;
    for raw in config.lines() {
        let line = raw.trim();
        if line.starts_with('[') {
            section = line
                .strip_prefix("[remote")
                .and_then(|r| r.strip_suffix(']'))
                .map(|r| r.trim().trim_matches('"').to_owned());
            continue;
        }
        let Some(name) = &section else { continue };
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if !key.trim().eq_ignore_ascii_case("url") {
            continue;
        }
        let url = value.trim().trim_matches('"').to_owned();
        if name == "origin" {
            return Some(url);
        }
        first.get_or_insert(url);
    }
    first
}

/// A remote URL reduced to `host/path` (no scheme, user, `.git` or trailing `/`), so
/// `git@github.com:a/b.git` and `https://github.com/a/b` compare equal (`SCOP-B609`).
#[must_use]
pub fn normalize_remote(url: &str) -> String {
    let mut s = url.trim().to_ascii_lowercase();
    if let Some((_, rest)) = s.split_once("://") {
        s = rest.to_owned();
    } else if let Some((host, path)) = s.split_once(':') {
        // scp-like `user@host:path`
        if !host.contains('/') {
            s = format!("{host}/{path}");
        }
    }
    if let Some((_, rest)) = s.split_once('@')
        && !rest.is_empty()
    {
        s = rest.to_owned();
    }
    let s = s.trim_end_matches('/');
    s.strip_suffix(".git").unwrap_or(s).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "3f9c2a7d0b1e4c5d6e7f8091a2b3c4d5e6f70812";

    fn repo() -> (tempfile::TempDir, Utf8PathBuf) {
        let tmp = tempfile::tempdir().expect("tmp");
        let root = Utf8PathBuf::try_from(tmp.path().to_path_buf()).expect("utf-8");
        let git = root.join(".git");
        fs::create_dir_all(git.join("refs/heads")).expect("mkdir");
        fs::write(git.join("HEAD"), "ref: refs/heads/main\n").expect("head");
        fs::write(
            git.join("config"),
            "[core]\n\tbare = false\n[remote \"upstream\"]\n\turl = https://x/up.git\n\
             [remote \"origin\"]\n\turl = git@github.com:a/b.git\n",
        )
        .expect("config");
        (tmp, root)
    }

    #[test]
    fn loose_packed_detached_and_worktree_heads_resolve() {
        let (_t, root) = repo();
        let git = root.join(".git");
        fs::create_dir_all(root.join("src")).expect("src");
        assert_eq!(discover(&root.join("src")).expect("repo").revision, None);

        fs::write(
            git.join("packed-refs"),
            format!("# pack-refs\n{ID} refs/heads/main\n"),
        )
        .expect("packed");
        let info = discover(&root.join("src")).expect("repo");
        assert_eq!(info.revision.as_deref(), Some(ID));
        assert_eq!(info.remote.as_deref(), Some("git@github.com:a/b.git"));

        let loose = ID.replace('3', "4");
        fs::write(git.join("refs/heads/main"), format!("{loose}\n")).expect("loose");
        assert_eq!(discover(&root).expect("repo").revision, Some(loose.clone()));

        fs::write(git.join("HEAD"), format!("{}\n", ID.to_uppercase())).expect("detached");
        assert_eq!(discover(&root).expect("repo").revision.as_deref(), Some(ID));

        // Linked worktree: `.git` file → worktree dir with `commondir`.
        let wt_git = git.join("worktrees/wt");
        fs::create_dir_all(&wt_git).expect("wt");
        fs::write(wt_git.join("HEAD"), "ref: refs/heads/main\n").expect("wt head");
        fs::write(wt_git.join("commondir"), "../..\n").expect("commondir");
        let wt = root.join("wt-checkout");
        fs::create_dir_all(&wt).expect("checkout");
        fs::write(wt.join(".git"), format!("gitdir: {wt_git}\n")).expect("gitfile");
        assert_eq!(discover(&wt).expect("worktree").revision, Some(loose));
    }

    #[test]
    fn no_repository_and_remote_normalisation() {
        let tmp = tempfile::tempdir().expect("tmp");
        let root = Utf8PathBuf::try_from(tmp.path().to_path_buf()).expect("utf-8");
        // A temp dir may sit inside some repository on a developer machine; only a
        // `None` result or a resolved identity are acceptable, never a panic.
        let _ = discover(&root);
        for url in [
            "git@github.com:A/b.git",
            "https://github.com/a/b",
            "https://user@github.com/a/b.git/",
            "ssh://git@github.com/a/b.git",
        ] {
            assert_eq!(normalize_remote(url), "github.com/a/b", "{url}");
        }
        assert_eq!(
            remote_url("[remote \"x\"]\nurl = u1\n"),
            Some("u1".to_owned())
        );
        assert_eq!(remote_url("[core]\n"), None);
    }
}
