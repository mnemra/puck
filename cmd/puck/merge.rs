//! `merge` — thin subcommand wiring over `merge-core` (folded in as a
//! `puck` subcommand per D16). This file does the CLI-only work: argument
//! parsing, opening the repository, mapping [`merge_core::MergeError`] to
//! R6's exit codes and R7's stderr shape, and printing R34/R35's reports.
//! All merge logic lives in `merge-core` — R10.
//!
//! Every non-zero exit prints `<reason-id>: <message>` as stderr's first
//! line (R7) and never anything else on stdout for exit 1/2/3 (R34/R35).
//! On exit 4, `land` prints its full nine-line report to stdout (R34) plus
//! `prev_base:`/`rollback:` to stderr; `delete-branch` prints NOTHING to
//! stdout on exit 4 and puts `tip:`/`recover:` on stderr instead (R37) —
//! the two subcommands are NOT symmetric here, by the spec's own design.
//! On a `delete-branch` exit 0, stderr ALSO carries `landed-by: ancestry`,
//! `landed-by: patch-equivalence <M>` or `landed-by: content <F>` (R36) —
//! which tier proved the branch landed — then `working-tree:` and
//! `ignored-removed:` where they apply (R46); R35's stdout contract is
//! unchanged. `delete-worktree` (R47, revision 5) is the same verb for a
//! worktree holding no branch: stdout is `worktree:`, `tip:`, `recover:`, and
//! its refusals are `worktree-not-landed` / `worktree-has-branch` /
//! `worktree-not-found` / `worktree-contains-worktree` (R7).

use std::path::{Path, PathBuf};

use clap::{Args, Subcommand};
use merge_core::MergeError;
use merge_core::error::{RemoveSubject, written_line};
use merge_core::memory::MemoryCarried;
use merge_core::shape::Delivery;
use merge_core::topology::Topology;

use crate::memory_carry::{self, Harvest};

/// Arguments for the folded `merge` CLI. `disable_help_subcommand`: R1's
/// own AC reads `puck merge --help` as listing exactly `land` and
/// `delete-branch` — clap's automatic `help` pseudo-subcommand would
/// otherwise show up as a third entry under "Commands:".
#[derive(Args, Debug)]
#[command(disable_help_subcommand = true)]
pub struct MergeArgs {
    #[command(subcommand)]
    action: MergeAction,
}

#[derive(Subcommand, Debug)]
enum MergeAction {
    /// Land a finished branch on the trunk: decide the delivery shape,
    /// fast-forward, sync the checkout, optionally verify.
    Land(LandArgs),
    /// Delete a branch (and its worktree, if any) — only when landed and
    /// clean. Never run automatically by `land`.
    DeleteBranch(DeleteBranchArgs),
    // R47
    /// Remove a registered worktree that holds no branch — only when every
    /// entry in it is on `main`. A worktree holding a branch is
    /// `delete-branch`'s.
    DeleteWorktree(DeleteWorktreeArgs),
}

/// R-19's class of each action, matched with no wildcard arm so a new action does not
/// compile until it is classed (`crate::gate`). The enum stays private to this module.
pub(crate) fn gate_class(args: &MergeArgs) -> crate::gate::Class {
    match args.action {
        MergeAction::Land(_) | MergeAction::DeleteBranch(_) | MergeAction::DeleteWorktree(_) => {
            crate::gate::Class::RefusedCommand
        }
    }
}

#[derive(Args, Debug)]
struct LandArgs {
    // R4
    /// The repository to land into — the PRIMARY checkout's working
    /// directory, resolved without upward search. Required: no cwd
    /// default.
    #[arg(long)]
    repo: PathBuf,
    // R5
    /// The branch to land. Resolved exactly via `refs/heads/<branch>` —
    /// never a revspec, a tag, or an object-id prefix.
    #[arg(long)]
    branch: String,
    // R2, R20
    /// Collapse the whole `main..<branch>` range to one commit carrying
    /// this file's (cleaned) content as its message. Mutually exclusive
    /// with `--as-is`.
    #[arg(long, conflicts_with = "as_is")]
    message_file: Option<PathBuf>,
    // R2, R20
    /// Land every commit on the branch unchanged. Mutually exclusive with
    /// `--message-file`.
    #[arg(long)]
    as_is: bool,
    /// Run this command (via `bash -c 'set -o pipefail; <cmd>'`) against
    /// the landed trunk as `<verify>`, forwarding its output to this
    /// process's stderr as produced. Omitting it hands verification off
    /// entirely — the report still carries `prev_base:`/`rollback:`.
    #[arg(long)]
    verify_cmd: Option<String>,
}

