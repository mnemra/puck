//! Where `puck upstream drift` is allowed to speak (#3994).
//!
//! Claude Code upstream review belongs to the puck-plugin repository's own
//! session (#3967), but the hook is registered by the PLUGIN so that
//! `${CLAUDE_PLUGIN_ROOT}/bin/puck` resolves (a project hook does not see the
//! plugin's `bin/` on PATH). So the verb itself decides, per session, whether it
//! is standing in puck-plugin.
//!
//! # Identity is positive, never a directory name
//!
//! A clone can be named anything. A repository is puck-plugin when its git
//! working tree contains `plugin-public/.claude-plugin/plugin.json` whose
//! `name` is [`PLUGIN_NAME`]. Found by walking up from the session's `cwd`
//! (`Repository::discover`), so a subdirectory or a linked worktree resolves to
//! its own working-tree root.
//!
//! # Only the main checkout speaks (#4132)
//!
//! A lane is a linked worktree of puck-plugin and carries the same manifest, so
//! identity alone would tell every lane to review the changelog and let two
//! sessions race the global ack stamp. The review belongs to the main
//! checkout's session, so a linked worktree gets [`Scope::InLane`]. The test is
//! brain's (`cwd_resolve.rs`, `is_linked_worktree`) and
//! `plugin-public/hooks/task-load`'s `detect_lane`: git-dir != git-common-dir
//! means linked. brain-core's copy is private, shells out to `git` and sits
//! behind a database lookup, and `puck` does not depend on it; this is the same
//! comparison done on the `git2` handle already open here.
//!
//! # The outcomes, and why only one of them is silent-by-design
//!
//! - [`Scope::Elsewhere`] — not a git repository, a bare one, or a repository
//!   with no such manifest / a manifest naming a different plugin. Print nothing.
//! - [`Scope::InPuckPlugin`] — the main checkout: run drift as before.
//! - [`Scope::InLane`] — a linked worktree: one pointer line, no drift notice.
//! - [`Scope::LaneUndetectable`] — puck-plugin, but main-vs-lane could not be
//!   told. Drift speaks as for the main checkout, plus a line saying so.
//! - [`Scope::Undecidable`] — we ARE somewhere a decision was owed (a repository
//!   was found, or the manifest exists) and could not make it. A silent no-op
//!   here is the failure this placement exists to fix, so the caller prints a
//!   visible notice. Fails toward being heard, never toward being quiet.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// The `name` field `plugin-public/.claude-plugin/plugin.json` declares, read by
/// `build.rs` from that same file (#4025) so a rename needs no code change.
const PLUGIN_NAME: &str = env!("PUCK_PLUGIN_NAME");
const MANIFEST_REL: &str = "plugin-public/.claude-plugin/plugin.json";

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Scope {
    /// The repository's main checkout (git-dir == git-common-dir).
    InPuckPlugin,
    /// A linked worktree of puck-plugin; carries its directory name.
    InLane(String),
    /// puck-plugin, but the checkout kind could not be determined. Carries a
    /// bounded, control-character-free reason.
    LaneUndetectable(String),
    Elsewhere,
    /// Carries a bounded, control-character-free reason.
    Undecidable(String),
}

/// Decides the scope of the repository containing `cwd`.
pub(crate) fn decide(cwd: &Path) -> Scope {
    locate(cwd).scope
}

/// A scope decision together with the git work-tree root it was made on.
pub(crate) struct Located {
    /// `None` when `cwd` is not inside a git work tree (not a repository, a
    /// bare one, or one that could not be opened).
    pub(crate) root: Option<PathBuf>,
    pub(crate) scope: Scope,
}

