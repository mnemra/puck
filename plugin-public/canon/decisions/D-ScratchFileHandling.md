---
name: "D-ScratchFileHandling"
statement: |
  This record governs `scratch/` at the root of the tree the session is rooted
  in — for a session in a worktree that is the worktree's own root, not the main
  checkout's — and disposes of nothing outside it.
  `scratch/` holds working files: material bound for a durable home it is not
  ready for yet. Writing a file there is the session's own declaration; nothing
  outside that session reclassifies it.
  The per-session scratchpad the harness names may hold disposable material
  only: single-use scripts, intermediate output. A file there that a task,
  commit, carrier or durable doc cites, or that the next session will need,
  moves into `scratch/` when the citation is written. No other path outside the
  session's own project root is a working directory.
  `scratch/` is never gitignored, in any repository. It is committed on the
  branch the work happens on, and never lands on `main`.
  Every file in `scratch/` gets exactly one of three outcomes: promoted to where
  it is kept, removed, or carried on the open branch. A carried file is named in
  the session carrier.
  Carrying ends before the branch leaves the machine: before the landing where
  the repository has no remote, before the push where it has one. Session end
  reviews `scratch/`; it is not the deadline.
last-modified: "2026-09-27"
last-reviewed: "2026-09-27"
reviewed-by: "Peter Manahan"
seq: 2
former-id: null
status: "accepted"
date: "2026-08-16"
decision-makers: ["Peter Manahan"]
consulted: ["Puck", "Sage", "DaVinci"]
informed: []
supersedes: []
superseded_by: null
---

# D-ScratchFileHandling: `scratch/` holds working files, committed in the worktree and never on `main`

## Context

A session wrote an ADR draft into `/tmp` so it could be read before it landed. Peter objected
twice in the same exchange, 2026-08-19: *"also don't keep things in tmp"*, and then *"should
probably have a working directory which can be git committed?"*

The directory being asked for already existed. `scratch/` was tracked in this repo and held 51
committed files — it was never gitignored. What sent the session to `/tmp` was this repo's own
`CLAUDE.md` layout table, which described `scratch/` as *"Working files. Nothing durable lives
here."* That reads as *do not commit this*, so a session looking for a committable working home
concludes `scratch/` is not it. **The line was the defect, not the directory.**

**Drafts are out of scope, ruled 2026-08-20.** A draft is far narrower than any written artifact had said — *"a working version of a
durable artifact where the director is actively reviewing and editing"*, of public documents
(such as articles), and explicitly not agent output, since *"source code reviewed
by warden doesn't qualify."* Drafts became a project-scoped decision stored in the shared reference
store, and *"the general one is only about scratch"*. ⛔ That project-scoped record is **not
written and is not cited anywhere in this file.** ⚠ The narrower definition also dissolves the code
and research holes under ruling 1 by a second, independent route — code was never a draft — which
is why the catch-all was reachable at all: the definition upstream of it was already too wide.

**What `scratch/` is for, ruled 2026-08-25.** Peter, in his own words: *"that may eventually go into brain or the repo but
aren't yet ready. ie working files"*, and *"commiting working interim files is good practice, but
in main, scratch should not even exist as a directory."* ⇒ `scratch/` holds **working files** —
material bound for a durable home it is not ready for yet. That is a *destination-class*, not a
routing instruction: the record names what the material is, and where a promoted file actually
goes is decided where the sweep happens, not here. ⛔ **This is the opposite of the tmpdir framing
this record carried earlier the same day**, and the reversal is deliberate — the superseded
tmpdir ruling is in *Alternatives Considered*, with the measurement that reversed it.

**Per-ruling rationale and anchor.** One entry per ruling in `## Decision`, in ruling order.