#[derive(Args, Debug)]
struct DeleteBranchArgs {
    /// The repository to delete the branch from — the primary checkout.
    #[arg(long)]
    repo: PathBuf,
    // R3, F6
    /// The branch to delete. The trunk is `main`, unconditionally, and
    /// there is no way to name a different one on this command.
    #[arg(long)]
    branch: String,
}

#[derive(Args, Debug)]
struct DeleteWorktreeArgs {
    // R4
    /// The repository the worktree is registered in — the primary checkout
    /// (no default).
    #[arg(long)]
    repo: PathBuf,
    // R47
    /// The worktree to remove, by path. Matched by canonical path against
    /// the repository's own worktree registrations — the primary
    /// checkout, a directory inside a worktree, and a path no registration
    /// records are all "not found".
    #[arg(long)]
    worktree: PathBuf,
}

/// Runs the selected `merge` action, returning the process exit code —
/// `main` is the sole `std::process::exit` call site.
pub fn run(args: MergeArgs) -> anyhow::Result<i32> {
    Ok(match args.action {
        MergeAction::Land(land_args) => land(&land_args),
        MergeAction::DeleteBranch(delete_args) => delete_branch(&delete_args),
        MergeAction::DeleteWorktree(delete_args) => delete_worktree(&delete_args),
    })
}

/// Opens `path` as a repository WITHOUT upward search (R4: `--repo` never
/// discovers a `.git` in a parent directory) and refuses a bare repository
/// — `--repo` must resolve to a working-directory root.
///
/// ⛔ **5035 LOW:** `git2::Repository::open_ext` happily opens a `.git`
/// DIRECTORY given directly and resolves `workdir()` to its PARENT —
/// measured: `--repo <repo>/.git` used to be silently accepted and treated
/// exactly like `--repo <repo>`, which is not what R4 says (`--repo` names
/// the working-directory root, not the git directory). Refused here by
/// comparing the opened repository's own `workdir()` against the literal
/// path the operator gave.
fn open_primary_repo(path: &Path) -> Result<git2::Repository, MergeError> {
    let flags = git2::RepositoryOpenFlags::NO_SEARCH;
    let ceiling: [&std::ffi::OsStr; 0] = [];
    let not_a_repo = || MergeError::NotARepository {
        path: path.to_path_buf(),
    };
    // The underlying `git2::Error` is deliberately not carried: every path
    // under NO_SEARCH failing to resolve to a repository means the same
    // thing to the operator ("not a repository here"), and `NotARepository`
    // has no `source` field by design (R7 keeps its message uniform).
    let repo =
        git2::Repository::open_ext(path, flags, ceiling).map_err(|_git2_err| not_a_repo())?;
    if repo.is_bare() {
        return Err(not_a_repo());
    }
    let workdir = repo.workdir().ok_or_else(not_a_repo)?;
    let canonical_workdir = workdir.canonicalize().map_err(|_io_err| not_a_repo())?;
    let canonical_arg = path.canonicalize().map_err(|_io_err| not_a_repo())?;
    if canonical_workdir != canonical_arg {
        return Err(not_a_repo());
    }
    Ok(repo)
}

/// R11/R13: the topology check, the first predicate for EVERY subcommand —
/// environment (R11), classification (R11, R50, R54, R51), then the
/// declaration read (R53) — and the CASE 2 / CASE 2-fork refusals of R12.
fn check_topology(repo: &git2::Repository) -> Result<(), MergeError> {
    let env: Vec<(std::ffi::OsString, std::ffi::OsString)> = std::env::vars_os().collect();
    merge_core::topology::check_environment(&env)?;
    let classification = merge_core::topology::classify(repo)?;
    let classified = merge_core::topology::read_declaration(repo, classification)?;
    match classified.topology {
        Topology::Local => Ok(()),
        Topology::GitHub(remote) => Err(MergeError::RemoteCaseUnbuilt { remote }),
        Topology::Fork { truth, push } => Err(MergeError::RemoteForkUnbuilt {
            truth,
            push,
            roles: Box::new(classified.roles),
            declaration: classified.declaration,
        }),
    }
}

