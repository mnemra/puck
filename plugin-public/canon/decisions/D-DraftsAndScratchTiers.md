---
name: "D-DraftsAndScratchTiers"
seq: 2
former-id: null
status: "accepted"
date: "2026-08-20"
decision-makers: ["Peter Manahan"]
consulted: ["Puck"]
informed: []
supersedes: []
superseded_by: null
---

⛔ **SUPERSEDED IN PART, 2026-09-08 — this record is landed for its reasoning, not as current
practice.** Decision 2 below rules scratch *"gitignored, never committed."* What actually shipped
under `#3379` is the opposite polarity: `cmd/check-scratch-clean` fails only when the checked-out
branch is `main` and a tracked file exists under `scratch/`, and its own header states that *"a
feature-branch worktree legitimately carries tracked `scratch/` files — that is the point of
committing working files there before they are promoted or removed."* Committing on the branch is
what survives worktree teardown, which deletes an ignored file silently. ⇒ **The current rule is
in `CLAUDE.md`'s layout table; this file's decision 2 is the rejected alternative, kept with its
reasoning per `P-PreserveDecisionSpace`.** The rest of the record — the tier split, the /tmp
incident, the sweep-as-loud-check argument — stands.

# D-DraftsAndScratchTiers: A working file is a draft or it is scratch

## Context

A session wrote an ADR draft into `/tmp` so it could be read before it landed. Peter objected
twice in the same exchange, 2026-08-19: *"also don't keep things in tmp"*, and then *"should
probably have a working directory which can be git committed?"*

The directory being asked for already existed. `scratch/` is tracked in this repo and holds 51
committed files — it was never gitignored. What sent the session to `/tmp` was this repo's own
`CLAUDE.md` layout table, which described `scratch/` as *"Working files. Nothing durable lives
here."* That reads as *do not commit this*, so a session looking for a committable draft home
concludes `scratch/` is not it. **The line was the defect, not the directory.**

A second lane reached the same rule independently and recorded it only in commit messages: it kept a
decision-queue artifact source in the repo rather than `/tmp`, and another commit noted that an
audit's output lived only in `/tmp` while a committed document cited its figure, which is the same
rot the audit was documenting. Two lanes solving one problem in two places with no shared surface is
the duplication signal this record answers.

Peter's two requirements, verbatim, 2026-08-19: *"I would like two things, that there is the
possible of keeping the drafts at least committed once to harvest. if one wanted that. And that
multiple drafts are versioned in someway consistently."*

The mechanism that resolved the design was the maintainer's own recollection, not a proposal: an
earlier setup swept working files to a dated archive. Its property is that
it **refuses** the per-file question rather than answering it. Both lanes had been trying to build
a discriminator good enough to decide each file; nothing is decided per file, so no per-file
decision can be made wrong.

## Decision

**A working file is a version of a durable artifact, or it is not. That question — not its
importance, not whether anything will cite it — decides where it lives.**

1. **A draft is a version of a durable artifact.** It lives beside the artifact it drafts, in a
   `drafts/` subdirectory of that artifact's directory, and it is **committed**. This satisfies
   *committed at least once, to harvest*, and it supplies the deletion story: a draft committed
   once can be deleted later without loss, because git history is the harvest surface.
   Commit-then-delete is safe; never-commit is not.

2. **Everything else is scratch.** ⛔ **SUPERSEDED IN PART — see the note at the head of this
   file.** As drafted: gitignored, never committed, swept at session end. Nothing is
   deleted and nothing is decided per file.

3. **The sweep archive lives in brain, at `archive/<project>/YYYY-MM-DD/`** — project first, then
   date. Peter, 2026-08-20: *"in brain but the archive has project subdirectories."* Brain rather
   than a local directory makes swept files findable from any session; project-before-date makes
   one project's swept history browsable in one place, at the cost of making *what was swept
   across all projects on one day* the awkward query.

4. **The sweep is a check that fails loudly, not a sentence in a standard.** An unswept `scratch/`
   is otherwise a silent failure — no error, no warning, and the next session inherits it with no
   signal. `P-GuaranteeByMechanism` puts that class in the structuralize-on-first-sighting bucket,
   and enforcement by recall has already failed here: the 51 tracked files accumulated exactly
   that way.

5. **Both draft versioning schemes survive, because they answer different questions.**
   Cycle-keyed (`{artifact}_v{X}_pm.md`) answers *which round is this, and whose hand wrote it*.
   Date-keyed (`YYYY-MM-DD-NNN-<slug>`) answers *what was edited on that day, across every
   artifact*. A single scheme collapsing them
   drops one of those queries, and nobody agreed to lose it.
   ⛔ **Which scheme fits where is NOT decided here.** That belongs to `#2971`, which owns the
   versioning question and holds the decomposition behind it.

