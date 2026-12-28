---
name: merge
description: Land a finished worktree branch on the trunk, and delete the branch only when the work is closed. Local-only repo — `puck merge land` / `puck merge delete-branch`. GitHub repo — the tool refuses and the by-hand PR procedure applies. Load before "land it", "merge it up", "create the PR", "squash and merge", or any push, PR or branch delete on completed work; a hand-rolled `git merge`, `git push` or `gh pr create` skips the squash, the task-number check and the delete predicate. Puck-only.
---

<scope>

**Puck-only — agents never run this.** A dispatched agent finishes on its branch and reports; landing
is the lead's act.

**This is the only path that lands a branch.** "Create the PR", "merge it up", "land it" all route here.
A hand-rolled `git merge --ff-only`, or `git push` + `gh pr create`, skips the squash, the task-number
check and the delete predicate with no error. ⚠ In a GitHub repo nothing inspects a push; in a
local-only repo a hand landing is at least visible afterwards — it lacks the `puck merge land:` reflog
entry every tool-moved ref carries.

**Two judgments stay outside the tool, and they are the whole of what this skill asks of you.**
Invoking `land` *is* the "this work is done" decision — the tool checks repository state, never whether
the work is right, and *done* includes the security-lens review `Puck.md`'s security-review rule (moved out of
`puck-security-layered`) requires on every change that ships, which nothing here and nothing in the tool checks. And the commit message is
your input — the tool composes nothing, infers nothing from subjects, and lands the file's bytes.

**Landing does not close the work.** The worktree and the branch survive every `land`; `delete-branch`
is its own act, run once nothing further is coming (`P-Worktrees`). **Nor does it owe a plan or spec a
record pass:** status lives in the tracker and history in git.

</scope>

<topology>

**Two cases, and they differ in where truth lives. There is no third.**

| | CASE 1 — local-only | CASE 2 — GitHub remote |
|---|---|---|
| Truth | this repo's `refs/heads/main` | the forge's `refs/heads/<base>` |
| The local trunk | the thing being advanced | a **mirror** of a value computed elsewhere |
| Who lands | `puck merge land` — `<land>` | you, by hand — `references/case-2-github.md` |
| Who tears down | `puck merge delete-branch` — `<delete-branch>` | you, by hand — `references/case-2-github.md` step 6 |
| The gate | after landing, `--verify-cmd` or by hand, per the repo's own instructions | the forge, on its own copy |

**The tool classifies first, on every run, from the target repo's configured remotes, its git config and
its environment** — never from cwd or a flag. Zero remotes and no declaration on `main` → CASE 1, and it
proceeds. One `github.com` remote and no declaration → exit 1 `remote-case-unbuilt` naming the remote and
`<owner/repo>`, nothing modified: that refusal is your CASE 2 classifier — read
`references/case-2-github.md` in full and follow it by hand. **Every other refusal is a STOP and a
hand-back with the `reason-id`; never improvise a procedure for it.** By name: `remote-fork-unbuilt` (two
remotes in the fork shape — no procedure is built), `remote-fork-required` (`main` declares the fork shape
and the remotes are not it), `remote-not-canonical`, `remote-roles-invalid`, `merge-declaration-invalid`,
`git-env-unsupported` (the environment carries a variable that makes git read config the tool does not),
`remote-shape-unrecognised`, `remote-url-userinfo`, `remote-url-unsupported`, `remote-url-unreadable`,
`remote-unenumerable` and `unsupported-remote-host`.

**Which branch is the trunk.** CASE 1: `main`, unconditionally. `trunk-missing` in a repo with **no**
remote is a repository fix, not a hunt for another candidate. With a remote it is a **hand-back**: never
create or rename a branch to `main` to get past it — that walks an agent into `references/case-2-github.md`
on a trunk the forge does not have. CASE 2: the forge's default branch (see the CASE 2 reference), and the
tool still needs a local `main`. ⚠ A
repo's own `CLAUDE.md` may state **posture** — a PR gate, the merge method, whether local merges are
permitted — and it governs there. It may not name the trunk or turn off the fast-forward.

⛔ **Picking the wrong case SUCCEEDS.** A remote-backed repo landed by a local fast-forward forks its
mirror from truth with no error and no warning. The tool refuses CASE 2 so that cannot happen through
it; the by-hand procedure in the CASE 2 reference is what keeps it from happening around it.

</topology>

<land>

**CASE 1 — `puck merge land`. Nothing else lands a local-only branch.** ⚠ A `puck` with no `merge`
subcommand is a deployed binary older than this skill: STOP and get one that has it — do not land by
hand, that is the procedure this tool retired.

```bash
puck merge land --repo <primary-checkout> --branch <branch> [--message-file <path> | --as-is] [--verify-cmd '<cmd>']
```

- **`--repo`** is the primary checkout's absolute root (a linked worktree refuses `repo-not-primary`,
  naming the primary). **`--branch`** is an exact `refs/heads/` name — `--branch MAIN` is
  `branch-not-found`, not the trunk.
