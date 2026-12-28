---
name: stash
description: Write this project's session carrier — a dated snapshot of what only a conversation holds, so the next session starts where this one stopped
allowed-tools: Bash, Read, Write, Glob, Grep
argument-hint: "[optional note on what this session was about]"
---

# Write the session carrier

$ARGUMENTS

Snapshots live in **brain**, not in this repository — written by `brain carrier
write` — and are **never overwritten**. Each one is a full snapshot that supersedes
the last; the newest wins on read. The `SessionStart` hook loads it automatically —
nobody has to be told to.

⛔ **Brain names the file. You do not, and its name is not read.** `brain carrier
write --file <path>` takes a BODY and nothing else — the path's basename is never
parsed, so it does not need to look like anything in particular. Brain stamps the
date from its own clock and computes the next sequence; a second carrier the same
day is `-002`, never a replacement.

⛔ **Never try to "update" an existing carrier.** The diff between consecutive snapshots
is the actual measurement: what a session changed versus what it merely re-carried
forward. `brain carrier
write` cannot overwrite even if asked — every call appends a new snapshot.

## Two paths, different authority

**Explicit — the user or you invoked this command.** Commit the load-bearing edits
first, then snapshot. `Boundary:` is usually `clean`, `Origin:` is `explicit`.

⭐ **Commit as a report, not a request.** Stage and commit the
load-bearing paths with a descriptive message and *show the user
what you committed*. Do not ask permission — uncommitted edits
are invisible to the next session, which is the entire failure
this prevents.

⚠ **Load-bearing is not everything.** Commit work whose loss would cost something —
source, skills, agent definitions, docs, config. Leave scratch, experiments and
half-applied edits uncommitted and **name them in DANGLING WORK** instead. Do not
`git add -A`.

**Automatic — the cadence hook fired.** ⛔ **Commit nothing. Do not stage, do not
commit, do not touch the tree.** Uncommitted work gets *recorded*, not resolved.
`Boundary:` is `mid-task`, `Origin:` is `auto`. Write it and carry straight on — no
announcement, no question to the user, unless the write fails (step 5); not a stopping point.

## What goes in — the whole test

**The next session already has these. Do not duplicate them:** task state (the DB),
commits and merges (`git log`), file changes (`git diff`), permanent decisions
(memory files), project structure and rulings (`CLAUDE.md`).

**Only a snapshot can preserve these. This is the content:**

1. **What the user is thinking about now** — what the user cares about and is waiting on,
   what the user reacted to, what shaped their priorities. Most valuable, completely
   unrecoverable.
2. **Verbal agreements** — decided in conversation, written nowhere. *"Agreed to defer
   X until Y."*
3. **Unfinished threads** — work started that no task tracks.
4. **Live branch and worktree state** — invisible to the next session unless told.

⚠ **If it runs long, that is the diagnosis, not the problem.** Length means derivable
material got in. Cut that, don't cut the four above.

⛔ **Never restate mechanics a command already owns.** Name the command. A
carrier that re-lists a procedure is a partial copy that drifts: re-list the merge steps
without the squash, and the next session follows the list and drops the squash.

⛔ **Absolute dates only.** `YYYY-MM-DD`, never "yesterday" — the reader is in a later
session where relative dates silently mean the wrong day. The validator fails on them.

## Format

```markdown
# Stash: <project> — <YYYY-MM-DD>
**Boundary:** clean | mid-task
**Origin:** explicit | auto

## OPEN QUESTIONS
## POSITION
## NEXT ACTION
## PETER'S CONTEXT
## UNDOCUMENTED STATE
## DANGLING WORK
```

**Every section above is required.** Write `None.` where a section is genuinely empty —
an omitted section cannot be told from a forgotten one, and that is the failure this
format exists to stop.

- **OPEN QUESTIONS** — anything needing the user's ruling, one line each with what it
  blocks. ⭐ It is first because the read hook hoists it to the top of what gets
  injected at session *start*, when there is a session left to act on the answer. A
  question parked at session end reaches the user on their way out and does not get ruled.