- **Ruling 1 — this record disposes of nothing outside `scratch/`.**
  - **Why.** The first attempt at this record stated a partition — *a working file is a version of
    a durable artifact, or it is scratch* — whose second half was a catch-all: *"Everything else is
    scratch."* Peter found three holes in it in minutes, and all three were the same hole. A
    research brief is durable but is not a version of anything; a new `.rs` file is not a version
    of anything (*"what happens with code? forge writes files all the time, and they wouldn't be
    drafts"* — demonstrated live, an agent was creating `cmd/puck/canon.rs` during the same
    exchange); and a temp file that becomes referenced had no promotion path. Each fell into the
    catch-all and was swept. The ruled fix was to invert the polarity: *"be specific about temp
    files, drafts and not specific about any other file"*, then *"ie invert it."* An enumerated
    scope costs nothing when it omits a case — the file stays where it already was. A catch-all
    costs the file, and that loss does not come back.
  - **Anchor.** `V-Reversibility`: *"Changes that have no mitigation path either way are flagged as
    load-bearing irreversibles, not blocked."* A catch-all applies an irreversible act to files
    nobody enumerated, so no mitigation path was ever named for them and nothing flagged the
    exposure. Fencing the governed set keeps the irreversible act opt-in. Reinforced by
    `P-MinBlastRadius` — *"a change reaches as far as the architecture lets it"* — which is exactly
    what a catch-all lets it do.
  - ⚠ **Ruling 1 fences DISPOSITION, not placement, and that is why ruling 3 is not a
    contradiction of it.** Nothing outside `scratch/` is swept, moved or deleted by this record;
    where a session *writes* a working file in the first place is a separate question, and rulings
    2 and 3 answer it. Read the two together: a `.rs` file already on disk is untouched, and a
    file in the harness scratchpad is never swept by this record — ruling 3 *moves* it into
    `scratch/` when something cites it, and only then does it enter the governed set.

- **Ruling 2 — placement declares, it does not settle.**
  - **Why.** The predecessor ruling said a file goes in `scratch/` when the session *"does not
    intend to keep it"* and that *"placement is the whole declaration"*. The intent behind that was
    right and survives: **nothing outside the session that wrote a file reclassifies it** — the
    session holds the context about what the file is for, and no later sweep, agent or process
    acquires that context by reading a path prefix. What it overshot was making placement settle
    disposability *forever*, which foreclosed the promotion path — the half `#3349` ruled, and the
    half the rejected 2026-08-20 draft had already dropped once, and the predecessor's own scope
    wording — *"a working file the session does not intend to keep"* — is where the second loss
    hid. It also left the record self-contradictory: if placement settles disposability,
    ruling 5's keep-branch was dead prose.
  - **Anchor.** `P-GuaranteeByMechanism`, the boundary clause: *"A judgment-laden discipline (a
    taste call, an intent check) has no loud-failing mechanism to carry it; forcing one produces a
    check that fires on the wrong thing... This is mechanism over convention, not mechanism over
    judgment."* Whether a working file is ready for its durable home is a readiness judgment. The
    predecessor ruling tried to mechanize it by making a path prefix final, which is precisely the
    false mechanism that clause names — the path can be computed, the readiness cannot. The
    no-outside-reclassification half anchors to `V-Reversibility`, same clause as ruling 1: a
    process that reclassifies another session's working file performs an irreversible act without
    the context that would have named a mitigation path for it.

