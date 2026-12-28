---
name: end-session
description: Close out the session — work committed, finished work landed on main, nothing loose, running work named by a hook's verdict — then write the carrier last
allowed-tools: Bash, Read, Write, Edit, Glob, Grep, Skill, ListAgents
argument-hint: "[optional note on what this session was about]"
---

# Close out the session

$ARGUMENTS

⭐ **This is not `/stash` with extra steps.** `/stash` writes the carrier. This gets the tree
somewhere worth carrying *from*, and then calls it. **The carrier is the last step, never the
whole of it.** Run this before an `/exit` or a restart.

## The end state this works toward

- **`main` is clean and was never committed to directly.** Work reaches it by landing a branch,
  never by a commit made on it. ⚠ A landing is not a direct commit — it is the shape the
  no-direct-commit rule exists to *require*.
- **Finished work is landed, squashed per delivery.** ⭐ **This is trunk-based development.**
  Commits sitting on a branch are landings that never happened; the lossy end-of-branch squash
  that follows is the accumulated cost of them.
- **The primary checkout is on `main`** — whether or not anything landed.
- **Nothing uncommitted, or the branch stays.** A *dirty* tree is the defect, because the next
  session cannot see it. Uncommitted work is the reason a branch survives the close: it is not
  done, so it does not land, so the branch it lives on is kept.
- **A pending restart is stated as pending**, not left to be discovered.
- **Nothing is left running, or the close says what is.** A hook prints the harness's own list
  of background tasks under the closing message for the user; you never certify it.
- **The carrier is written and validated.**

## Steps

**0. Read what runs, and stop launching.** ⚠ From here launch no agent or job unless the user asks
in a later message (unenforced: nothing prevents it, so this is prose you hold). The gate runs of
steps 3 and 7 are exempt: they validate this close's own work. Then take stock with `ListAgents`
for subagents and your own record of the shells you started. ⛔ `ListAgents` does not list
shells: one you forgot is first named by the Stop hook's verdict, which reaches the user, not you.

Give each one a written disposition, and record it in the carrier's DANGLING WORK:

- *wait*, the default: end the turn naming it. The notification that follows resumes the close.
- *stop*, only when the user said they are shutting down or the work cannot finish. ⛔ A stop discards
  anything the agent has not written or reported, and nothing reports it later, so it goes to
  the user first, naming what is lost, unless the user already said they are shutting down. Then `TaskStop`
  it, and commit any partial work by path on its own branch, or name the worktree and what is
  uncommitted. Look for processes it left with `lsof -d cwd` filtered by the worktree's path (it
  also serves a removed worktree). ⚠ Stop only a process you can attribute to this agent; name
  the rest. DANGLING WORK names what was lost.

**1. Read the tree.** `git status --short`, `git branch --show-current`, `git worktree list`.
Read all three — a stray worktree is invisible to the first two. ⚠ `git worktree list` tells you
a worktree exists, never that it holds commits nobody else has; check each one's branch against
the trunk.

**2. If HEAD is `main` and anything needs committing, branch first.** Branch *before* the
commit, not after. ⛔ A commit landed on `main` and then moved leaves a reflog entry and a
moment where `main` carried unreviewed work; branching first means it never did.

**3. Commit the load-bearing paths.** Same boundary `/stash` draws, for the same reason:
commit work whose loss would cost something — source, skills, agent and command definitions,
docs, config. Leave experiments and half-applied edits, and **name them in the carrier's
DANGLING WORK** instead. ⛔ Never `git add -A`. `scratch/` is judged separately, file by file, in
step 4.

⭐ **Commit as a report, not a request.** Show what you committed. Do not ask permission —
uncommitted edits are invisible to the next session, which is the whole failure this prevents.

⭐ **This step is where deliverability is decided, and it is the only place it is decided.**
If the work cannot be committed, it is not done. What you commit here is a delivery, and step 5
lands it without re-asking the question.