/// Prints `<reason-id>: <message>` to stderr and returns the exit code —
/// the whole of what an exit 1/2/3 outcome ever prints.
fn report_refused(err: &MergeError) -> i32 {
    eprintln!("{}", err.stderr_line());
    err.exit_code()
}

// ─── land ───

enum VerifyField {
    NotRun,
    Passed(String),
    Failed(String, i32),
    /// R33/R34 — the verify command itself could not be spawned (`bash`
    /// missing, an empty `PATH`, this process's own stderr fd could not be
    /// duplicated). Distinct from `Failed`, which names a REAL exit status
    /// the command itself returned.
    FailedSpawn(String),
}

struct LandReport {
    branch: String,
    repo_path: PathBuf,
    commits_before: usize,
    commits_landed: usize,
    deliveries: Vec<(git2::Oid, String)>,
    prev_base: git2::Oid,
    head: git2::Oid,
    worktree: Option<PathBuf>,
    verify: VerifyField,
}

impl LandReport {
    /// R34: exactly these lines, in this order, one field per line.
    fn print_stdout(&self) {
        println!("landed: {} -> main", self.branch);
        println!("mode: local-ff");
        println!(
            "commits: {} -> {}",
            self.commits_before, self.commits_landed
        );
        for (sha, subject) in &self.deliveries {
            println!("delivery: {sha} {subject}");
        }
        println!("prev_base: {}", self.prev_base);
        println!("head: {}", self.head);
        println!("rollback: {}", self.rollback_command());
        match &self.worktree {
            Some(path) => println!("worktree: left open at {}", path.display()),
            None => println!("worktree: none"),
        }
        match &self.verify {
            VerifyField::NotRun => println!("verify: not run"),
            VerifyField::Passed(cmd) => println!("verify: passed `{cmd}`"),
            VerifyField::Failed(cmd, status) => println!("verify: failed exit {status} `{cmd}`"),
            VerifyField::FailedSpawn(cmd) => println!("verify: failed spawn `{cmd}`"),
        }
    }

    fn rollback_command(&self) -> String {
        merge_core::verify::rollback_command(&self.repo_path, self.prev_base)
    }

    /// R6's exit-4 stderr requirement, ADDITIONAL to the full stdout report.
    fn print_stderr_tail(&self, err: &MergeError) {
        eprintln!("{}", err.stderr_line());
        eprintln!("prev_base: {}", self.prev_base);
        eprintln!("rollback: {}", self.rollback_command());
    }
}