- **The primary must be on `main`, symbolic HEAD, and clean** (untracked counts; ignored does not), and so
  must the branch's worktree if one holds it. On `primary-not-on-trunk`, look at why it was parked before
  `git -C <repo> checkout main`.
- **The branch must be ahead of `main` with `main` as its ancestor.** `base-moved` →
  `git -C <wt> rebase main`, then re-run. ⛔ A conflicting rebase is `git -C <wt> rebase --abort` and a
  hand-back to the implementer with the paths — un-aborted, the worktree stays detached mid-rebase for
  every later step.

**Delivery shape — the first judgment, and the tool refuses to make it.**

| Range `main..<branch>` | Flag | Lands |
|---|---|---|
| one commit carrying `#NNNN` | none | that commit, unchanged |
| two or more | `--message-file <path>` | **one** commit — the branch tip's tree, parent `main`, message from the file |
| two or more, each carrying `#NNNN` | `--as-is` | every commit, unchanged, in order |
| two or more | neither | exit 1 `shape-undeclared`, naming the count and both flags |

⛔ **Delivery count is a judgment, not a subject count.** A typed subject does not make a commit a
separate delivery — a branch of four typed commits and one wip can still be one delivery. Collapse when
the branch is one thing; `--as-is` only when each commit is already a clean delivery in its own right.
The tool never infers this from subjects, and no majority-type composition exists anywhere.

**The message file — the second judgment.** Conventional-commit subject; the body says **why**; a task
number (`#` + digits) anywhere, or `message-task-number-missing` before anything moves. The bytes land
verbatim — edge blank lines and trailing whitespace trimmed, lines starting `#` **kept** (a task number
at column 0 is the common shape; `git commit -F` would have eaten it) — and no trailer is added: put the
co-author trailer in yourself. ⚠ Write the file **outside both trees** (the scratchpad): inside either it
refuses as `worktree-dirty`/`primary-dirty`.

**The `Retro:` line.** A commit from an autonomous run carries a body line that is exactly one of
`Retro: security`, `Retro: scope`, `Retro: deviation` or `Retro: routine`; `puck retro draw` reads it. The
first three put the commit in the retro's READ FIRST. `Retro: routine` moves a commit touching a control
path (hooks, agents, canon, specs, settings, auth-like names) into the sampled rest, so tag it only when it
is. Any other text after `Retro:` is not a tag. Untagged, a control-path commit is read in full.

`--as-is` and the single-commit case apply the task-number check to every commit in the range instead
(`commit-task-number-missing`, naming each offending SHA). A single commit lacking its number is
recovered by `--message-file` — re-message it rather than amending in the worktree.

On a collapse the tool also moves `refs/heads/<branch>` to the delivery commit, so the worktree sits on
it clean and takes the next commits. `trunk-moved-during-run` means nothing of yours moved — re-run.

**`--verify-cmd`** runs in `<repo>` under `set -o pipefail` **after** the trunk moved. Red → exit 4
`verify-failed`, **no rollback performed**: read what it reported, then run the printed `rollback:` or
fix forward. Which command — and whether a pre-landing run is also expected — is the target repo's own
instruction.

**Hand back the tool's stdout verbatim** — nine lines (`landed`, `mode`, `commits`, `delivery`,
`prev_base`, `head`, `rollback`, `worktree`, `verify`) on every outcome that moved the trunk, exit 4
included. `rollback:` returns `main` to `prev_base` and leaves the branch alone; `worktree: left open` is
normal — the tool never tears down.

</land>

<stop-and-ask>

Hand back rather than proceeding:

- any exit 3 or 4 from the tool, with its stderr and the printed handle; a `base-moved` whose rebase
  conflicts — abort, report the paths
- The user has said hold on this one; a branch whose *done* you cannot vouch for; an unresolved
  Critical/High from the security-lens review, or a deliberate won't-fix
- any refusal other than `remote-case-unbuilt` that concerns the remotes, the declaration, a role override
  or the environment — `remote-fork-unbuilt` and the other ids `<topology>` names, and `trunk-missing`
  in a repo with a remote
- CASE 2: every STOP named in `references/case-2-github.md`

**Always separately gated, whatever else is green:** force-push, direct push to the trunk, tags, releases
and deploys, PR comments/closes/reopens, and publishing anything outside the repo.

**Report on success.** CASE 1: the tool's stdout, verbatim. CASE 2: as the reference states. Either
way, say whether the worktree was torn down or left open.

</stop-and-ask>

<case-2>

**CASE 2 — GitHub.** On `remote-case-unbuilt`, read `references/case-2-github.md` in full and follow it
by hand — push, PR, rebase-merge, mirror update, teardown. The tool enforces none of it.

</case-2>

<delete-branch>

**Run this when the work is closed — not because a branch just landed.** More to do on the branch: leave
it, leave the worktree, and come back to `<land>` for the next delivery.

```bash
puck merge delete-branch --repo <primary-checkout> --branch <branch>
```

