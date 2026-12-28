//! Git side of `puck retro` (R1): the main checkout behind the current directory, the
//! `main` tip, and a run's commit range with each commit's subject, message and paths.
//! Uses the in-process `git2` library only; no `git` binary, so the SessionStart hook
//! works under the hook gate's `PATH`.

use std::path::{Path, PathBuf};

use git2::{ErrorCode, ObjectType, Oid, Repository, Sort};

use crate::retro_types::Refusal;

pub struct Checkout {
    pub repo: Repository,
    /// Canonical path of the main checkout (a linked worktree resolves to its main).
    pub path: PathBuf,
}

pub struct CommitInfo {
    /// The full 40-hex id.
    pub sha: String,
    /// `c:<sha9>`.
    pub item: String,
    pub subject: String,
    /// The whole message.
    pub message: String,
    pub paths: Vec<String>,
}

fn git_err(what: &str, e: &git2::Error) -> Refusal {
    Refusal::new("git-failed", format!("{what}: {}", e.message()))
}

/// The main checkout containing `cwd`, found by upward search. `not-a-repository` means
/// there is none to find; a repository libgit2 cannot open (an unknown extension in its
/// config, say) is `git-failed`, which a caller must not mistake for "not a repository".
pub fn discover(cwd: &Path) -> Result<Checkout, Refusal> {
    let found = Repository::discover(cwd).map_err(|e| {
        if e.code() == ErrorCode::NotFound {
            Refusal::new(
                "not-a-repository",
                format!("{} is not inside a git repository", cwd.display()),
            )
        } else {
            git_err(
                &format!("cannot open the repository at {}", cwd.display()),
                &e,
            )
        }
    })?;
    // A linked worktree's `commondir` is the main checkout's `.git`; opening it gives
    // the main checkout's work tree.
    let main = Repository::open(found.commondir())
        .map_err(|e| git_err("cannot open the main checkout", &e))?;
    let workdir = main
        .workdir()
        .ok_or_else(|| Refusal::new("not-a-repository", "the repository is bare"))?;
    let path = workdir.canonicalize().map_err(|e| {
        Refusal::new(
            "git-failed",
            format!("cannot resolve {}: {e}", workdir.display()),
        )
    })?;
    Ok(Checkout { repo: main, path })
}

/// The `main` branch tip. The trunk is `main`, unconditionally (CLAUDE.md).
pub fn main_tip(repo: &Repository) -> Result<Oid, Refusal> {
    repo.refname_to_id("refs/heads/main")
        .map_err(|_e| Refusal::new("no-main", "this repository has no `main` branch"))
}

/// A revision to a commit id (peeled), for `--base`.
pub fn resolve_commit(repo: &Repository, rev: &str) -> Result<Oid, Refusal> {
    let obj = repo
        .revparse_single(rev)
        .map_err(|_e| Refusal::new("bad-base", format!("`{rev}` does not name a revision")))?;
    obj.peel_to_commit()
        .map(|c| c.id())
        .map_err(|_e| Refusal::new("bad-base", format!("`{rev}` does not name a commit")))
}

pub fn commit_time(repo: &Repository, oid: Oid) -> Result<i64, Refusal> {
    repo.find_commit(oid)
        .map(|c| c.committer().when().seconds())
        .map_err(|e| git_err(&format!("cannot read commit {oid}"), &e))
}

/// `ancestor` is `descendant` or reachable from it.
pub fn is_ancestor(repo: &Repository, ancestor: Oid, descendant: Oid) -> Result<bool, Refusal> {
    if ancestor == descendant {
        return Ok(true);
    }
    repo.graph_descendant_of(descendant, ancestor)
        .map_err(|e| git_err("cannot compare commits", &e))
}

pub fn merge_base(repo: &Repository, a: Oid, b: Oid) -> Result<Oid, Refusal> {
    repo.merge_base(a, b)
        .map_err(|e| git_err("the prior tip and main share no ancestor", &e))
}

/// Commits in `base..tip`, oldest first.
pub fn range(repo: &Repository, base: Oid, tip: Oid) -> Result<Vec<CommitInfo>, Refusal> {
    let mut walk = repo
        .revwalk()
        .map_err(|e| git_err("cannot walk history", &e))?;
    walk.set_sorting(Sort::TOPOLOGICAL | Sort::REVERSE)
        .map_err(|e| git_err("cannot sort history", &e))?;
    walk.push(tip)
        .map_err(|e| git_err("cannot walk from the tip", &e))?;
    walk.hide(base)
        .map_err(|e| git_err("cannot hide the base", &e))?;
    let mut out = Vec::new();
    for oid in walk {
        let oid = oid.map_err(|e| git_err("history walk failed", &e))?;
        out.push(info(repo, oid)?);
    }
    Ok(out)
}

pub fn info(repo: &Repository, oid: Oid) -> Result<CommitInfo, Refusal> {
    let commit = repo
        .find_commit(oid)
        .map_err(|e| git_err(&format!("cannot read commit {oid}"), &e))?;
    let message = String::from_utf8_lossy(commit.message_bytes()).into_owned();
    let tree = commit
        .tree()
        .map_err(|e| git_err("cannot read a tree", &e))?;
    // Merge commits diff against their first parent; a root commit against nothing.
    let parent_tree = if commit.parent_count() == 0 {
        None
    } else {
        Some(
            commit
                .parent(0)
                .and_then(|p| p.tree())
                .map_err(|e| git_err("cannot read a parent tree", &e))?,
        )
    };
    let diff = repo
        .diff_tree_to_tree(parent_tree.as_ref(), Some(&tree), None)
        .map_err(|e| git_err("cannot diff a commit", &e))?;
    let mut paths: Vec<String> = Vec::new();
    for delta in diff.deltas() {
        for file in [delta.old_file(), delta.new_file()] {
            if let Some(p) = file.path() {
                let s = p.to_string_lossy().into_owned();
                if !paths.contains(&s) {
                    paths.push(s);
                }
            }
        }
    }
    let sha = oid.to_string();
    let sha9: String = sha.chars().take(9).collect();
    Ok(CommitInfo {
        item: format!("c:{sha9}"),
        subject: message.lines().next().unwrap_or("").to_owned(),
        message,
        paths,
        sha,
    })
}

/// A commit named by an item's hex prefix: an object-id prefix lookup, never a revision
/// expression.
pub fn find_by_prefix(repo: &Repository, sha9: &str) -> Result<CommitInfo, Refusal> {
    let missing = || {
        Refusal::new(
            "commit-missing",
            format!("no commit {sha9} in this repository"),
        )
    };
    let obj = repo
        .find_object_by_prefix(sha9, Some(ObjectType::Commit))
        .map_err(|_e| missing())?;
    info(repo, obj.id())
}