fn land(args: &LandArgs) -> i32 {
    let repo = match open_primary_repo(&args.repo) {
        Ok(repo) => repo,
        Err(err) => return report_refused(&err),
    };

    // R13: topology is the first predicate for every subcommand.
    if let Err(err) = check_topology(&repo) {
        return report_refused(&err);
    }
    // R4: the handle must be the primary checkout.
    if let Err(err) = merge_core::primary::assert_primary(&repo) {
        return report_refused(&err);
    }
    // R14: the trunk must exist, before R15 asks whether the primary is on it.
    if let Err(err) = merge_core::refs::resolve_trunk(&repo) {
        return report_refused(&err);
    }
    // R15: primary is on `main`, symbolic HEAD, clean.
    if let Err(err) = merge_core::primary::assert_on_trunk_and_clean(&repo) {
        return report_refused(&err);
    }

    // R16–R19.
    let preflight = match merge_core::preflight::run(&repo, &args.branch) {
        Ok(p) => p,
        Err(err) => return report_refused(&err),
    };

    // R20–R26. `preflight.branch.short_name()` (F13) — never the operator's
    // `--branch` string — is what every later report line and identity
    // check uses from here on.
    let delivery = match merge_core::shape::decide(
        &repo,
        preflight.prev_base,
        preflight.branch.short_name(),
        preflight.branch.target(),
        preflight.commits_ahead,
        args.message_file.as_deref(),
        args.as_is,
    ) {
        Ok(d) => d,
        Err(err) => return report_refused(&err),
    };

    let deliveries = match delivery_lines(
        &repo,
        &delivery,
        preflight.prev_base,
        preflight.branch.target(),
    ) {
        Ok(d) => d,
        Err(err) => return report_refused(&err),
    };

    // R9(b), revision 2: EVERY successful land moves a ref, so every
    // successful land is warned about — `creates_commit` narrows the
    // commit-hook/gpgsign half to the path that actually calls the commit
    // API. Non-fatal.
    let creates_commit = matches!(delivery, Delivery::Collapse { .. });
    for warning in merge_core::land::hook_bypass_warnings(&repo, creates_commit) {
        eprintln!("not-honoured: {warning}");
    }

    let mut report = LandReport {
        branch: preflight.branch.short_name().to_string(),
        repo_path: args.repo.clone(),
        commits_before: preflight.commits_ahead,
        commits_landed: delivery.commit_count(),
        deliveries,
        prev_base: preflight.prev_base,
        head: delivery.tip(),
        worktree: preflight.worktree.clone(),
        verify: VerifyField::NotRun,
    };

    // R27–R29: steps (1)-(3). A failure here that is STILL exit 1 (the
    // ancestry check or the CAS itself, before anything moved) is reported
    // with no report at all; a failure that is exit 4 (checkout sync,
    // after `main` already moved) prints the full report either way.
    if let Err(err) =
        merge_core::land::fast_forward_main(&repo, preflight.prev_base, delivery.tip())
    {
        return if err.exit_code() == 4 {
            report.print_stdout();
            report.print_stderr_tail(&err);
            err.exit_code()
        } else {
            report_refused(&err)
        };
    }

    // R28 step (4): only for a collapse.
    if let Delivery::Collapse { .. } = &delivery
        && let Err(err) =
            merge_core::land::update_branch_ref(&repo, &preflight.branch, delivery.tip())
    {
        report.print_stdout();
        report.print_stderr_tail(&err);
        return err.exit_code();
    }

    // R32–R33: verify, if given.
    if let Some(cmd) = &args.verify_cmd {
        match merge_core::verify::run(&args.repo, cmd) {
            Ok(outcome) if outcome.passed() => {
                report.verify = VerifyField::Passed(cmd.clone());
            }
            Ok(outcome) => {
                report.verify = VerifyField::Failed(cmd.clone(), outcome.status);
                let err = MergeError::VerifyFailed {
                    command: cmd.clone(),
                    status: outcome.status,
                };
                report.print_stdout();
                report.print_stderr_tail(&err);
                return err.exit_code();
            }
            Err(err @ MergeError::VerifySpawnFailed { .. }) => {
                // R33/R34's fourth `verify:` state — distinct from a real
                // exit status (`Failed` above): `bash` itself never ran.
                report.verify = VerifyField::FailedSpawn(cmd.clone());
                report.print_stdout();
                report.print_stderr_tail(&err);
                return err.exit_code();
            }
            Err(err) => {
                report.print_stdout();
                report.print_stderr_tail(&err);
                return err.exit_code();
            }
        }
    }

    report.print_stdout();
    0
}

/// Oldest-first `(sha, subject)` pairs for whatever is actually landing —
/// the freshly-created collapse commit, or every commit in the as-is range.
fn delivery_lines(
    repo: &git2::Repository,
    delivery: &Delivery,
    prev_base: git2::Oid,
    branch_tip: git2::Oid,
) -> Result<Vec<(git2::Oid, String)>, MergeError> {
    match delivery {
        Delivery::Collapse { commit, subject } => Ok(vec![(*commit, subject.clone())]),
        Delivery::AsIs { .. } => {
            merge_core::shape::commits_oldest_first(repo, prev_base, branch_tip)?
                .into_iter()
                .map(|id| {
                    let commit = repo.find_commit(id).map_err(|source| {
                        MergeError::from_operational("loading a delivery commit", source)
                    })?;
                    let subject = commit
                        .summary()
                        .map_err(|source| {
                            MergeError::from_operational(
                                "reading a delivery commit's summary",
                                source,
                            )
                        })?
                        .unwrap_or_default()
                        .to_string();
                    Ok((id, subject))
                })
                .collect()
        }
    }
}