- **Ruling 3 — the harness scratchpad holds disposables only; a cited file moves into `scratch/`;
  no other path outside the root is a working directory.**
  - **Why.** Amended 2026-09-27. As first ruled on 2026-08-19, `/tmp` was not a working directory
    at all — that form and the reason it lost are in *Alternatives Considered*. Peter, 2026-09-27:
    *"i don't have a problem with claude using /tmp if that is the cli, but i don't want to leave
    important files there."* The harness hands every session a scratchpad under the system temp
    directory, names it in the system prompt, and directs disposable output there; the flat ban
    contradicted that instruction on every dispatch, for files nobody would ever cite. The
    2026-08-19 objection was never to the directory — it was to an ADR draft that a durable record
    would cite being left where nothing survives — so the line moves from *where the file is* to
    *whether anything cites it*. A file usually becomes important after it was written, which is
    why the move happens when the citation is written rather than at write time, and why
    `/end-session` step 4 lists the scratchpad as the backstop (`ea87898`, 2026-09-27, `#3705`).
  - ⚠ **The criterion is a deliberate proxy.** *Important* is not observable at write time or by
    a later reader; *cited by a task, commit, carrier or durable doc, or needed by the next
    session* is checkable by anyone holding the words, and it is strictly wider than the case that
    hurt — the 2026-08-19 draft was cited before it was lost.
  - **Anchor.** `D-ProjectIsARepo`, decision 2: *"The project a session belongs to is derivable
    from `cwd`, not declared."* That fixes which `scratch/` the word names and which root the
    fence is drawn around, regardless of what the file is about or where it is destined. The
    cited-file half is `P-PreserveDecisionSpace`: a provenance fact is *"copied verbatim from its
    source; never reconstruct it from a fragment"*, and a record citing a file that does not
    survive the session has no source left to copy from — the 2026-08-19 reason, unchanged, and
    the reason the amendment keeps every cited file out of the scratchpad. The disposable half is
    `V-Consistency`, whose statement binds *"against established external convention"*: the
    scratchpad is the harness's own convention for disposable output, and a fence that departs
    from it is a divergence the value requires a written reason for, which the flat ban never
    had for uncited files. The proxy is `P-GuaranteeByMechanism`'s boundary — *"where a violation
    can be computed, enforce it; a taste or intent call stays a reviewed judgment"*: whether a
    file *matters* is a judgment, whether it *is cited* is computable, and the ruling binds on the
    computable one.

- **Ruling 4 — `scratch/` is never gitignored, in any repository; it is committed on the branch,
  and never lands on `main`.**
  - **Never gitignored, in any repository — made explicit 2026-09-27.** The measurement below is
    a property of `git worktree remove`, not of one repository, so the ignore is wrong wherever
    worktrees are the standard. Anchor: `P-Worktrees`, whose
    statement carries the same finding as a directive — *"Commit working files in the worktree
    while the work is open — teardown deletes an ignored file silently, so tracking is the only
    thing that survives it"* — and `V-Consistency`: *"The same problem gets the same shape —
    within a surface, across surfaces, across projects"*; an ignored `scratch/` in one repository
    is a divergence with no written reason, which that value names as the defect.
  - **Why, and this is a measurement rather than a preference.** The predecessor ruling gitignored
    `scratch/`. Measured 2026-08-25 on `#3379`: `git worktree remove` **deletes a gitignored file
    with `rc=0` — no refusal, no warning** — while an *untracked* file in the same position makes
    it refuse. ⚠ *Reasoning offered, not a second measurement:* the two cases diverge because the
    command's refusal predicate covers untracked and modified content and not ignored content —
    stated from knowledge of `git worktree remove` and not re-checked in this dispatch. **The
    reversal rests on the measurement, not on that reading.** ⇒ Ignoring `scratch/` converted a
    loud refusal into a silent deletion, **on the standard path**, because *"working in worktrees
    is our standard"* — every piece of work happens in one. Committing is the only thing that makes
    a working file survive its worktree. **Every other mention of the worktree-teardown detector in
    this file refers back to this measurement.**
  - **Anchor.** `P-Worktrees` and `V-Reversibility`. `P-Worktrees` states the standard this ruling
    has to survive — *"All code work happens in worktrees"* — and its anti-example is this
    failure's near relative: *"Stashing a working tree, checking out a branch to verify its tests,
    and stash-popping back — silently lost working-tree deltas have happened this way."*
    `V-Reversibility`: *"what matters is that a path exists and was named before commit."* For a
    file inside a worktree, the commit **is** the mitigation path; an ignored file has none, and
    the teardown that destroys it exits `0`.
  - ⛔ **`P-MainProtected` was considered as the anchor for the never-lands-on-`main` half and
    rejected.** Its own scope clause reads *"this principle binds repos with a remote main branch
    under protection; early-development repos with no remote yet follow their own workflow rules"*,
    and it governs *what gates a merge*, not what a branch may carry into `main`. The two were
    conflated once already in this repo on 2026-08-20, and the wrong anchor made a workaround read
    as canon-ruled. Recorded so the next author does not re-reach for it.

