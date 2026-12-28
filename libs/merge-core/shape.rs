//! R20–R26 — the operator declares the landed shape; nothing here infers
//! it from commit subjects. `--message-file` collapses `main..<branch>` to
//! one commit; `--as-is` lands every commit unchanged; neither, with
//! exactly one commit ahead, lands that commit unchanged; neither, with
//! two or more, refuses `shape-undeclared`.

use std::path::Path;

use crate::error::{MergeError, op_err};
use crate::message;
use crate::support;

/// What gets landed: either the branch's own tip, unchanged, or a freshly
/// created (but not yet referenced by anything — R28 step 1) collapse
/// commit.
#[derive(Debug)]
pub enum Delivery {
    AsIs { tip: git2::Oid, commits: usize },
    Collapse { commit: git2::Oid, subject: String },
}

impl Delivery {
    #[must_use]
    pub fn tip(&self) -> git2::Oid {
        match self {
            Self::AsIs { tip, .. } => *tip,
            Self::Collapse { commit, .. } => *commit,
        }
    }

    #[must_use]
    pub fn commit_count(&self) -> usize {
        match self {
            Self::AsIs { commits, .. } => *commits,
            Self::Collapse { .. } => 1,
        }
    }
}

/// Decides and (for a collapse) builds the delivery. `message_file` and
/// `as_is` are mutually exclusive by construction (R2, enforced at the CLI
/// argument-parsing layer) — this function trusts that and does not
/// re-check it.
pub fn decide(
    repo: &git2::Repository,
    prev_base: git2::Oid,
    branch: &str,
    branch_tip: git2::Oid,
    commits_ahead: usize,
    message_file: Option<&Path>,
    as_is: bool,
) -> Result<Delivery, MergeError> {
    if let Some(path) = message_file {
        return collapse(repo, prev_base, branch_tip, path);
    }

    if as_is {
        assert_every_commit_has_a_task_number(repo, prev_base, branch_tip, branch)?;
        return Ok(Delivery::AsIs {
            tip: branch_tip,
            commits: commits_ahead,
        });
    }

    if commits_ahead == 1 {
        assert_every_commit_has_a_task_number(repo, prev_base, branch_tip, branch)?;
        return Ok(Delivery::AsIs {
            tip: branch_tip,
            commits: 1,
        });
    }

    Err(MergeError::ShapeUndeclared {
        branch: branch.to_string(),
        count: commits_ahead,
    })
}

/// R21: exactly one parent (`prev_base`), a tree byte-identical to the
/// branch tip's, author/committer from the repo's effective identity
/// (R26), message from R23's cleanup. Writes the object only — no ref is
/// touched here (R28 step 1 is separate from step 2).
fn collapse(
    repo: &git2::Repository,
    prev_base: git2::Oid,
    branch_tip: git2::Oid,
    message_file: &Path,
) -> Result<Delivery, MergeError> {
    let cleaned = message::read_and_clean(message_file)?;
    if !message::has_task_number(&cleaned) {
        return Err(MergeError::MessageTaskNumberMissing);
    }

    let signature = support::commit_signature(repo)?;
    let tree = repo
        .find_commit(branch_tip)
        .map_err(op_err("loading the branch tip commit"))?
        .tree()
        .map_err(op_err("reading the branch tip's tree"))?;
    let parent = repo
        .find_commit(prev_base)
        .map_err(op_err("loading the pre-run trunk commit"))?;

    let commit_id = repo
        .commit(None, &signature, &signature, &cleaned, &tree, &[&parent])
        .map_err(op_err("writing the collapsed delivery commit"))?;

    let subject = cleaned.lines().next().unwrap_or_default().to_string();
    Ok(Delivery::Collapse {
        commit: commit_id,
        subject,
    })
}