// ─── delete-branch ───

fn delete_branch(args: &DeleteBranchArgs) -> i32 {
    let repo = match open_primary_repo(&args.repo) {
        Ok(repo) => repo,
        Err(err) => return report_refused(&err),
    };

    if let Err(err) = check_topology(&repo) {
        return report_refused(&err);
    }
    if let Err(err) = merge_core::primary::assert_primary(&repo) {
        return report_refused(&err);
    }

    let receipt = match merge_core::cleanup::predicate(&repo, &args.branch) {
        Ok(receipt) => receipt,
        Err(err) => return report_refused(&err),
    };
    // R48: the carry runs after the predicate answered landed and before any
    // destructive step, so a refusal above modified nothing (R6, exit 1) and a
    // failed carry leaves the worktree and the branch intact.
    let (memory, proof) = match carry_branch_memory(&repo, &receipt) {
        Ok(carried) => carried,
        Err(err) => return report_refused(&err),
    };

    let code = match merge_core::cleanup::execute(&repo, &receipt, proof) {
        Ok(outcome) => {
            // R36/R46: on exit 0, stderr carries `landed-by:` (which tier
            // proved the branch landed), `working-tree:` where uncommitted
            // entries were on `main`, and `ignored-removed:` where ignored
            // content went with the directory. R35's stdout stays exactly
            // the four lines below; none of these is ever on stdout.
            for line in outcome.evidence.stderr_lines() {
                eprintln!("{line}");
            }
            // R35/F13: the resolved identity's canonical name, never the
            // operator's `--branch` string.
            println!("deleted: {}", outcome.branch);
            println!("tip: {}", outcome.tip);
            // A successful delete really did remove the ref — the same
            // recreate line `recover_command`'s `current: None` arm builds
            // for the exit-4 case, shared here via one construction site
            // rather than a second unquoted `format!` (5039 M1).
            let recover =
                merge_core::cleanup::recreate_command(&args.repo, &outcome.branch, outcome.tip);
            println!("recover: {recover}");
            match &outcome.removed_worktree {
                Some(path) => println!("worktree: removed {}", path.display()),
                None => println!("worktree: none"),
            }
            0
        }
        // R37: exit 4 prints NOTHING to stdout — the removed path,
        // `tip:`, and `recover:` all go to stderr instead. NOT symmetric
        // with `land`'s exit-4 shape; that asymmetry is the spec's own.
        // `branch` here is the error's own field — the resolved canonical
        // name `cleanup::execute` captured, never `args.branch`.
        Err(
            ref err @ MergeError::BranchDeleteFailed {
                ref path,
                ref branch,
                tip,
                current,
            },
        ) => {
            eprintln!("{}", err.stderr_line());
            if let Some(path) = path {
                eprintln!("{}", path.display());
            }
            eprintln!("tip: {tip}");
            // R37 revision 2 — the ref's CURRENT value, additional to the
            // stale `tip:` the predicate captured, on a conditional-delete
            // refusal (5039 blocker: the error type had no field for this).
            if let Some(current) = current {
                eprintln!("current: {current}");
            }
            if let Some(recover) = merge_core::cleanup::recover_command(
                &args.repo,
                path.as_deref(),
                branch,
                tip,
                current,
            ) {
                eprintln!("recover: {recover}");
            }
            err.exit_code()
        }
        // R37 steps (1)/(2) failed (#4311): R44's five lines for the state
        // the failure left, `current:` read back after it.
        Err(
            ref err @ MergeError::WorktreeRemoveFailed {
                ref path,
                ref registration,
                subject: RemoveSubject::Branch(ref subject),
                failure,
                ..
            },
        ) => {
            eprintln!("{}", err.stderr_line());
            for line in merge_core::cleanup::worktree_remove_failed_lines(
                &args.repo,
                path,
                registration,
                subject.tip,
                subject.current,
                failure,
            ) {
                eprintln!("{line}");
            }
            err.exit_code()
        }
        Err(err) => report_refused_after_carry(&err, &memory),
    };
    print_memory_lines(&memory);
    code
}