- **Ruling 5 — three outcomes per file: promoted, removed, or carried.**
  - **Why there is a third outcome.** A file still being worked on at a session boundary is neither
    kept (it is not ready for a durable home) nor removed (that destroys it). Two outcomes had no
    slot for it, and the contradiction surfaced in the very surface that performs the sweep:
    `/end-session` step 3 tells a session to name half-applied edits in the carrier's DANGLING WORK
    while step 4 offers two outcomes only. **Carried** is that third outcome. It is safe here in a
    way it was not before, because the file is committed on the branch: Peter, 2026-08-25 —
    *"doesn't have to be long lived, the worktree exists as long as the work on it isn't closed."*
    And it is bounded, because carrying cannot outlive a landing.
  - **Anchor.** Peter, `#3349`, 2026-08-16 (*"every file in it needs to either be deleted at
    session end or moved to a safe location if it is referenced"*), re-stated independently
    2026-08-25. The promote-before-remove ordering anchors to `V-Reversibility`: *"what matters is
    that a path exists and was named before commit."* Removal is irreversible, so promotion is
    named first. The third outcome anchors to the same clause from the other side — forcing a file
    that is not ready into promote-or-remove makes removal the only honest branch, and that is an
    irreversible act taken to satisfy a deadline rather than a decision.

- **Ruling 6 — carrying ends before the branch leaves the machine; session end reviews but is not
  the deadline.**
  - **Before the branch leaves the machine — made explicit 2026-09-27.** The landing was the
    deadline because it was the first point a `scratch/` file could reach somewhere it does not
    belong. In a repository with a remote that point comes earlier: a pushed branch in a public
    repository publishes its `scratch/` files even though they never reach `main`, and a push
    cannot be recalled. Peter asked for one rule, *"consistent and simple"*: the sweep happens
    before the branch leaves the machine, and the landing and the push are where that boundary
    sits in the two repository shapes. Anchor: `V-Reversibility`, which names *"a human gate
    before irreversible publication"* as a standing instance of a mechanism that earns its cost —
    the sweep is that gate for working files; `V-Consistency`, *"the same problem gets the same
    shape ... across projects"*; and `V-Simplicity`, *"the smallest mechanism that solves the
    problem"* — one deadline stated by property, not one per hosting arrangement.
    ⚠ **In a repository with a remote this shortens the carry window**: carrying ends at the
    first push, which may come well before the landing. A session that stops mid-task there
    cannot push its branch as a backup while `scratch/` holds a carried file.
  - **Anchor.** `P-GuaranteeByMechanism`, the structuralize clause: a recurring, mechanically
    detectable error is *"retired by an alias, hook, default, or lint that makes the error
    impossible or self-correcting — not restated as prose, because prose depends on recall."*
    **The deadline is carried by a mechanism, not by the carrier entry.** `git ls-files scratch/`
    returning empty on `main` is a computable predicate, and wiring it into `just ci` is what makes
    carrying impossible past a landing. ⚠ The carrier entry required by ruling 5 is *visibility
    while the branch is open*, and it is a checklist step that depends on recall — naming it as the
    forcing function would be the DF1 shape this canon rejects. Session-end review is the same
    class and is labelled the same way; ruling 2's boundary clause is why that is acceptable for a
    review step and not for the deadline.

## Decision

**This record governs `scratch/` at the root of the tree the session is
rooted in.**

1. **This record disposes of nothing outside `scratch/`.** A file anywhere else is never
   classified, swept, moved, archived or deleted by anything ruled here.
2. **`scratch/` holds working files** — material bound for a durable home it is not ready for
   yet. Writing a file there is the session's own declaration that it is working material;
   nothing outside that session reclassifies it.
3. **The per-session scratchpad the harness names may hold disposable material only** —
   single-use scripts, intermediate output. A file there that a task, commit, carrier or durable
   doc cites, or that the next session will need, moves into `scratch/` when the citation is
   written. No other path outside the session's own project root is a working directory.
4. **`scratch/` is never gitignored, in any repository. It is committed on the branch the work
   happens on, and never lands on `main`.**
5. **Every file in `scratch/` gets exactly one of three outcomes: promoted to where it is kept,
   removed, or carried on the open branch.** A carried file is named in the session carrier.
6. **Carrying ends before the branch leaves the machine** — before the landing where the
   repository has no remote, before the push where it has one. Session end reviews `scratch/`;
   it is not the deadline.

## Alternatives Considered

These are not reconstructed. The design exchange is on `#3379`'s activity log (entries 4852,
4853, 4855, 4856, 4862, 4871, 4924, 4925, 4926, 4928, 4929, 4935, 4936, 4937) with reasoning and
evidence attached.