⛔ **Committing as done asserts the work was validated in this tree — and what that takes depends
on what changed.** A prose edit needs the checks that read prose; a change to code needs the code
gate; a change to a control surface needs the tests that cover it. Scale it to the change, run it
here in the worktree, and **say what you ran**. ⚠ An unvalidated commit is not a smaller delivery,
it is a landing made on hope, and it is indistinguishable from a validated one afterwards.

**4. Sweep `scratch/`.** Every file in it gets exactly one of three outcomes: **moved to where
it is kept, removed, or carried on the open branch** — and a carried file is named in the
carrier's DANGLING WORK (`D-ScratchFileHandling`, ruling 5). Carrying is bounded: it ends before
the branch leaves the machine (ruling 6, below).

⭐ **Where a kept file goes is decided HERE, not in canon.** It goes into this repo if it belongs
in the repo, and into the installation's shared reference store if it does not. That routing is
an operational fact about an installation, and the canon record that governs `scratch/` ships
into arbitrary repositories where it would be wrong. ⛔ Reach that store the way this project's
own instructions say to — name the destination by role, never by path.

⛔ **The per-file judgment IS the step.** A blanket `rm -rf scratch/*` performs the ruling's
letter and destroys what the ruling exists to preserve. Ask of each file: does anything
reference this, or would its loss cost something? If yes it moves; only then does the rest go.

⚠ **LIST THE DIRECTORY — a clean `git status` proves nothing here.** The record rules `scratch/`
never gitignored, in any repository, but a repository may lag that ruling, and you cannot tell
which case you are in from a clean status. Where it IS still ignored, an unswept directory looks
exactly like a clean tree and step 1's read will not surface it; where it is NOT, the files show
as ordinary dirt. ⛔ Listing is the instruction in both cases — inferring from a status read is
wrong in one of them, and nothing tells you which.

⚠ **List the session scratchpad too, if the harness gave you one** — its path is in the system
prompt's environment section. A file there that a task, commit, carrier or durable doc cites, or
that the next session will need, moves into `scratch/` so the per-file judgment covers it; the rest
may be left, since it vanishes with the machine's temp directory. A file usually becomes important
after it was written, so where it was written says nothing about whether it matters.

⛔ **This step runs BEFORE the branch leaves the machine, and the order is load-bearing** —
before the landing where the repository has no remote, before the push where it has one
(`D-ScratchFileHandling`, ruling 6). A commit means the work is done, so the files backing it are
done too — or done for now, which is the same disposition. Sweeping after the landing is sweeping
too late; in a repository with a remote, sweeping after the push has already published the files.

⛔ **A tracked `scratch/` file can block the landing** — where the repository gates on it, the
trunk gate rejects the merge. Give each file its outcome now, or leave the branch unlanded and
name it in DANGLING WORK. ⚠ Working files are COMMITTED on the branch so they survive a worktree
teardown: tracked is the normal state while the work is open, and only the trunk must carry none
of it. The sweep runs before the branch leaves the machine either way.

⚠ **This step is a checklist item, not a mechanism.** It fires only on a deliberate close; a
session that is killed or abandoned never reaches it and leaves `scratch/` full with nothing
reporting it. Named here rather than left to be discovered.

**5. Land this session's work on `main`.** Invoke the `merge` skill and let it do the landing.
⛔ Do not hand-roll `git merge`, `git push` or `gh pr create` — that drops the squash, the
task-number check and the delete predicate, and it lands with no error and no signal.

⭐ **Land by default, and do not re-assess whether the work is safe to land.** That question was
answered in step 3, and answered on evidence: the work was validated in the tree that holds it.
That is what the worktree is *for* — the isolation is where the work gets proven, so the landing
carries the proof rather than a hope. Deciding it twice is how a landing turns into a judgment
call, and a judgment call is how unlanded commits accumulate.

⚠ **Where the project's gate cannot run in a worktree at all, that evidence does not exist.** The
commit was made and nothing exercised it, which makes step 7 the *first* real check rather than a
second one. Land anyway, say so plainly, and read step 7's result as the one that counts.