/// [`report_refused`] for a refusal the verb itself makes after the carry ran.
/// R7's exit 1 and 3 assert that nothing was modified (R6), which a carry that
/// wrote contradicts, so such a refusal exits 4 (puck-merge R48): its reason
/// identifier is unchanged, and `written:` lines follow the first line, in the
/// carry's order. A refusal already at exit 4 keeps its own lines.
fn report_refused_after_carry(err: &MergeError, memory: &Harvest) -> i32 {
    let code = err.exit_code();
    if memory.written.is_empty() || !matches!(code, 1 | 3) {
        return report_refused(err);
    }
    eprintln!("{}", err.stderr_line());
    for path in &memory.written {
        eprintln!("{}", written_line(path));
    }
    4
}

/// R48: the carry between a verb's predicate and its destructive steps.
/// `worktree` is the one the predicate located; `policy` is `delete-worktree`'s
/// no-commit case. Returns the report and R35's proof, which the removal step
/// requires.
fn carry_memory(
    repo: &git2::Repository,
    worktree: &Path,
    policy: Option<git2::Oid>,
) -> Result<(Harvest, MemoryCarried), MergeError> {
    let primary = merge_core::primary::workdir(repo)?;
    let carried = memory_carry::carry(&primary, worktree, policy)?;
    Ok((carried.report, carried.proof))
}

/// `delete-branch`'s carry (R48): the branch's worktree when it has one;
/// otherwise there is no store to carry, and the proof is the one for no
/// worktree.
fn carry_branch_memory(
    repo: &git2::Repository,
    receipt: &merge_core::cleanup::DeleteReceipt,
) -> Result<(Harvest, MemoryCarried), MergeError> {
    match receipt.worktree() {
        Some(worktree) => carry_memory(repo, worktree, None),
        None => {
            let proof = merge_core::memory::no_worktree_proof(receipt).ok_or_else(|| {
                MergeError::OperationalFailure {
                    context: "making the proof for a branch with no worktree".to_string(),
                    source: Box::new(std::io::Error::other("the receipt names a worktree")),
                }
            })?;
            Ok((Harvest::default(), proof))
        }
    }
}

/// The carry spec's `memory:` lines, last on stderr — after R36's and R46's
/// lines on exit 0, after R44's on an exit-4 refusal — so R7's first line
/// stays first. Never printed before the reason line, and on stdout never.
fn print_memory_lines(harvest: &Harvest) {
    for line in harvest.merge_verb_lines() {
        eprintln!("{line}");
    }
}

// ─── delete-worktree ───