- ⛔ **`/tmp` is not a working directory, and neither is any path outside the session's own
  project root.** **This was ruling 3, verbatim, from 2026-08-19 until 2026-09-27.** It came
  from Peter's two objections that day — *"also don't keep things in tmp"* — after an ADR draft
  written to `/tmp` had to be read before it landed, and it was right about the file that
  prompted it: a durable record citing a file that does not survive the session has no source
  left to check it against. **That reason still holds and is why the amended ruling keeps every
  cited file out of the scratchpad.** It lost as a flat ban because the harness itself hands
  every session a scratchpad under the system temp directory and directs disposable output
  there, so the ban contradicted the tool on every dispatch for files nobody would ever cite —
  Peter, 2026-09-27: *"i don't have a problem with claude using /tmp if that is the cli, but i
  don't want to leave important files there."* ⚠ The narrowing is on *which files*, not *which
  directory*: a `/tmp` path the agent chooses itself is not the scratchpad the harness names,
  is still outside the root, and is still not a working directory.

- **Fix the `CLAUDE.md` line, keep `scratch/` tracked, change nothing else.** Rejected:
  minimal, and it leaves the per-write judgment call intact. That judgment had already failed
  once the same day, in the direction of `/tmp`.

- **A partition — *a working file is a version of a durable artifact, or it is scratch*.**
  Rejected on polarity, and this is the rejection that shaped ruling 1. Its catch-all defaulted
  every unanticipated file into the destructive bucket; the three holes it produced are under
  ruling 1's rationale. ⚠ The partition was not a careless draft — its stated virtue was that it
  *refuses* the per-file question, which is a real property. It was rejected because it bought
  that property by making the destructive branch the default.

- ⛔ **`scratch/` is a gitignored temp directory, emptied every session, two outcomes per file.**
  **This was the ruling this record carried from `c95100a` until it was reversed later the same
  day**, and it is kept here in full because it lasted one day and someone will want to find it.
  As first ruled, 2026-08-16 (`#3349`): *"we should gitignore scratch, but every file in it needs
  to either be deleted at session end or moved to a safe location if it is referenced, scratch is
  a temp directory. for interim items."* Restated 2026-08-25: *"keep files in scratch, but move
  them out and gitignore scratch, scratch is your tmpdir, always cleanup at session end and either
  move the files we want to keep or remove them. they can be moved into brain as reference if they
  don't belong in the repo."* ⚠ **Only the gitignore-and-tmpdir half is rejected** — the relocation
  half of the second quote stands and is ruling 5.
  Its virtues were real: an ignored directory cannot dirty a tree, cannot block `just package`,
  and needs no per-session commit. It was rejected on three counts, in order of weight. **(a)**
  `git worktree remove` deletes an ignored file at `rc=0` and refuses on an untracked one, so the
  ignore silently disarmed the only loud detector on the path every piece of work takes — the
  measurement is under ruling 4's rationale. **(b)** *Temp directory* is the wrong description of
  the contents — Peter, 2026-08-25: *"that may eventually go into brain or the repo but aren't yet
  ready. ie working files"*, and *"commiting working interim files is good practice."* **(c)** Two
  outcomes had no slot for work in progress, which forced a not-ready file toward removal at every
  session boundary.

- **Two outcomes, promoted or removed, with no carry.** Rejected 2026-08-25. It is the shape
  `#3349` states and it is correct *at a landing*; as a rule for every session boundary it makes
  a session that stops mid-task choose between shipping something unready and destroying it. ⚠
  Its real virtue was that it needed no state anywhere else — the third outcome costs a carrier
  entry and a gate predicate, and that cost is what buys the file.