/// [`decide`], also reporting the work-tree root — what `ack` records as
/// `acked_from` (A3, #3971). One function owns the identity, so `drift` and
/// `ack` cannot disagree about what puck-plugin is.
pub(crate) fn locate(cwd: &Path) -> Located {
    // `open_ext`, not `discover`: for a `git init --separate-git-dir` checkout
    // (a `.git` pointer file, no `core.worktree`) `discover` re-opens the git
    // dir and takes its parent as the work tree, missing the manifest. No
    // `FROM_ENV`: the hook's environment must not redirect the decision.
    let no_ceilings: [&Path; 0] = [];
    let repo =
        match git2::Repository::open_ext(cwd, git2::RepositoryOpenFlags::CROSS_FS, no_ceilings) {
            Ok(repo) => repo,
            Err(err) if err.code() == git2::ErrorCode::NotFound => {
                return Located {
                    root: None,
                    scope: Scope::Elsewhere,
                };
            }
            Err(err) => {
                return Located {
                    root: None,
                    scope: Scope::Undecidable(detail(&format!(
                        "could not open the git repository at {}: {err}",
                        cwd.display()
                    ))),
                };
            }
        };
    let Some(workdir) = repo.workdir() else {
        return Located {
            root: None,
            scope: Scope::Elsewhere,
        };
    };
    let root = Some(workdir.to_path_buf());
    let scope = match scope_of_workdir(workdir) {
        Scope::InPuckPlugin => refine_by_checkout(
            workdir,
            std::fs::canonicalize(repo.path()),
            std::fs::canonicalize(repo.commondir()),
        ),
        other => other,
    };
    Located { scope, root }
}

/// Splits puck-plugin into main checkout and lane. The two git directories are
/// canonicalised first: libgit2 hands them back with and without trailing
/// separators, and a failure to resolve either is reported, never guessed.
fn refine_by_checkout(
    workdir: &Path,
    git_dir: std::io::Result<PathBuf>,
    common_dir: std::io::Result<PathBuf>,
) -> Scope {
    match (git_dir, common_dir) {
        (Ok(git_dir), Ok(common_dir)) if git_dir == common_dir => Scope::InPuckPlugin,
        (Ok(_), Ok(_)) => Scope::InLane(lane_name(workdir)),
        (Err(err), _) | (_, Err(err)) => Scope::LaneUndetectable(detail(&format!(
            "could not resolve the git directories of {}: {err}",
            workdir.display()
        ))),
    }
}