fn delete_worktree(args: &DeleteWorktreeArgs) -> i32 {
    let repo = match open_primary_repo(&args.repo) {
        Ok(repo) => repo,
        Err(err) => return report_refused(&err),
    };

    // R47 resolves `--worktree` first: the operator's string is the key and
    // is used once, here (F13).
    let worktree = match merge_core::worktree::resolve(&repo, &args.worktree) {
        Ok(w) => w,
        Err(err) => return report_refused(&err),
    };
    if let Err(err) = check_topology(&repo) {
        return report_refused(&err);
    }
    if let Err(err) = merge_core::primary::assert_primary(&repo) {
        return report_refused(&err);
    }

    let receipt = match merge_core::cleanup::worktree_predicate(&repo, worktree) {
        Ok(r) => r,
        Err(err) => return report_refused(&err),
    };
    // R48: the carry runs after the predicate answered landed and before any
    // destructive step. In the no-commit case the trunk's tree feeds its ignore
    // question (H1).
    let (memory, proof) = match carry_memory(&repo, receipt.path(), receipt.no_commit_policy()) {
        Ok(carried) => carried,
        Err(err) => return report_refused(&err),
    };
    let code = match merge_core::cleanup::worktree_execute(&repo, &receipt, proof) {
        Ok(outcome) => {
            for line in outcome.evidence.stderr_lines() {
                eprintln!("{line}");
            }
            println!("worktree: removed {}", outcome.path.display());
            println!(
                "tip: {}",
                outcome
                    .tip
                    .map_or_else(|| "none".to_string(), |t| t.to_string())
            );
            println!(
                "recover: {}",
                merge_core::cleanup::detached_recover_command(
                    &args.repo,
                    &outcome.path,
                    outcome.tip
                )
            );
            0
        }
        // R44 (`delete-worktree`): the first line and four keyed lines, no
        // `current:`; nothing on stdout.
        Err(
            ref err @ MergeError::WorktreeRemoveFailed {
                ref path,
                ref registration,
                subject: RemoveSubject::Detached { tip },
                failure,
                ..
            },
        ) => {
            eprintln!("{}", err.stderr_line());
            for line in merge_core::cleanup::detached_remove_failed_lines(
                &args.repo,
                path,
                registration,
                tip,
                failure,
            ) {
                eprintln!("{line}");
            }
            err.exit_code()
        }
        Err(err) => report_refused_after_carry(&err, &memory),
    };
    print_memory_lines(&memory);
    code
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::fs;
    use std::process::Command;
    use std::rc::Rc;

    use tempfile::TempDir;

    use super::*;

    fn git(dir: &Path, args: &[&str]) {
        let out = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.invalid")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.invalid")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// puck-merge R48, `delete-worktree`, a refusal raised to exit 4 — a clean
    /// detached worktree at `main`'s tip holds an ignored
    /// `.claude/agent-memory/x/n.md` with no primary copy. The carry spec's
    /// `after_apply` hook makes an empty commit in the worktree after the carry
    /// wrote, so the verb's re-read of the worktree's HEAD refuses. The refusal's
    /// own code is below 4 (nothing modified, when the carry wrote nothing); the
    /// verb exits 4. The worktree, its registration and the new commit still
    /// exist, and the primary holds the note.
    #[test]
    fn r48_delete_worktree_raises_a_refusal_after_the_carry_wrote_to_exit_4() {
        let primary = TempDir::new().unwrap();
        let holder = TempDir::new().unwrap();
        let repo = primary.path();
        git(repo, &["init", "-q", "-b", "main"]);
        fs::write(repo.join(".gitignore"), ".claude/\n").unwrap();
        git(repo, &["add", ".gitignore"]);
        git(repo, &["commit", "-q", "-m", "init #1"]);
        let wt = holder.path().join("det");
        git(
            repo,
            &[
                "worktree",
                "add",
                "-q",
                "--detach",
                wt.to_str().unwrap(),
                "main",
            ],
        );
        let note = wt.join(".claude/agent-memory/x/n.md");
        fs::create_dir_all(note.parent().unwrap()).unwrap();
        fs::write(&note, "a note\n").unwrap();

        let committed = Rc::new(Cell::new(None));
        let hook = {
            let committed = Rc::clone(&committed);
            memory_carry::set_after_apply(move |_primary, worktree| {
                let wt_repo = git2::Repository::open(worktree).unwrap();
                let sig = git2::Signature::now("t", "t@example.invalid").unwrap();
                let head = wt_repo.head().unwrap().peel_to_commit().unwrap();
                let tree = head.tree().unwrap();
                let oid = wt_repo
                    .commit(Some("HEAD"), &sig, &sig, "empty #1", &tree, &[&head])
                    .unwrap();
                committed.set(Some(oid));
            })
        };
        let code = delete_worktree(&DeleteWorktreeArgs {
            repo: repo.to_path_buf(),
            worktree: wt.clone(),
        });
        drop(hook);

        assert_eq!(code, 4);
        assert!(wt.exists(), "the worktree was removed");
        assert!(
            repo.join(".git/worktrees/det").exists(),
            "the registration was removed"
        );
        let oid = committed
            .get()
            .expect("the hook ran between apply and check");
        git2::Repository::open(&wt)
            .unwrap()
            .find_commit(oid)
            .expect("the new commit survives");
        assert_eq!(
            fs::read_to_string(repo.join(".claude/agent-memory/x/n.md")).unwrap(),
            "a note\n"
        );
    }
}
