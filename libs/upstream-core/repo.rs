//! `#3336` R14 (T9 run 2): the docs cache's own git repository —
//! initialized on the first writing run, then staged and committed after
//! EVERY writing run (including a no-op one, since `MANIFEST.json`'s
//! `run_at` always advances — R14's own text: "a run whose only
//! difference is manifest timestamps still commits").
//!
//! # Repository-local identity, not the merged config `Signature::now`/
//! `Repository::signature` would resolve
//!
//! R14: "repository-local `user.name` `puck upstream` and `user.email`
//! `puck-upstream@localhost`". [`open_or_init`] sets these two keys on
//! the repository's OWN config file — confirmed against the vendored
//! libgit2 source (`repository.c`'s `load_config`) that
//! `Repository::config()`'s write order is pinned to
//! `GIT_CONFIG_LEVEL_LOCAL`, so a `set_str` call through it writes
//! `<state>/docs/.git/config`, never the machine's global one, regardless
//! of what `~/.gitconfig` holds. [`stage_and_commit`] then builds every
//! commit's author/committer [`Signature`] directly from the same two
//! constants rather than calling `Repository::signature()` (which
//! resolves the FULL merged view — local, global, system — and would
//! silently pick up a developer machine's own identity ahead of these
//! constants if the local keys were ever unset for any reason). This
//! crate's own prior finding on `git2`/libgit2 config resolution (a
//! `GIT_CONFIG_GLOBAL=/dev/null`-style isolation attempt does not stop
//! `Repository::signature()` from reading `~/.gitconfig`) is exactly why
//! this module never calls it.

use std::path::Path;

use git2::{Commit, IndexAddOption, Repository, Signature};

/// R14's own text, verbatim.
const COMMITTER_NAME: &str = "puck upstream";
/// R14's own text, verbatim.
const COMMITTER_EMAIL: &str = "puck-upstream@localhost";

/// Opens `docs_dir` as a git repository, or initializes one there with
/// the repository-local identity (R14) when `docs_dir/.git` is not
/// already present. An existing `.git` is always opened, never
/// re-initialized — a genuinely corrupt prior repository surfaces as an
/// `Err` from [`Repository::open`] here rather than being silently
/// paved over.
///
/// # Errors
///
/// The underlying `git2::Error` on an init, open or config-write
/// failure.
pub fn open_or_init(docs_dir: &Path) -> Result<Repository, git2::Error> {
    if docs_dir.join(".git").exists() {
        return Repository::open(docs_dir);
    }
    let repo = Repository::init(docs_dir)?;
    let mut config = repo.config()?;
    config.set_str("user.name", COMMITTER_NAME)?;
    config.set_str("user.email", COMMITTER_EMAIL)?;
    Ok(repo)
}

/// R14: stages every path under `repo`'s working directory — pathspec
/// `"*"`, which `git2`'s own `add_all` unit test and its `stash.rs`
/// internals confirm recurses into subdirectories, so the per-set
/// body files and `MANIFEST.json`s a writing run wrote all land in one
/// pass — writes the index to disk (so a subsequent `git status` sees
/// exactly what was staged, not just an in-memory tree), and commits
/// with `message`, parented on the current `HEAD` when one exists (every
/// run after the first) or with no parent (the very first writing run,
/// R14's own `S-GIT-1`).
///
/// # Errors
///
/// The underlying `git2::Error` on an index, tree or commit failure.
pub fn stage_and_commit(repo: &Repository, message: &str) -> Result<(), git2::Error> {
    let mut index = repo.index()?;
    index.add_all(["*"], IndexAddOption::DEFAULT, None)?;
    index.write()?;
    let tree_oid = index.write_tree()?;
    let tree = repo.find_tree(tree_oid)?;

    let signature = Signature::now(COMMITTER_NAME, COMMITTER_EMAIL)?;

    let parent_commit: Option<Commit<'_>> =
        repo.head().ok().and_then(|head| head.peel_to_commit().ok());
    let parents: Vec<&Commit<'_>> = parent_commit.iter().collect();

    repo.commit(
        Some("HEAD"),
        &signature,
        &signature,
        message,
        &tree,
        &parents,
    )?;
    Ok(())
}