No `--base`; the predicate is keyed on `main`. It refuses before any destructive step — CASE 2, not the
primary, `branch-is-trunk`, checked out in the primary, `branch-not-landed` (neither an ancestor of
`main` nor patch-equivalent to it), `worktree-dirty`. Then it removes
the worktree — registration and directory, **ignored files deleted without asking** (build output such as
`target/`) — and deletes the ref by conditional delete at the tip the predicate proved landed.

It prints `deleted:`, `tip:`, `recover:` and `worktree:`; stderr says `landed-by: ancestry` or
`landed-by: patch-equivalence <M>`.

- **Ancestry** — the tip stays reachable from `main`; the delete discards only the branch's pre-landing
  reflog (the wip a collapse squashed).
- **Patch-equivalence** — a branch rebased onto `main` outside the tool, matched line for line with
  whitespace (stricter than `git cherry`). ⚠ Its own commits are **not** on `main`: `recover:` works
  only until `git gc` prunes them — by default two weeks after each was *written*, not after the delete —
  so run it at once if you need it. Two residuals count as landed: a change later **reverted** on
  `main`, and the same lines inserted into an identical-looking stanza **elsewhere** in the file. Where
  the branch edits a file that repeats a block, read its diff against `main` before deleting.

`branch-not-landed` lists each commit not on `main` as `unlanded` or `whitespace-differs` — ⚠ the second
is a change `git cherry` would call landed, refused on purpose. A merge commit in range refuses
`branch-range-has-merge`. Either refusal is information: read the named commits, always. Take the archive
route below only when the lead holds evidence the content landed under other commits, the session can run
raw git on that tree (a lane cannot), and the tree is clean with its ignored files checked too, since
teardown deletes an ignored file silently. Otherwise raise a by-hand teardown: an unexplained `unlanded`, a
`branch-range-has-merge`, or a lane session.

**Exit 4 `branch-delete-failed`:** the worktree was removed and the ref survived — a commit landed on the
branch between the predicate and the delete, or the ref could not be written. stderr carries the removed
path, `tip:`, `current:` (the ref's value now) and `recover:` — a re-attach
(`git -C <repo> worktree add <path> <branch>`) when the ref survives, a recreate when it is gone. The
branch is not deleted. The no-worktree exception is in `<refusals>`.

⚠ **A `worktree-dirty` refusal here is information, not an obstacle.** Something is in that tree the last
landing did not carry — commit it on the branch and land again, or move it out; never delete around the
refusal by hand, and never reach for `git worktree remove --force`, which deletes it silently.

On that route, keep the tip under `refs/archive/` and remove the tree without force, never around a dirty
one; carry an uncommitted memory note out first. A held tree stays, named in the carrier.

</delete-branch>

<refusals>

**Every refusal puts `<reason-id>: <message>` on stderr's first line** (exit 2's parser usage
errors are the exception — they carry no id). The id is stable and the set is closed; the message
names the recovery where one exists. Read the id, never the number alone:

| Exit | Meaning | Did anything move? |
|---|---|---|
| 0 | landed / deleted, as reported on stdout | yes, as reported |
| 1 | **refused** — a guard on repository state, its git config, or the environment it runs in said no | **no** — no ref, index, working tree or worktree changed |
| 2 | invalid invocation — arguments, a name that is not a branch, a bad message file (the parser's own usage errors carry no id) | **no** |
| 3 | `operational-failure` — I/O, object store, config; the tool could not determine the answer. `worktree-locked` — the tree is held, nothing was removed: hand back, and do not unlock it. `worktree-lock-unreadable` — the worktree's lock exists but cannot be read, so nothing was removed | no completed modification |
| 4 | **modified, then failed** — `checkout-sync-failed`, `branch-ref-update-failed`, `verify-failed` on `land`; `branch-delete-failed`, `worktree-remove-failed` on `delete-branch` | **yes** — stderr names what moved and the recovery |

An exit 1 or 2 means nothing to clean up: fix what the message names and re-run. An exit 4 from `land`
prints the full report on stdout plus `prev_base:` and `rollback:` on stderr, and the trunk is at the
delivery. Exit 3 is inconclusive, not failed — report it with its message.

⚠ **One exit 4 misreports, and it is a known defect:** `delete-branch` on a branch with **no
worktree** whose conditional delete refused exits 4 when nothing was modified. The tell is the message —
it begins `branch-delete-failed: deleting '<branch>' failed` with no `worktree at … was removed` clause.
Read that shape as a refusal: nothing to recover, the branch is intact at the printed `current:`.

Predicates run in a fixed order and the **first** failing one is reported — a CASE 2 repo with a dirty
worktree says `remote-case-unbuilt`, not `worktree-dirty`. Fix one, re-run, read the next.

Warnings are not refusals: `not-honoured: hooks/<name>`, `commit.gpgsign` or `hooks unreadable: <path>`
means the tool ran no hooks and signed nothing.

</refusals>

<retired>

A by-hand CASE 1 landing met in a transcript or carrier — `git cherry`, `reset --soft`, `MERGE_MESSAGE`,
`merge --ff-only`, `ORIG_HEAD`, rebase-and-retry — is retired: `puck merge land` replaced it. Do not
follow it.

</retired>