- **Bulk sweep to a dated archive in the shared reference store, at
  `archive/<project>/YYYY-MM-DD/`, nothing decided per file.** This was **ruled by Peter on
  2026-08-20** — *"in brain but the archive has project subdirectories"* — and modelled on an
  earlier setup, which swept working files to a dated archive. Its virtue is the same one the
  partition had and is worth stating plainly: **nothing is decided per file, so no per-file
  decision can be made wrong.** The 2026-08-25 ruling replaces it with a per-file
  promote-remove-or-carry, which deliberately reintroduces the per-file decision. ⛔ **Whether
  the dated archive survives as the mechanism of "remove them" is not settled here — see
  Consequences.**

- **Delete the scratch tier entirely and commit dated working files beside their artifacts** —
  no temp directory at all. Rejected on a constraint the proposal could not see from outside
  this repo: `cmd/puck/dispatch.rs` (a tool since removed) writes
  dispatch prompts to `{working_dir}/scratch/dispatch-{id}-prompt.md` and test fixtures assert
  on that path shape, so the directory must survive. Also rejected on fit — a repo where nearly
  every file is a document can do without a temp directory; this repo ships a build. ⚠ The
  tidier version of this argument was falsified: seven temp files were named that one day's
  work produced (patch fragments, a captured SHA, gate output, a backup, staged task
  descriptions). Such a repo needs no `scratch/` for lack of volume, not because it produces
  nothing that qualifies.
  ⚠ **The committed half of that shape is now adopted**, scoped to the branch — see the next
  entry.

- **Commit `scratch/` and make it real project state.** ⚠ **Rejected 2026-08-25 morning, then
  adopted the same afternoon in a narrower form — the entry is amended rather than replaced,
  because what changed between the two is the whole content of ruling 4.** The morning rejection
  was on *"scratch is your tmpdir"*: a temp directory that is tracked cannot be emptied without a
  commit per session. What was adopted is not that. `scratch/` is committed **on the branch**,
  never on `main`, so the per-session commit is a normal part of working on a branch and the
  emptying happens once, at the landing, rather than every session. The rejection stands against
  the thing it was aimed at — `scratch/` as permanent trunk state — and ruling 4 is not that
  thing.

- **Discriminate by *"will anything durable ever cite this file?"*** — an earlier proposal's test.
  Superseded rather than wrong. It asks the readiness question at *write* time, when it cannot be
  answered; ruling 5 asks it at disposition time, when it can.

- **Gitignore `scratch/` and leave the 51 tracked files where they are.** Rejected 2026-08-25.
  It unblocks `just package` in one line and touches no ruling, but it produces a permanent
  split: 51 files tracked forever, everything new ignored, and no reader can tell which regime
  a given file is under. That split *is* the self-contradictory state this record was raised to
  resolve, made permanent rather than fixed.

- **Delete the 51 tracked files.** Rejected 2026-08-25: *"keep files in scratch, but move them
  out."* The content is preserved; only the location changes.

- **Route the kept file's destination from this record** — a seventh ruling naming where a promoted
  file goes. Written and **removed the same day, 2026-08-25.** Peter: *"the decision on where to
  put the file is part of the context of the session ending… can the last sentence just be removed
  and we let end-session handle its disposition?"* Nothing is lost by its removal: ruling 5 already
  says a kept file is *moved to where it is kept*, which asserts a destination exists without
  routing to one. ⭐ It was also the only clause here that had to name the shared reference store,
  and it had been written wrongly twice — once as an absolute path, once as a role — with the first
  shipping into every session before it was caught. A ruling that cannot be stated portably at this
  tier belongs at a lower one; disposition lives in `/end-session`, where the installation is
  known. Filed as `#3459`.

## Consequences

### Enforcement — what mechanically holds each ruling

- ✅ **The gate has landed. `git ls-files scratch/` returning empty on `main` is enforced by
  `cmd/check-scratch-clean`, wired into the `ci-repo` recipe of `just ci`** (`10b3f42`, `#3379`).
  It fails only when both hold — the checked-out branch is `main`, and `git ls-files -- scratch/`
  is non-empty — and ships its own seeded-violation proof in both polarities.
  ⭐ **Key parity is exact, and that is the non-obvious part.** Ruling 4 commits a carried file,
  so a carried file is *tracked*, so `git ls-files` is keyed on precisely the attribute the
  guarantee is about. A rule that left carried files untracked would need a different predicate
  and this one would silently pass over them.