fn lane_name(workdir: &Path) -> String {
    let name = workdir.file_name().map_or_else(
        || workdir.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    detail(&name)
}

const NOT_RECORDED_TAIL: &str =
    "recorded as not the puck source repository, so drift there will ask for a re-review";

/// What `ack` records as `acked_from`, and a stderr line when that record
/// is not a puck-plugin ack. `Undecidable` and an unusable cwd both record
/// `is_puck_plugin: false` — never true by default — and say why.
pub(crate) fn ack_origin(
    cwd: std::io::Result<PathBuf>,
) -> (upstream_core::stamp::AckedFrom, Option<String>) {
    let cwd = match cwd {
        Ok(cwd) => cwd,
        Err(err) => {
            return (
                upstream_core::stamp::AckedFrom {
                    root: None,
                    is_puck_plugin: false,
                },
                Some(format!(
                    "acked with no usable cwd ({err}); {NOT_RECORDED_TAIL}"
                )),
            );
        }
    };
    let located = locate(&cwd);
    let root = located.root.map(|path| {
        // `workdir()` ends in a separator; a canonical form keeps the
        // recorded root comparable across symlinked temp/home directories.
        let path = std::fs::canonicalize(&path).unwrap_or(path);
        path.to_string_lossy().into_owned()
    });
    let (is_puck_plugin, warning) = match located.scope {
        // `ack` is out of scope for #4132 (#3971): a lane ack is still recorded
        // as an ack from puck-plugin, exactly as before the lane split.
        Scope::InPuckPlugin | Scope::InLane(_) | Scope::LaneUndetectable(_) => (true, None),
        Scope::Elsewhere => (
            false,
            Some(match &root {
                Some(root) => format!("acked from {root}, which is not the puck source repository"),
                None => "acked from outside any git repository".to_string(),
            }),
        ),
        Scope::Undecidable(why) => (
            false,
            Some(format!(
                "could not decide whether this is the puck source repository ({why})"
            )),
        ),
    };
    let warning = warning.map(|w| format!("{w}; {NOT_RECORDED_TAIL}"));
    (
        upstream_core::stamp::AckedFrom {
            root,
            is_puck_plugin,
        },
        warning,
    )
}

fn scope_of_workdir(workdir: &Path) -> Scope {
    let manifest = workdir.join(MANIFEST_REL);
    let text = match std::fs::read_to_string(&manifest) {
        Ok(text) => text,
        Err(err) if err.kind() == ErrorKind::NotFound => return Scope::Elsewhere,
        Err(err) => {
            return Scope::Undecidable(detail(&format!(
                "could not read {}: {err}",
                manifest.display()
            )));
        }
    };
    let value = match serde_json::from_str::<serde_json::Value>(&text) {
        Ok(value) => value,
        Err(err) => {
            return Scope::Undecidable(detail(&format!(
                "{} is not valid JSON: {err}",
                manifest.display()
            )));
        }
    };
    match value.get("name").and_then(serde_json::Value::as_str) {
        Some(PLUGIN_NAME) => Scope::InPuckPlugin,
        Some(_) => Scope::Elsewhere,
        None => Scope::Undecidable(detail(&format!(
            "{} has no string name",
            manifest.display()
        ))),
    }
}

/// The reason text a notice may echo: the shared allowlist sanitiser, which
/// also applies the 160-character cap (R3 keeps drift notices small).
fn detail(raw: &str) -> String {
    upstream_core::notice::sanitize_echo(raw)
}

#[cfg(test)]
mod tests {
    use super::{MANIFEST_REL, PLUGIN_NAME, Scope, ack_origin, decide, refine_by_checkout};
    use std::path::Path;

    /// A manifest naming this plugin (from `build.rs`, not a literal),
    /// with a `version` key when `version` is non-empty.
    fn manifest_naming_plugin(version: &str) -> String {
        if version.is_empty() {
            format!(r#"{{"name":"{PLUGIN_NAME}"}}"#)
        } else {
            format!(r#"{{"name":"{PLUGIN_NAME}","version":"{version}"}}"#)
        }
    }

    /// S3: a cwd that cannot be read records false and no root, and says
    /// why. Never true by default.
    #[test]
    fn ack_origin_with_no_usable_cwd_records_false_and_warns() {
        let (origin, warning) = ack_origin(Err(std::io::Error::other("gone")));
        assert!(!origin.is_puck_plugin);
        assert_eq!(origin.root, None);
        let warning = warning.unwrap();
        assert!(warning.contains("no usable cwd"), "{warning}");
        assert!(warning.contains("gone"), "{warning}");
    }

    /// The reason text is the allowlist, not a control filter.
    #[test]
    fn detail_replaces_anything_off_the_allowlist() {
        assert_eq!(super::detail("a\u{2028}b\u{202E}c\u{200B}d"), "a?b?c?d");
    }

    fn repo_with_manifest(dir: &Path, manifest: Option<&str>) {
        git2::Repository::init(dir).unwrap();
        if let Some(body) = manifest {
            let path = dir.join(MANIFEST_REL);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, body).unwrap();
        }
    }

    #[test]
    fn identity_repo_is_puck_plugin_whatever_the_directory_is_called() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("my-fork-of-something");
        std::fs::create_dir(&dir).unwrap();
        repo_with_manifest(&dir, Some(&manifest_naming_plugin("1")));
        assert_eq!(decide(&dir), Scope::InPuckPlugin);
    }

    #[test]
    fn subdirectory_of_the_repository_resolves_to_the_repository() {
        let tmp = tempfile::tempdir().unwrap();
        repo_with_manifest(tmp.path(), Some(&manifest_naming_plugin("")));
        let sub = tmp.path().join("cmd/puck");
        std::fs::create_dir_all(&sub).unwrap();
        assert_eq!(decide(&sub), Scope::InPuckPlugin);
    }

    #[test]
    fn directory_named_puck_plugin_without_the_manifest_is_elsewhere() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("puck-plugin");
        std::fs::create_dir(&dir).unwrap();
        repo_with_manifest(&dir, None);
        assert_eq!(decide(&dir), Scope::Elsewhere);
    }

    #[test]
    fn manifest_naming_another_plugin_is_elsewhere() {
        let tmp = tempfile::tempdir().unwrap();
        repo_with_manifest(tmp.path(), Some(r#"{"name":"not-puck"}"#));
        assert_eq!(decide(tmp.path()), Scope::Elsewhere);
    }

    #[test]
    fn non_git_directory_is_elsewhere() {
        let tmp = tempfile::tempdir().unwrap();
        // A manifest on disk with no repository around it must not count.
        let path = tmp.path().join(MANIFEST_REL);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, manifest_naming_plugin("")).unwrap();
        assert_eq!(decide(tmp.path()), Scope::Elsewhere);
    }

    #[test]
    fn nonexistent_directory_is_elsewhere() {
        assert_eq!(decide(Path::new("/nonexistent/nope")), Scope::Elsewhere);
    }

    #[test]
    fn malformed_manifest_is_undecidable() {
        let tmp = tempfile::tempdir().unwrap();
        repo_with_manifest(tmp.path(), Some("{ not json"));
        assert!(
            matches!(decide(tmp.path()), Scope::Undecidable(d) if d.contains("not valid JSON"))
        );
    }

    #[test]
    fn manifest_without_a_string_name_is_undecidable() {
        let tmp = tempfile::tempdir().unwrap();
        repo_with_manifest(tmp.path(), Some(r#"{"name":7}"#));
        assert!(
            matches!(decide(tmp.path()), Scope::Undecidable(d) if d.contains("no string name"))
        );
    }

    /// #4132: a git directory that cannot be resolved is reported, never
    /// guessed into either checkout kind.
    #[test]
    fn unresolvable_git_directory_is_lane_undetectable_not_silent() {
        let gone = || std::io::Error::other("gone");
        let work = Path::new("/w/router");
        for (git_dir, common) in [
            (Err(gone()), Ok("/c".into())),
            (Ok("/c".into()), Err(gone())),
            (Err(gone()), Err(gone())),
        ] {
            let scope = refine_by_checkout(work, git_dir, common);
            assert!(
                matches!(&scope, Scope::LaneUndetectable(d)
                    if d.contains("could not resolve the git directories of /w/router")
                        && d.contains("gone")),
                "{scope:?}"
            );
        }
    }

    #[test]
    fn equal_git_directories_are_the_main_checkout_and_unequal_a_lane() {
        let work = Path::new("/w/router");
        assert_eq!(
            refine_by_checkout(work, Ok("/c/.git".into()), Ok("/c/.git".into())),
            Scope::InPuckPlugin
        );
        assert_eq!(
            refine_by_checkout(
                work,
                Ok("/c/.git/worktrees/router".into()),
                Ok("/c/.git".into())
            ),
            Scope::InLane("router".to_string())
        );
    }

    #[test]
    fn unreadable_manifest_is_undecidable() {
        let tmp = tempfile::tempdir().unwrap();
        repo_with_manifest(tmp.path(), None);
        // A directory where the file belongs: exists, cannot be read as a file.
        std::fs::create_dir_all(tmp.path().join(MANIFEST_REL)).unwrap();
        assert!(
            matches!(decide(tmp.path()), Scope::Undecidable(d) if d.contains("could not read"))
        );
    }
}