⚠ **Scope is this session's work.** A branch some earlier session left behind is not this
command's to land — name it in DANGLING WORK.

⚠ **Landing does not close the work.** The branch and its worktree survive a landing; deleting
them is a separate act, run when nothing further is coming (`P-Worktrees`).

**6. Return the primary checkout to `main`** — whether or not anything landed. A session that
ends parked on a worktree branch hands the next one a checkout that looks like the middle of
something.

⭐ **Uncommitted work means the branch is kept.** Work that could not be committed is not done,
so it does not land, and the branch holding it stays — named in DANGLING WORK. That is a
different reason from the one in step 5: a branch also survives while the *work* continues, with
everything committed and landed. Either way the primary returns to `main`.

⚠ **Nothing counts how often this happens.** A tree that stays uncommitted session after session
looks identical, at every individual close, to one that is merely paused.

**7. Run the project's verify command and say what it reported.** Find it rather than assume
it — a justfile recipe, a make target, a package script, a CI config. ⚠ **Report, do not refuse
to stop.** A red is information the carrier must hold; refusing to stop strands the session in
the exact state this exists to clear. ⛔ And do not claim green from an earlier run: either it
ran at this HEAD or you say it did not.

**8. State the restart gap.** If anything was installed or any agent, skill, command or rule
definition changed this session, **the running session is not running it** — those load once,
at session start. Say so plainly, with the version if there is one.

⛔ **This is the step that keeps failing**: an install prints a restart notice, and the notice
is carried past. An install is not a deployment until a session boots on it.

**9. Check for work you started and never read.** Background agents, dispatches, long-running
jobs. Read every finished-but-unread result now; an unread result is lost at exit. ⛔ Naming is
no disposition for anything still running: it has the disposition step 0 gave it.

**10. Reconcile the tasks you touched.** Every task this session opened, advanced or finished
carries a status that says so. ⛔ A stale `open` on finished work costs more than an unfiled
task — the next session re-opens work that is already done, and trusts the record while doing
it.

⚠ **This step runs anywhere, and that is not an assumption.** `brain` ships in this plugin's
`bin/`, which the harness puts on PATH, so it resolves in every project the plugin installs
into — the same guarantee `puck` has. Do not skip it on the theory that it is machine-local.

**11. Write the carrier — last.** Invoke `/stash`. ⛔ Do not restate what it owns: not the
format, not the sections, not the validator. It is a command; call it.

⭐ **Then the closing message, which makes no stoppable claim.** Say what was done and what is
still running, never that it is safe to stop. Its last line, alone, is exactly:

`Stop hook verdict below. No verdict line below means unverified.`

⛔ That line ends the close for the Stop hook, so write it in a closing message and nowhere
else: written early, later launches get no verdict. Step 11 stays the last step that writes.

## What this command must never do

- ⛔ **Commit on `main`.** If that is the only option, stop and say why rather than doing it.
- ⛔ **Land by hand.** The `merge` skill is the only path that lands; a raw `git merge` or
  `gh pr create` goes around the squash, the task-number check and the delete predicate.
- ⛔ **Commit indiscriminately.** The judgment in step 3 is the point of the step; `git add -A`
  discards it and commits whatever happened to be lying around.
- ⛔ **Blanket-delete `scratch/`.** Ruling 5 has three outcomes per file and `rm -rf` collapses
  them to one. A file nothing referenced is cheap to lose; the one backing a published page is
  not, and they sit in the same directory.
- ⛔ **Call the close stoppable, or say work "will report to the next session".** Nothing
  reports after the session's process ends; the hook's verdict line is the only statement of
  what is running. (An agent does survive `/clear`.)
- ⛔ **Report a clean stop it did not achieve.** A step that could not be completed is named as
  incomplete. A stop that says "all clear" while a worktree holds uncommitted work is worse
  than no stop at all, because the next session trusts it.