/// R24's as-is/single-commit path: every commit in `prev_base..branch_tip`
/// must carry a task number, checked before any modification. Names every
/// offending commit's full SHA, not just the first.
fn assert_every_commit_has_a_task_number(
    repo: &git2::Repository,
    prev_base: git2::Oid,
    branch_tip: git2::Oid,
    branch: &str,
) -> Result<(), MergeError> {
    let mut walk = repo.revwalk().map_err(op_err("starting a revwalk"))?;
    walk.push(branch_tip)
        .map_err(op_err("seeding the revwalk"))?;
    walk.hide(prev_base)
        .map_err(op_err("hiding the trunk from the revwalk"))?;

    let mut offending = Vec::new();
    for id in walk {
        let id = id.map_err(op_err("walking commits ahead of the trunk"))?;
        let commit = repo
            .find_commit(id)
            .map_err(op_err("loading a commit while walking history"))?;
        let message = commit.message().unwrap_or_default();
        if !message::has_task_number(message) {
            offending.push(id.to_string());
        }
    }
    if offending.is_empty() {
        Ok(())
    } else {
        Err(MergeError::CommitTaskNumberMissing {
            branch: branch.to_string(),
            offending,
        })
    }
}

/// Oldest-first, the full commit range `hide..push` — R34's `delivery:`
/// report lines are printed in this order.
pub fn commits_oldest_first(
    repo: &git2::Repository,
    hide: git2::Oid,
    push: git2::Oid,
) -> Result<Vec<git2::Oid>, MergeError> {
    let mut walk = repo.revwalk().map_err(op_err("starting a revwalk"))?;
    walk.push(push).map_err(op_err("seeding the revwalk"))?;
    walk.hide(hide)
        .map_err(op_err("hiding the trunk from the revwalk"))?;
    let mut ids: Vec<git2::Oid> = walk
        .collect::<Result<_, _>>()
        .map_err(op_err("walking commits ahead of the trunk"))?;
    ids.reverse();
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::process::Command;

    use tempfile::TempDir;

    use super::*;
    use crate::refs;

    fn git_fixture(dir: &Path, args: &[&str]) {
        let status = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t.invalid")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t.invalid")
            .status()
            .unwrap();
        assert!(status.success(), "fixture command failed: git {args:?}");
    }

    fn build(branch_commits: &[&str]) -> TempDir {
        let dir = TempDir::new().unwrap();
        git_fixture(dir.path(), &["init", "-q", "-b", "main"]);
        // A repo-LOCAL identity: `Repository::signature()` reads config, not
        // the `GIT_*` env vars, so this collapse test used to pass only on a
        // machine with a global identity. `test_support::isolate` (R49) makes
        // that dependence a failure instead of a coin-flip on test order.
        git_fixture(dir.path(), &["config", "user.name", "t"]);
        git_fixture(dir.path(), &["config", "user.email", "t@t.invalid"]);
        git_fixture(
            dir.path(),
            &["commit", "-q", "--allow-empty", "-m", "init #1"],
        );
        git_fixture(dir.path(), &["branch", "feat"]);
        git_fixture(dir.path(), &["checkout", "-q", "feat"]);
        for subject in branch_commits {
            git_fixture(
                dir.path(),
                &["commit", "-q", "--allow-empty", "-m", subject],
            );
        }
        git_fixture(dir.path(), &["checkout", "-q", "main"]);
        dir
    }

    fn write_message(dir: &Path, content: &str) -> std::path::PathBuf {
        let path = dir.join("MSG");
        std::fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn single_commit_no_flag_lands_as_is() {
        let dir = build(&["feat: one thing #1"]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        let base = refs::resolve_trunk(&repo).unwrap().target();
        let tip = refs::resolve_branch(&repo, "feat").unwrap().target();
        let d = decide(&repo, base, "feat", tip, 1, None, false).unwrap();
        assert!(matches!(d, Delivery::AsIs { commits: 1, .. }));
        assert_eq!(d.tip(), tip);
    }

    #[test]
    fn single_commit_no_task_number_no_flag_is_refused() {
        let dir = build(&["feat: one thing, no number"]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        let base = refs::resolve_trunk(&repo).unwrap().target();
        let tip = refs::resolve_branch(&repo, "feat").unwrap().target();
        let err = decide(&repo, base, "feat", tip, 1, None, false).unwrap_err();
        assert!(
            matches!(err, MergeError::CommitTaskNumberMissing { .. }),
            "{err:?}"
        );
    }

    #[test]
    fn three_commits_no_flag_is_shape_undeclared() {
        let dir = build(&["wip 1", "wip 2", "wip 3"]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        let base = refs::resolve_trunk(&repo).unwrap().target();
        let tip = refs::resolve_branch(&repo, "feat").unwrap().target();
        let err = decide(&repo, base, "feat", tip, 3, None, false).unwrap_err();
        assert!(
            matches!(err, MergeError::ShapeUndeclared { count: 3, .. }),
            "{err:?}"
        );
    }

    #[test]
    fn three_commits_message_file_collapses_to_one() {
        let dir = build(&["wip 1", "wip 2", "wip 3"]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        let base = refs::resolve_trunk(&repo).unwrap().target();
        let tip = refs::resolve_branch(&repo, "feat").unwrap().target();
        let msg = write_message(dir.path(), "feat: the real delivery\n\n#3514\n");

        let d = decide(&repo, base, "feat", tip, 3, Some(&msg), false).unwrap();
        let Delivery::Collapse { commit, subject } = d else {
            panic!("expected Collapse: {d:?}");
        };
        assert_eq!(subject, "feat: the real delivery");
        let new_commit = repo.find_commit(commit).unwrap();
        assert_eq!(new_commit.parent_count(), 1);
        assert_eq!(new_commit.parent_id(0).unwrap(), base);
        assert_eq!(
            new_commit.tree_id(),
            repo.find_commit(tip).unwrap().tree_id()
        );
        // The collapse WRITES the object but must not move any ref.
        assert_eq!(refs::resolve_trunk(&repo).unwrap().target(), base);
        assert_eq!(refs::resolve_branch(&repo, "feat").unwrap().target(), tip);
    }

    #[test]
    fn collapse_without_task_number_is_refused() {
        let dir = build(&["wip 1", "wip 2"]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        let base = refs::resolve_trunk(&repo).unwrap().target();
        let tip = refs::resolve_branch(&repo, "feat").unwrap().target();
        let msg = write_message(dir.path(), "feat: no number here\n");
        let err = decide(&repo, base, "feat", tip, 2, Some(&msg), false).unwrap_err();
        assert!(
            matches!(err, MergeError::MessageTaskNumberMissing),
            "{err:?}"
        );
    }

    #[test]
    fn as_is_with_one_offending_commit_names_only_it() {
        let dir = build(&["a #1", "b", "c #3"]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        let base = refs::resolve_trunk(&repo).unwrap().target();
        let tip = refs::resolve_branch(&repo, "feat").unwrap().target();
        let b_sha = {
            let ids = commits_oldest_first(&repo, base, tip).unwrap();
            let mid = repo.find_commit(ids[1]).unwrap();
            assert_eq!(mid.summary().unwrap(), Some("b"));
            ids[1].to_string()
        };

        let err = decide(&repo, base, "feat", tip, 3, None, true).unwrap_err();
        let MergeError::CommitTaskNumberMissing { offending, .. } = err else {
            panic!("expected CommitTaskNumberMissing: {err:?}");
        };
        assert_eq!(offending, vec![b_sha]);
    }

    #[test]
    fn as_is_three_typed_commits_land_unchanged() {
        let dir = build(&["feat(x): first #1", "docs(y): second #2"]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        let base = refs::resolve_trunk(&repo).unwrap().target();
        let tip = refs::resolve_branch(&repo, "feat").unwrap().target();
        let d = decide(&repo, base, "feat", tip, 2, None, true).unwrap();
        assert!(matches!(d, Delivery::AsIs { commits: 2, .. }));
    }

    #[test]
    fn commits_oldest_first_orders_correctly() {
        let dir = build(&["c1 #1", "c2 #2", "c3 #3"]);
        let repo = git2::Repository::open(dir.path()).unwrap();
        let base = refs::resolve_trunk(&repo).unwrap().target();
        let tip = refs::resolve_branch(&repo, "feat").unwrap().target();
        let ids = commits_oldest_first(&repo, base, tip).unwrap();
        let subjects: Vec<String> = ids
            .iter()
            .map(|id| {
                repo.find_commit(*id)
                    .unwrap()
                    .summary()
                    .unwrap()
                    .unwrap()
                    .to_string()
            })
            .collect();
        assert_eq!(subjects, vec!["c1 #1", "c2 #2", "c3 #3"]);
    }
}