- **POSITION** — where the programme stands. Which phase of the umbrella task, what
  just finished, what is next. Two or three lines, and mechanical: name the task id
  and the phase, not a narrative. ⭐ **This is the one section EXEMPT from the test
  above** — it is recoverable from the umbrella task, and every other section is here
  precisely because it is not. Applying the irreducibility test here drops POSITION
  every time, and without it the next session orients off a superseded plan and
  recommends work already ruled wrong. ⛔ Do not delete this section on the grounds
  that it duplicates a task. Duplicating the task is its job.
- **NEXT ACTION** — what the next session does first. One or two lines.
- **PETER'S CONTEXT** — 3-5 bullets, every one unrecoverable from git or the DB.
- **UNDOCUMENTED STATE** — decisions that exist only in this conversation. ⚠ If losing
  this snapshot would lose a decision, that decision was in the wrong place — put it
  in a memory file, a task, or `CLAUDE.md`, and reference it here.
- **DANGLING WORK** — uncommitted edits, unmerged branches, live worktrees, dispatches
  not yet reviewed. Name branches and paths. This is the list the next session must
  **revalidate against live git**, not a guarantee.

## Boundary

`clean` means the session stopped on a work boundary. `mid-task` means it did not.
⚠ **A missing marker reads as UNKNOWN, never as clean** — sessions end on the user's
schedule, not on work boundaries, so the fact that a snapshot exists carries no signal
about the quality of the stopping point. Say it explicitly.

## Steps

1. **Explicit path only:** `git status --short`, commit the load-bearing paths, report
   what you committed. **Automatic path: skip this entirely.**
2. Write the snapshot to a temp file — any path, since brain does not read its name.
3. Validate — and fix the file, not the check:
   `python3 ${CLAUDE_PLUGIN_ROOT}/scripts/stash-check <path>`
4. Commit it into brain: `${CLAUDE_PLUGIN_ROOT}/bin/brain carrier write --file <path>` — read
   the output's `resolved_by` and `repo`/`name` fields before treating the write as done:
   `resolved_by: session` means it landed under the session's recorded LAUNCH root regardless
   of the current working directory; `resolved_by: cwd` means it landed under the current
   working directory's own root. Either way, `repo`/`name` naming somewhere unexpected is the
   signal to stop and check, not to assume it is fine.

   A non-zero exit here can be several structured errors; two of them need specific handling
   rather than a bare retry:
   - `CARRIER_ROOT_NOT_REGISTERED` — this session has no recorded launch root and the current
     directory isn't registered either. Recovery, IN ORDER — try (1) before (2), never jump
     straight to (2): (1) re-run this write from inside the root this session was actually
     LAUNCHED in; if that root is already registered (the ordinary case), nothing else is
     needed. (2) only if this session's writes should resolve there PERMANENTLY, bind it —
     the command the error suggests, run from inside that root, never against the current
     directory. The bind is FIRST-WRITE-WINS with no unbind path, so it is a deliberate,
     permanent choice, not a reflex: registering the CURRENT directory instead (commonly a
     worktree entered mid-session) recreates the exact misfiling this mechanism exists to
     prevent, and it cannot be undone by a later correct bind.
   - `CARRIER_BINDINGS_TABLE_MISSING` — the database lacks a table that carrier writes need;
     nothing was written on this attempt. brain's own message in the error says why: give it to
     the person, who decides what to do, because starting a new database would leave the old
     one's tasks behind. Do not create a new database or move this one on your own.
5. **Explicit path:** tell the user it is written, in one line. **Automatic path:** say
   nothing and resume. **A failed write is the exception on both paths:** tell the user it was
   not written and why.

## Propose-then-stop

⛔ **Proposing a stash is not writing one. Propose it, then STOP.** A stash proposed
and then worked past is worse than never proposing one, because the session keeps
accruing state the snapshot was already scoped against.

⚠ **The exception is the user's own instruction** — *"we'll stash after X"* is a
sequenced go, not a pending question. **The rule bites when you raised it, not when the user
did.** Finishing the turn you are in is fine; starting the next thing is not.