- ⭐ **Three detectors now cover three different failures, and the ruling-4 reversal re-armed the
  middle one.** Worth laying out, because the reversed ruling deleted one of them by accident:
  - **A committed `scratch/` file reaching `main`** — caught by `check-scratch-clean`, above.
  - **An untracked `scratch/` file in the main checkout** — invisible to `git ls-files`, caught
    by `just package`'s wholesale `git status --porcelain` guard at `justfile:344`. The reversed
    ruling's own Consequences recorded that gitignoring `scratch/` destroyed this accidental
    detector; un-ignoring restored it.
  - **An unswept `scratch/` file on an open branch** — caught by `git worktree remove` refusing
    at teardown rather than deleting at `rc=0` (the measurement is under ruling 4's rationale).
  ⚠ None of the three reports an unswept `scratch/` on an open branch *while the branch is still
  open*. Teardown is where that surfaces, which is late but is not nothing — and it is strictly
  more than the reversed ruling had, which surfaced it nowhere.

- ⚠ **`git worktree remove`'s refusal is a detector again, and every dispatch now produces
  something for it to fire on.** With `scratch/` un-ignored, an unswept working file is untracked,
  and the teardown refuses rather than deleting at `rc=0`. ⇒ Consequence worth anticipating:
  `cmd/puck/dispatch.rs` (a tool since removed) writes a prompt to `{working_dir}/scratch/dispatch-{id}-prompt.md` on
  every dispatch, so every dispatch leaves a file that ruling 5 must dispose of. Most will be
  *removed*; the point is that the refusal makes the undisposed ones visible instead of silently
  eating them.

- ⛔ **Ruling 6's push half is unenforced.** `check-scratch-clean` is keyed on `main` and fires
  at the landing; nothing inspects a push, so in a repository with a remote the before-the-push
  deadline is prose until a check runs on the pushed ref. Under `P-Defer` DF1 that is the
  *nothing fires it* outcome, named here as a gap rather than described as covered.

- **`scratch/` must keep existing as a directory** — `cmd/puck/dispatch.rs` (a tool since removed) writes into it and
  test fixtures assert on the path shape. Under ruling 4 this is free: a tracked directory exists
  because something in it is tracked.

- ⛔ **The clean-close residual narrows but does not close.** `/end-session` is prose an agent
  follows, so ruling 5 is a checklist step; a session that is killed, crashes, or is abandoned
  never reaches it. What ruling 6's gate adds is a **hard floor at the landing** — nothing unswept
  reaches `main` regardless of how the sessions before it ended — and the teardown refusal above
  adds a second floor at worktree removal. What is left uncovered is the *interval*: an unswept
  `scratch/` on a branch that is still open, between a session ending badly and the next
  landing or teardown, is reported by nothing. A SessionEnd hook remains the candidate that would
  cover that interval. *Cadence for the residual:*
  `#3379` stays open and is resurfaced by the canon review pass, which last ran 2026-08-22.
  ⭐ The sweep itself is ruled to live in one place — Peter, 2026-08-25: *"the detector should be
  in end-session."* `/stash` keeps its near-identical wording deliberately; its automatic mode
  forbids touching the tree at all, so sweeping there would destroy working files mid-task.

### Compliance — the state of the tree this record governs

- ✅ **`main` carries no `scratch/` file, and the ignore is off — both landed 2026-08-27 at
  `896f353`.** Ruling 4 is compliable today: `git add scratch/<file>` succeeds and the gate is
  green. *Measured 2026-08-25, two ways agreeing:* `git ls-tree -r main --name-only` matched 51
  paths under `scratch/` and `git ls-files scratch/` returned 51 in a worktree cut from `main` —
  51 live violations under ruling 4, not a grandfathered remainder. *Measured again 2026-08-27
  after `896f353`: both return zero.* Peter ruled promote-then-remove over deletion — *"keep files
  in scratch, but move them out"* — and every file had a verified byte-identical copy established
  elsewhere before anything was deleted.
  ⛔ **Why the `.gitignore` entry was not removed in the change that authored ruling 4**, kept
  because it stops the same objection being re-raised: un-ignoring returns every untracked
  `scratch/` file to dirtying the main checkout through the `justfile:344` guard, which would have
  re-blocked the `0.6.7` deploy that this task was gating (`#3379` activity 4926) — and clearing
  that needed the 51-file relocation itself. While the entry stood, `git add scratch/<file>`
  refused with *"The following paths are ignored"*, so ruling 4 named a behaviour no agent could
  perform. ⚠ It fails **silently** on `git add -A`, which skips ignored paths without comment;
  `/end-session` step 3 forbids `git add -A`, and that prohibition stays load-bearing here.

### Artifact sources and `/stash`

- **An artifact source is an ordinary working file and takes ruling 5's three outcomes.** It needs
  no special case: **identity is the URL, not the path**, so losing the local source is a two-way
  door. *Evidence, relayed and not re-measured here:* on 2026-08-25 a refused republish returned
  the live published page in full — 359 lines — into a local file, reported on `#3379`. ⚠ This
  corrects the `c95100a` text, which asserted that losing a source means the page *"can never be
  edited again without recreating the file at that exact path."* That false claim was the stated
  reason artifact sources needed a special outcome. The four `.html` sources then in `scratch/`
  measured 203, 290, 349 and 149 lines; they moved to the artifact-sources worktree at `8272a1c`.

- **`/stash` does not conflict with ruling 5.** `plugin-public/commands/stash.md:40` tells a
  session to leave half-applied edits uncommitted and *"name them in DANGLING WORK"* — that **is**
  the carried outcome, described from the carrier's side. `/stash` still differs from
  `/end-session` deliberately: its automatic cadence mode forbids touching the tree at all, so
  sweeping there would destroy working files mid-task.

### Open, deferred and parked

- ⛔ **OPEN — is the dated archive in the shared reference store superseded, or is it the
  mechanism of "remove them"?** Peter ruled `archive/<project>/YYYY-MM-DD/` on 2026-08-20 and
  ruled *"remove them"* on 2026-08-25 without mentioning it. Both readings are coherent: archiving
  is how a file is removed from `scratch/` without being destroyed, or the archive is dropped and
  removal is removal. Ruling 5 states the outcomes as quoted and takes neither reading. ⚠ The
  choice is a real trade-off, not a wording question — the archive was chosen precisely because it
  refuses the per-file question, and removal reintroduces it at the exact point where the error is
  unrecoverable. ⚠ The third outcome narrows the stakes without closing the question: a file that
  is not ready is now carried rather than pushed toward removal, so the archive is being asked to
  cover fewer files than it was on 2026-08-20.

- ⚠ **DEFERRED, self-announcing — whether the cleanup needs a new write verb on the shared
  reference store.** *Decision content:* extend that store's write verb to take a source path, add
  a distinct verb, or write the archive some other way. *Anchor:* `P-Defer`, the second of its
  three outcomes — *"self-announcing (the need cannot arise without someone explicitly asking, so
  no detector is required)."* *Tripwire:* building the cleanup surface is the first moment the
  write path is needed, and it fails at the builder immediately — this workspace's store-write
  verb takes a path positionally and content as a `String` (verified 2026-08-25 in that CLI's
  source), so an `.html` or `.log` file is awkward and a binary is impossible. The limit cannot be
  reached without someone hitting it.

- ⚠ **No canon principle covers the shared reference store as common substrate.** The shipped rule
  that describes it (`puck-repo-is-the-boundary`) states in its own footer that it has no canon
  anchor. ⭐ **This record does not depend on that gap.** Ruling 2 names a destination-*class* —
  *a durable home* — and never the store; the one ruling that had to name it was removed on
  2026-08-25 (see *Alternatives Considered*). The gap itself is real and unfilled; it is `#3459`'s, and `#3403`
  recommends `D-BrainIsCommonSubstrate` as a standalone decision to close it.