## Alternatives Considered

- **Fix the `CLAUDE.md` line, keep `scratch/` tracked, change nothing else.** Rejected: minimal,
  and it leaves the per-write judgment call intact. That judgment had already failed once the same
  day, in the direction of `/tmp`.

- **Delete the scratch tier entirely and commit drafts dated beside their artifacts** — no
  ephemeral tier at all. Rejected on a constraint the proposal could not see from outside this
  repo: `cmd/puck/dispatch.rs` (a tool since removed) writes dispatch prompts to
  `{working_dir}/scratch/dispatch-{id}-prompt.md`, and test fixtures assert on that path shape, so
  the directory must survive. Also rejected on fit — a repo where nearly every file is a document
  can do without; this repo ships a build. ⚠ The tidier version of this argument was falsified:
  seven tier-2 files were named that one day's work produced (patch fragments, a captured SHA,
  gate output, a backup, staged task descriptions). Such a repo needs no `scratch/` for lack of
  volume, not because it produces nothing that qualifies. That is a measurement, not a law.

- **Discriminate by "will anything durable ever cite this file?"** — an earlier proposal's test.
  Superseded rather than wrong. It is a judgment made per write, which is the property this record
  set out to remove.

- **Drafts sit loose beside the artifact, with no `drafts/` subdirectory**. Rejected in favour of the
  subdirectory, which keeps an artifact directory readable once a document has been through
  several rounds.

- **Archive inside `scratch/archive/YYYY-MM-DD/`, gitignored and local** — exactly what an
  earlier setup did. Rejected: invisible from any other session or project,
  and it disappears with the checkout.

- **The sweep as a sentence in the standard**, upgraded to a check later once the standard settled.
  Rejected: it is enforcement by recall, and the evidence that recall fails here is the 51 files.

- **Cycle-keyed only**, or **date-keyed only.** Both rejected in favour of keeping the two, on the
  grounds stated in Decision 5 — each collapses a query the other answers.

## Consequences

- **`CLAUDE.md`'s layout line for `scratch/` is wrong and must change.** It is the surface that
  actively misdirects, and it needed correcting under any outcome of this decision.

- **`#3349` already ruled the gitignore on 2026-08-16** — Peter: *"we should gitignore scratch, but
  every file in it needs to either be deleted at session end or moved to a safe location if it is
  referenced, scratch is a temp directory. for interim items."* ⛔ That is cited here as ruled, not
  re-decided. This record sequences under it; it does not consume it.

- ⛔ **The 51 tracked files in `scratch/` need PER-FILE disposition, not a sweep.** Four of them —
  `canon-triage.html`, `g-tier-dispositions.html`, `hook-substrate-proposal.html`,
  `roster-load.html` — are the source for published artifact pages, and deleting one is a **one-way
  door**: the page can never be edited again without recreating the file at that exact path. The
  sweep mechanism this record establishes governs files created from here on; it does not authorize
  clearing the backlog.

- **`scratch/` must keep existing after it is gitignored**, via on-demand creation or a `.gitkeep`,
  because the dispatch machinery (since removed) writes into it. `just package` also refuses today precisely
  because `scratch/` is tracked, so the gitignore unblocks it.

- ⚠ **The sweep's write path into brain is not obviously buildable with today's surface.** Writes
  into brain's file root must go through `brain file` transactions rather than the filesystem, and
  `brain file add` takes content as a **string argument** — a poor fit for sweeping arbitrary
  files, including the HTML and log files already sitting in `scratch/`, and unusable for binaries.
  This may need a new `brain` verb. Named here as a consequence, not designed.

- ⚠ **Which surface carries the fail-loudly check is NOT decided.** Peter parked it: *"we'll define
  it as a standard with a skills or something."* Candidates include a step in `/end-session`, a
  recipe inside `just ci`, a `puck` subcommand, or a hook. Until it is built, the sweep is prose
  and should be described as prose rather than as a guarantee.

- ⛔ **`{artifact}_v{X}_pm.md` is not ratified by this record.** Peter, 2026-08-19: *"my 'standard'
  was a proposal in absence of hearing anything better. so it is open."* It is applied and landed
  at `5728047`; applied is not ratified, and Decision 5 keeps it live as one of two schemes rather
  than adopting it.
