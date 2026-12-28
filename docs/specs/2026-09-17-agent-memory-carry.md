---
status: draft
drafted_at: 2026-09-17
revision: 7
revised_date: 2026-10-22
feature: agent-memory-carry
stakes: high
---

# Feature: ignored agent memory is carried into the repository's main-checkout store when an isolated agent stops and before any `puck` verb removes a worktree, by one harvest that never replaces another writer's bytes

> **Spec for:** task `#3614`. **Author:** DaVinci, 2026-10-22, decide-and-lock mode: every item is a
> locked decision with its anchor, or a ruling Peter made on an escalation it raised (§1.1, §9.1).
> **Revision 7** replaces revision 1, which stood on `main` at
> `3f1ab0a9c187c9d1c55d2f005d98e6515b54c51f`, in place. Revisions 2–6 were authored on branches and
> never landed; all six are rejected alternatives in §1.5, each cited by SHA with the reason it lost.
> This revision is sized by DaVinci's note of 2026-10-22 (`scratch/2026-10-22-teardown-carry-sizing.md`
> at `31d032fa674a141be792354bda38ab431c4eb57a`, branch `worktree-agent-ad083d28a65835bba`, not
> landed) and applies Peter's rulings of 2026-10-22 (brain activity 7914) on it.
> **Reader:** the implementer of the shared harvest, its four callers and the merge-core check, and
> the test author. Both arrive cold.
> **Read at:** `main` = `3cf4b2b76d3ed33360cdc9b92023fb77de6e49e0`. Canon was opened from
> `plugin-public/canon/` at that SHA, and every code citation is to it.
> **Amended 2026-10-22, revision 7 unchanged** (`#3614`, from `main` at
> `f4701571b6d6c507288b1908a58f33b744a117a2`). The acceptance-test author's red phase for delivery 1
> found six places where a test author and an implementer would each choose differently. This
> amendment pins them and reopens no ruling: the population's order and the line that names a
> non-regular entry (R30), duplicate index lines (R6), the exact lines of two step-level criteria
> (R21), who writes and who reviews the white-box tests (§5, Peter's ruling F-WB), and, in
> `docs/specs/puck-merge.md` R48, where the `memory:` lines sit and three more sanctioned test edits.
> **Amended 2026-10-25, revision 7 unchanged** (`#3614`, from `main` at
> `4bcaf0f15a7ec4df577b5fdd66257135f23e29de`). The delivery-1 red phase found four more places where
> a test author and an implementer would each choose differently. This amendment pins them and
> reopens no ruling. Two are Peter's rulings of 2026-10-25 (activity 8434): a directory the carry
> creates gets its own `written:` line (F-WRITTEN: §6.2, R21, R34), and a sidecar is counted once, as
> a conflict (F-COUNT: §6.2, R6, R31). Two are mine: §7 checks the S-CARRY tests by row number for
> each delivery (§5, §7, §11), and `docs/specs/puck-merge.md` R48 gains a black-box fixture for where
> the `memory:` lines sit after an exit-4 refusal that came after the carry. A fifth is Puck's
> decision of the same day, for Peter's retrospective review (activity 8473): an R31 temporary file
> whose removal fails is a written path, and the run exits 4, never 3 (§6.2, R31, R34).
> **Amended 2026-10-25 again, revision 7 unchanged** (`#3614`, from `main` at
> `5dcd270282a6b3d50e68b3a50102a5a70f08acaa`). Warden's and Glitch's reviews of the delivery-1 build
> led to six decisions by Puck, for Peter's retrospective review (activities 8548, 8551 and 8563).
> This amendment pins them and reopens no ruling of Peter's:
> - R30 refuses a population file named like an R34 temporary file. R29 refuses a key that could
>   give a sidecar such a name; that half is mine, and the reason is in R29.
> - R30 refuses a name holding a control character, or one that is not UTF-8, and names it escaped
>   (§3, §6.3, G2).
> - A link-only store still prints its `memory: skipped symlink` lines (R29, R30, §6.2).
> - R31's seeded red is restated as a mutant of `append_lines`.
> - R31 adds a test-only hook between apply and check, with three criteria at the level of
>   `carry()` (§5).
> - `docs/specs/puck-merge.md` R48 raises a refusal that follows a carry that wrote to exit 4.
>
> `docs/specs/2026-10-16-puck-home.md` R10's truncation criterion now goes through
> `DeleteRun::run()` and the hook.
> **Amended 2026-10-28, revision 7 unchanged** (`#3614`, from `main` at
> `fccc81175e3141510132eac2bbd5f1b2a1b80820`). Warden's round-2 review of the delivery-1 build
> (activity 8865) found a third name collision. A note named `..puck-carry-tmp-1-0` passes R30's
> refusal, but its sidecar is named like an R34 temporary file, so the same run's sweep deletes it
> at exit 0. This amendment pins:
> - Peter's two rulings of 2026-10-28 (activity 8872). The carry's temporary files move into a
>   directory of their own, `.claude/agent-memory/.puck-carry-tmp/`, and the sweep empties only
>   that directory (F-TMPDIR: R31, R34). The check returns a proof that every merge-core removal
>   step requires (F-TOKEN: R35, new).
> - R30's reserved-name refusal and R29's refusal of a key holding `.puck-carry-tmp-` are dropped.
>   Each guarded only the namespace the temporary files shared with notes (R29, R30).
> - Two decisions of Puck's, for Peter's retrospective review (activity 8865). R29 refuses a key
>   that holds a control character or is not UTF-8 (L1). `docs/specs/2026-10-16-puck-home.md` R9
>   step (5) raises a refusal that follows a harvest that wrote to exit 4 (M1).
> - A criterion on lost notes with four fixtures, neutral between fix shapes (R34).
>
> The gate pass is recorded in the commit that made this amendment.
> **Amended 2026-10-28 again, revision 7 unchanged** (`#3614`, from `main` at
> `3f0ee0b0a7b9af8bad0628d6681f64281b933a07`). Warden's spec-stage read of that amendment (activity
> 8948) found a fourth variant of
> the collision: a byte-identical note whose primary copy sat in the temporary directory passed
> the check and was swept at exit 0. This amendment pins:
> - Peter's ruling of 2026-10-28 (activity 8964). The temporary directory moves beside the store, to
>   `.claude/.puck-carry-tmp/` (F-TMPLOC: R31, R34). Every path the carry composes lies under
>   `.claude/agent-memory/`, so R31's device-and-inode comparison is dropped, and R6's link refusal
>   is pinned for every population file, which is what the closure rests on (R6). Rejected: the
>   directory inside the store with a wider comparison, and the repository's `scratch/` (§1.5).
> - Warden's other findings. The proof binds the primary checkout and the ignore policy as well as
>   the worktree, compared where it is spent (M1), and R35's criteria pin passing by value, the
>   baseline-and-one-edit rule and construction, keyed on struct expressions in a module of its own
>   (M2). `docs/specs/2026-10-16-puck-home.md` R9 step (6) names its proof for a home with no tree
>   (M5) and its third refusal before the removal (M6). The sweep escapes the names it prints (L1),
>   R29's refusal line leaves the worktree's root off (L2), and the lost-notes outcome excludes the
>   temporary directory (L3).
> - The case-fold fixture (M3) and a Kelvin-sign fixture are not added: with the directory beside
>   the store, they tell apart nothing that R31's plain-spelling criterion does not (R34).
> - One low Warden set aside is now a named gap: a temporary file stranded beside the store is
>   untracked where only the store is ignored (G15, the trade-off Peter's chosen option named).
>
> The gate pass is recorded in the commit that made this amendment.
> **Amended 2026-10-28 a third time, revision 7 unchanged** (`#3614`, from `main` at
> `3f0ee0b0a7b9af8bad0628d6681f64281b933a07`). A security read of that amendment on a second model
> tier (activity 9041) found it ready to build, with one Medium and three Lows. This amendment pins:
> - Peter's ruling of 2026-10-28 (activity 9049). The sweep removes only entries named as R31 names
>   its temporary files, and names every other entry on a `memory: could not remove` line
>   (F-SWEEP: R34). Rejected: emptying the directory, as the amendment before this one had it
>   (§1.5).
> - Puck's call on the Medium (activity 9041, for Peter's retrospective review). A taken temporary
>   name no longer refuses at once: the carry tries the next two counter values, and refuses only
>   when all three names are taken (R31). The bound is mine, and so is a counter that starts at 0 in
>   each run, which lets a test name the first name the carry tries (R34).
> - Puck's call on the Lows (same activity). `execute` and `execute_staged` compare the proof's
>   policy too, with a row in R35's test; R35's field and derive checks become commands; and its
>   `Population` grep drops comment lines (R35).
>
> The gate pass is recorded in the commit that made this amendment.
> **Amended 2026-10-28 a fourth time, revision 7 unchanged** (`#3614`, from the delivery-1 build
> branch at `21adbe3150dd6a5eabc6319a273db14f806eef4c`). The test review and the code-quality review
> of that build (activities 9091 and 9092) found criteria a test author and an implementer would each
> read differently, or that cannot print as written. This amendment pins them and reopens no ruling:
> - R31's third criterion states the temporary directory's starting state, with one leg for each
>   (R31).
> - R35's two doc-test counts read the two `test result:` lines that edition 2024's merged doctests
>   print (R35).
> - The hook halves of R29's caller and sidecar-name criteria join §11's list of criteria met at
>   delivery 2 (§11).
> - S-CARRY-16 gains a link with a temporary name that points at a directory, so a sweep that
>   follows links fails it (R34, §5).
>
> The gate pass is recorded in the commit that made this amendment.
> **Amended 2026-11-03, revision 7 unchanged** (`#4369`, `#4405`, DaVinci; first pinned 2026-10-28 at `fe569fd`;
> code facts read at `35394b0d88607de94ab86de55012a31ee4ddae84`). R36 is new, as delivery 4 (§11): one predicate, and every value on a line the merge
> verbs, `puck home` and the reclaim hook print rendered by one of two functions, with a printed command naming
> no value that cannot be printed. It specifies the fix for G14, G16 and G17 (§8), which is not built, and R29's and R34's text that leans
> on G14 follows. `docs/specs/puck-merge.md` R32, R34, R35 and R44, and `docs/specs/2026-10-16-puck-home.md` R12, point
> here. The gate pass is recorded in the commit that made this amendment.

## 0. What this decides, what it costs you, what I hand back

**Decides.** The harvest `puck home delete` already runs moves out of `cmd/puck/home.rs` into one
module, `cmd/puck/memory_carry.rs`, and four callers run it: `puck home delete`, `puck merge
delete-branch`, `puck merge delete-worktree`, and the existing `SubagentStop` hook `puck hook
reclaim-agent-target` (Peter's direction B). It copies ignored memory files the primary store lacks,
appends the `MEMORY.md` lines the primary lacks, and puts a differing note beside the primary's as a
sidecar. A check runs straight after it, with `MEMORY.md` passing by line containment (`#4138`). The
merge verbs refuse before deleting anything when the carry or the check fails. The hook always exits 0
and reports a failure in one `systemMessage`. Every write into the primary store is exclusive-create
or append-only, so the harvest can no longer replace a line or a file another writer put there
between its read and its write. That is the lost-update race Peter refused to accept (G5), and the
fix reaches `puck home delete` because the code is the one module. In a repository whose memory is
tracked (`puck-plugin`) nothing is ignored, so the harvest writes nothing.

**Costs you.** About 6 code files and 250 new lines, with about 310 moved; one new `MergeError`
variant; no new hook registration, state directory, receipt or sweep. One line added to
`/end-session`'s step 1.

**Ruled since the first draft (activity 7985, §9.1).** Peter accepted three things:
- **E1:** the race in the opposite direction, as a named gap;
- **E2:** a rewritten note lands as a sidecar;
- **G2:** a failed carry from the hook loses that memory, announced by one `systemMessage`.

**Ruled after review (activity 8015, §8).** Peter accepted two silent gaps as named:
- **G10:** a link in the store whose target is inside the worktree;
- **G12:** `memory: local` stores, which are not carried. No agent declares one today.

**Hands back.** Nothing.

## 1. Frame — the closed world for this spec

There is no separate Frame artifact for `#3614`. This section is the closed world: nothing outside it
enters §4.

**Sources read in full:** `brain task get 3614`; `brain activity list --task-id 3614 --limit 20
--json` (activities 5394–7914); the sizing note above; revision 6 (`git show
bdc3b39:docs/specs/2026-09-17-agent-memory-carry.md`, §1.2 and §1.5); `brain task get 4138`;
`docs/specs/puck-merge.md` R6, R7, R36, R44, R47, R48, §1.4, §5 and §9; `docs/specs/2026-10-16-puck-home.md`
R9, R10 and §5; `cmd/puck/home.rs`, `cmd/puck/hook.rs`, `cmd/puck/hook_reclaim.rs`,
`libs/merge-core/memory.rs`, `libs/merge-core/content.rs` (`library_ignored`,
`feed_committed_policy`), `libs/merge-core/error.rs`, `libs/merge-core/cleanup.rs` (the predicate
entry points); `scripts/check-hooks.py`; `plugin-public/hooks/hooks.json`;
`plugin-public/commands/end-session.md`; and the canon items each anchor names.

### 1.1 Ruled directions (Peter)

- **F1.** Automate the copy-back. 2026-09-15, chosen over keeping the manual copy and over leaving it
  open (task description).
- **F3.** The destination is the repository's own store, `<repo>/.claude/agent-memory/`, never user
  scope (task description).
- **F4.** Memory need not be committed, but the carry must not dirty a tree in a way that blocks a
  step refusing on a dirty tree (task description).
- **F5.** An existing `MEMORY.md` is merged, never overwritten (task description).
- **F6.** A failed or skipped carry fails loudly (task description).
- **F8.** Rust, in `cmd/puck` (dispatch of 2026-09-17; `CLAUDE.md` layout table).
- **F9.** Done looks like: *"No harness-managed worktree teardown path can delete an agent-memory file
  that has no byte-identical copy in the main checkout's store, and a failed carry is visible to the
  lead."* (task description). §8 states which paths this revision reaches.
- **F-E1.** Tracked-memory repositories: *"KEEP THE PRIMARY CLEAN"*. The carry writes nothing into
  the primary store there (2026-09-17, activity 5415).
- **F-E2.** Interactive `--worktree` exit: *"TEST IT, PARK ON /end-session"* (2026-09-17, activity
  5415).
- **F-HYB.** Hook exit codes: *"go with hybrid"*. Exit 0 on every input; a parseable payload the hook
  cannot act on prints one `systemMessage` (2026-10-03, activity 5941).
- **F-DEL.** *"Don't copy deletions; report them"*. Carry-out never deletes anything in the primary
  store (2026-10-19, activity 7776).
- **F-SC.** *"Build #3641 now with a simple memory check"*: refuse unless every ignored store file is
  byte-identical in the primary or has a `.carried-*` sidecar there; *"never loses, at worst
  refuses"* (2026-10-19, activity 7805, ruling 1). Built as `libs/merge-core/memory.rs::guard`.
- **F-LINE.** *"Allow it, keep the old version, cap mass removals"* for `MEMORY.md` line removals
  and note overwrites (2026-10-19, activity 7805, ruling 2). Under F-TD it lapses for index lines, as
  a cost Peter accepted (activity 7865). The note half lapses too (F-NOTE).
- **F-TD.** *"Carry at teardown only (Recommended)"*: reuse `puck home delete`'s harvest for agent
  worktrees, with no hooks, receipts or sweep. Costs accepted: no copy-in in memory-ignoring
  repositories; background carries not reported; index lines added and never removed (2026-10-22,
  activity 7865). This retires the copy-in scope Peter ruled on 2026-09-15 (activity 5326), which
  revision 1 carried.
- **F-B.** *"direction B, run the memory harvest inside the SubagentStop finish hook
  (reclaim-agent-target) as well as the teardown verbs. Rejected: A teardown verbs only with done
  narrowed; C reopen the hook design"* (2026-10-22, activity 7914, ruling 1). The option as put to him
  (sizing note §1): *"Only the success path is in scope: the copy, then nothing else. A failure gets
  one `systemMessage` and no failure machinery."*
- **F-G4.** *"G4 accepted as a known gap: the index only grows, and lines past the 200-line load
  limit go unread with no signal"* (activity 7914, ruling 2).
- **F-G5.** *"G5 NOT accepted: the millisecond lost-update race inherited from puck home delete is to
  be fixed, not recorded as accepted"* (activity 7914, ruling 3).
- **F-RACE.** *"E1 ACCEPTED as a named gap (reverse-direction race with an unlocked MEMORY.md
  writer). Rejected: re-check and re-append after delete in the merge verbs; salvage copy."*
  (2026-10-22, activity 7985.)
- **F-NOTE.** *"E2 ACCEPTED: a rewritten note lands as a sidecar beside the main copy, never
  overwriting; the note half of 7805's ruling lapses alongside the index-line half. Rejected:
  overwrite with the newer."* (activity 7985.)
- **F-G2.** *"G2 CONFIRMED: a failed carry in the hook in a memory-ignoring repo loses that memory
  with one systemMessage, as option B was offered. Rejected: keep a copy on failure."* (activity
  7985.)
- **F-G10.** *"G10 (store symlink pointing inside the worktree is skipped then deleted) ACCEPTED as a
  named gap"*. Rejected: *"follow inside-worktree links with traversal checks"* (2026-10-22, activity
  8015).
- **F-G12.** *"G12 ('memory: local' scope not carried; census 0 local, 12 project, 1 user) ACCEPTED as
  a named gap"*. Rejected: *"add the local store to the population"* (activity 8015).
- **F-G11.** *"G11 (a resumed agent's repeat stops add another sidecar per changed note) ACCEPTED as a
  named gap. Rejected: skip a sidecar identical to an existing one."* (2026-10-22, activity 8026.)
- **F-G9.** *"G9 (temp files or directories left in the store after a crash mid-carry) NOT accepted:
  fix it. Offered fix direction: sweep stale temp names on the next carry."* (activity 8026.)
- **F-TORN.** *"the torn MEMORY.md line a crash mid-append can leave (no bytes lost; the next carry
  re-appends the whole line; one stray fragment remains) is ACCEPTED as a named gap. Rejected: a
  write-ahead step to detect and repair it."* (2026-10-22, activity 8035.)
- **F-WB.** *"Forge can write them but glitch is also the test reviewer."* The implementer writes the
  white-box step-level tests, and the acceptance-test author reviews them for assertion strength
  against the criteria before landing. Rejected: the acceptance-test author writing them against
  proposed signatures; locking the signatures in the spec (2026-10-22, activity 8107).
- **F-WRITTEN.** *"Directory gets a line"*: every path the carry creates, directory or file, gets its
  own `written:` line, and `puck-merge.md` R48's "file" becomes "path", matching R34. The option as
  put to him: *"the report then accounts for everything the carry left on disk, which is what makes
  cleanup after a crash checkable."* Rejected: *"Files only"*, with created directories unreported
  (2026-10-25, activity 8434).
- **F-COUNT.** *"Conflict only"*: a differing note that lands as a sidecar is counted once, as a
  conflict, and never also as copied. The option as put to him: *"Each note is counted exactly once,
  in one bucket. Agrees with the example the spec already pins"*. Rejected: *"Copied and conflict"*,
  counting a sidecar in both (2026-10-25, activity 8434).
- **F-TMPDIR.** *"Move temp files out (Recommended)"*. The option as put to him: *"Temp files go in
  a directory of their own inside the store, so they stay on the same filesystem and the rename
  stays atomic. The cleanup then empties only that directory and never deletes by name among real
  notes. That removes the whole class, including a hole Warden set aside: today the cleanup also
  deletes temp-named files an agent itself wrote."* Rejected: *"Tighten the name rule"*, put as
  *"Refuse any note whose name merely contains the temp marker, the same test the worktree-key rule
  already uses. Then refuse to write any file whose final name matches the pattern, as a backstop
  on the name actually written."* (2026-10-28, activity 8872. The option text is the lead's
  `AskUserQuestion`, copied from its session transcript.)
- **F-TOKEN.** *"Fold it into this delivery (Recommended)"*, on the question *"Warden suggests a
  proof token: the carry's check returns a value the removal step requires. How should we handle
  it?"* Rejected: *"Next delivery, filed"*, put as *"Its own small delivery straight after the
  carry lands, so the carry can still be reverted by itself. Until then it's parked as a filed
  task, and only the current callers being correct protects anyone."* (2026-10-28, activity 8872,
  same source.)
- **F-TMPLOC.** *".claude/.puck-carry-tmp/ (Recommended)"*, on the question *"Where should the
  carry's temp directory live? It must be on the same filesystem as the main checkout's memory
  store, because notes are put in place by hard link."* The option as put to him: *"Beside the
  memory store, not inside it. No note path can land in it, because every note lives under
  agent-memory/, so this round's High and the create-before-guard medium go away without a guard.
  The trade-off: a temp file left behind by a failed run is visible in git status wherever .claude/
  is tracked."* Rejected: *"Inside the store, wider guard"*, put as *"Keep
  .claude/agent-memory/.puck-carry-tmp/ and run the device-and-inode check on every note when it is
  classified, as well as before each write. A small change and Warden's fix, but the collision class
  stays guarded by one check."* Rejected: *"The repo's scratch/"*, put as *"Use <primary>/scratch/.
  The canon record defines it for session working files: committed on the branch, never ignored,
  kept off main by a gate. So a stranded temp file there could be committed and would fail that
  gate. It also needs a canon amendment to cover tool runtime files."* To the first form of the
  question he answered *"isn't the temp directory defined to be the scratch directory?"*; the lead
  answered no, because `D-ScratchFileHandling` governs session working files, and asked again with
  the three options above (2026-10-28, activity 8964; the text is the lead's `AskUserQuestion`,
  copied from its session transcript). F-TMPLOC replaces F-TMPDIR's *"inside the store"*; the rest
  of F-TMPDIR stands.
- **F-SWEEP.** *"Only temp-named files (Recommended)"*, on the question *"Your ruling said the
  cleanup 'empties' the carry's temp directory. Should it delete every file in .claude/.puck-carry-tmp/,
  or only files named like the carry's own temp files (<pid>-<n>)? Warden is 75% confident the
  narrower version is worth it. My take on each option is below, and the list is not complete."*
  The option as put to him: *"One extra name check. It shrinks the one remaining risk: something
  else ending up at that path, such as a symlink swapped in by another writer or a worktree someone
  parked there by hand. With the check, only files named like temp files could be deleted, not
  every file, a .git file included. Anything else left in the directory gets named on a 'could not
  remove' line instead."* Rejected: *"Every file, as now"*, put as *"Simplest and exactly what the
  spec says today. The directory is the carry's own, so anything in it is treated as the carry's. A
  file another writer puts there is deleted without notice."* (2026-10-28, activity 9049; the text
  is the lead's `AskUserQuestion`, copied from its session transcript.) F-SWEEP narrows F-TMPDIR's
  *"empties only that directory"*; the rest of F-TMPDIR stands.

### 1.2 Facts the design rests on, with their register

**Measured this pass, at `3cf4b2b`:**

- In this repository the store is tracked. `git check-ignore -q
  .claude/agent-memory/puck-DaVinci/MEMORY.md` exits 1, and `git ls-files .claude/agent-memory | wc
  -l` prints 242. Positive control: `git check-ignore -q .claude/worktrees/x` exits 0.
- `cmd/puck/home.rs`: `Harvest` at 1181, `DeleteRun::harvest` at 1373 (index first at 1426, then
  `is_path_ignored` at 1430, lock at 1440), `walk` 1733, `carry_one` 1759, `first_symlink` 1821,
  `merge_index` 1844, `sidecar` 1883. All three of the harvest's writes (1795, 1874, 1931) go through
  `write_atomic` (276), which ends in `fs::rename` (294). A rename replaces whatever the destination
  holds at that moment.
- `home.rs::sidecar` treats a file as already carried only under its own key
  (`<stem>.carried-<name>[-N]<ext>`, 1899–1915). `libs/merge-core/memory.rs::sidecar_matches` (83)
  accepts any `<stem>.carried-<k><ext>`.
- `libs/merge-core/memory.rs::guard` (195) selects with `content::library_ignored`
  (`content.rs:1051`), and in `delete-worktree`'s no-commit case it is first fed the trunk's
  `.gitignore` (`feed_committed_policy`). A non-regular store entry, a symlink included, is exit 3
  (`require_regular`, 127). The guard runs inside `cleanup::predicate_impl` (248) and
  `cleanup::worktree_predicate` (530). `cleanup::predicate_carrying_memory` (201) skips it, and
  `puck home delete` calls that (`home.rs:1338`).
- `libs/merge-core/error.rs:672` pins `MemoryUncarried` to exit 1.
- `cmd/puck/hook_reclaim.rs::reclaim` (607) resolves the worktree from `agent_id` against the linked
  worktrees and checks `cwd` against it (640–675). It returns `Skip` when the worktree has no
  `target/` (680–681). `cmd/puck/hook.rs::emit` (78) prints at most one `systemMessage` JSON line,
  and the verb always exits 0.
- `scripts/check-hooks.py` feeds every lifecycle hook the event-shaped payload
  `{"hook_event_name":"<event>","cwd":"/nonexistent/nope",…}` (119–120).
- `plugin-public/commands/end-session.md` step 1 (line 33) runs `git status --short`, `git branch
  --show-current` and `git worktree list`. None of the three lists an ignored file.

**Inherited, not re-measured.** These come from revision 6 §1.2: Sage measured them on Claude Code
2.1.272, and they are relayed here by citation.

- `SubagentStop` fires before the worktree is deleted, with `cwd` set to the worktree root, and
  teardown waits for the hook: the removal came 0.19 s after the hook returned.
- An isolated worktree holding only ignored files is deleted at subagent finish with no signal. An
  untracked file keeps it.
- An isolated agent is handed the absolute worktree path for its memory. In an ignored repository it
  sees no memory at all.
- Hook stderr reaches the subagent's transcript, never the lead's. Whether a `SubagentStop`
  `systemMessage` is shown is unmeasured (revision 6's probe P4).

The lead measured activity 7913 on 2026-10-22: `.claude/agent-memory` is tracked in `puck-plugin` and
one other repository, and ignored in `mnemra-core` and two private repositories.

**Inferred (stated so it can be checked):**

- In a tracked-memory repository, a memory file an agent writes is an untracked file, so the harness
  keeps that worktree (the lead's inference in activity 7913).
- Because an isolated agent writes into its own worktree's store, the only processes that write the
  primary store directly are the lead session in the primary checkout and its non-isolated
  subagents.

### 1.3 Quality-attribute scenarios

| ID | Stimulus | Environment | Response | Measure |
|---|---|---|---|---|
| QA-1 | An isolated agent that wrote one note and committed nothing stops | store-ignored repository (store ignored), worktree holds only the ignored note | the hook carries the note before it returns | when the hook exits, the primary store holds a byte-identical file, and stdout's one line says `1 copied` |
| QA-2 | Another writer's write to the primary `MEMORY.md` lands between the harvest's read and its write (a read-modify-write by that writer that spans the check is F-RACE, not this scenario) | any repository whose store is ignored | both writers' lines survive | after both writes, the primary index holds the other writer's line and every carried line |
| QA-3 | Any caller runs | re-including repository (store tracked) | nothing is written into the primary | `git -C <primary> status --porcelain` is byte-identical before and after |
| QA-4 | The carry cannot complete (a read-only store) | any repository whose store is ignored | a merge verb refuses before deleting anything; the hook reports | exit 3 or 4 `memory-harvest-failed` with the worktree intact; the hook exits 0 with `memory-harvest-failed` in its `systemMessage` |

### 1.4 Directions locked here

Every lock is carried on its requirement in §4, where its anchor sits. Nothing is locked in this
section that §4 does not carry.

### 1.5 Rejected directions

**The six earlier revisions.** Revisions 2–6 live only on their branches. A hand `git branch -D`
would orphan them with no signal, so cite each by SHA and check that the commit still resolves.

| Revision | Commit | Where | The design | Why it lost |
|---|---|---|---|---|
| 1 | `3f1ab0a9c187c9d1c55d2f005d98e6515b54c51f` | `main`, replaced in place by this revision | `SubagentStart` copies in, `SubagentStop` runs a three-way carry-out, receipts under `.git`, a marker file plus exit 1 or 2 on failure, reports on `PostToolUse` and `UserPromptSubmit`, a `PreToolUse` deny on `ExitWorktree` | Warden's review (activity 5422): the hook's non-zero exits broke the lifecycle exit-0 invariant, which Peter resolved with F-HYB; R21's byte identity contradicted its own merged `MEMORY.md` (finding 5). Revision 2 took both up. |
| 2 | `c8c51487b59c348535b61ab541ad1bf2a382f3ee` | `worktree-agent-a6fa9d06e70a4c361` | revision 1 with 5422 and F-HYB folded in, and an R21 that `#3641` could cite | Warden round 2 found that propagating deletions loses primary files; Peter ruled F-DEL (activity 7776) |
| 3 | `d364d4fc0bb8c72352ec1688eb8db1e52efd2b3a` | `worktree-agent-a6fa9d06e70a4c361` | never delete in the primary, a base bound to its worktree, salvage under `.git` | Warden round 3, N1–N6 (activity 7797): the third consecutive blocker, so it was escalated; Peter ruled F-SC and F-LINE (activity 7805) |
| 4 | `2251682689fdb9b4b73a500c89426022f8573b28` | `worktree-agent-a51ed8aba51347e7f` | the base split into an immutable origin and an advancing base, with pre-images and a cap on index removals | Warden round 4, H1 (activity 7845): the fourth consecutive blocker. Peter chose *"Smaller carry"* (activity 7848): *"fixes are breeding defects"* |
| 5 | `5b20b9b220d24a237aab3261d31042688375caf0` | `worktree-agent-a51ed8aba51347e7f` | the smaller carry: one origin that lives and dies with the worktree's registration, restore instead of report, a cumulative cap, every receipt reported once | Warden round 5 (H5-1 to H5-5) and Bolt (activities 7861 and 7862) found holes at the reporting edges |
| 6 | `bdc3b39bbebbaf9c83047f75ee18fc3fbd6c7221` | `worktree-agent-a51ed8aba51347e7f` | revision 5 plus atomic writes, a pre-image for every overwrite, stub receipts, a sweep under the lock, per-class reporting (3,359 lines) | activity 7865: it had *"grown past 'smaller carry'"* (*"adds a lock variant, stub receipts, 4 fields and 3 SessionStart lines, removes nothing vs rev 5"*). Peter chose F-TD |

**Rejected in this revision:**

- **Option A, teardown verbs only with "done" narrowed**, and **option C, reopen the hook design.**
  Both were rejected by Peter (F-B).
- **Rejected by Peter in activity 7985:**
  - For the race in the opposite direction (F-RACE): re-checking and re-appending after the delete
    in the merge verbs, and a salvage copy.
  - For a rewritten note (F-NOTE): overwriting with the newer version.
  - For a failed hook carry (F-G2): keeping a copy on failure.
- **Rejected by Peter in activity 8015:** following inside-worktree links with traversal checks
  (F-G10), and adding the `memory: local` store to the population (F-G12).
- **Rejected by Peter in activity 8026:** skipping a sidecar identical to an existing one (F-G11), and
  accepting G9's leftovers as a gap (F-G9).
- **Rejected by Peter in activity 8035:** a write-ahead step to detect and repair a torn
  `MEMORY.md` line (F-TORN, G13).
- **Rejected by Peter in activity 8107** (F-WB, §5): the acceptance-test author writing the
  white-box step-level tests against proposed signatures, and locking those signatures in this spec.
- **Rejected by Peter in activity 8434:** leaving created directories out of the `written:` lines
  (F-WRITTEN), and counting a sidecar as copied as well as a conflict (F-COUNT).
- **Temporary files beside their destination, with a sweep that matched a reserved name pattern
  across the whole store** (revision 7 until its amendment of 2026-10-28). R30 refused a population
  file named by the pattern, and R29 refused a key that could give a sidecar such a name. Review
  found three variants of one collision: a note named like a temporary file (activity 8563), a key
  that gives a sidecar the name (R29's 2026-10-25 anchor), and a sidecar of a note whose own name
  passes the refusal (activity 8865, Warden's H1). Rejected by Peter (F-TMPDIR), along with
  tightening the name rule.
- **The temporary directory inside the store, `.claude/agent-memory/.puck-carry-tmp/`, kept free
  of notes by a device-and-inode comparison before each placement or append** (the amendment of
  2026-10-28 to F-TMPDIR, commit `af056006c03023b1cabb44c8a33ede64b9387496` on branch
  `worktree-agent-a7c3255a964f073f1`, not landed). A name
  rule could not keep notes out of it: on this repository's gate volume, APFS, `.PUCK-CARRY-TMP` and
  a spelling with U+212A KELVIN SIGN for the `k` both open the directory `.puck-carry-tmp`
  (measured 2026-10-28 by `lstat` identity, macOS 26.6.2). Warden's spec-stage read (activity
  8948, H1) found that the comparison ran only before writes. A population file that R6 classifies
  as byte-identical or already carried is never written, so a worktree note
  `.puck-carry-tmp/k.md` whose identical primary copy sat in the temporary directory passed R21,
  earned R35's proof, and was deleted by the same run's sweep at exit 0. His M4 found the same gap
  for a directory the carry creates before the comparison. Rejected by Peter (F-TMPLOC), along with
  widening the comparison to every note at classification.
- **The repository's `scratch/` as the temporary directory.** `D-ScratchFileHandling` defines it
  for the session's own working files: *"`scratch/` holds working files: material bound for a
  durable home it is not ready for yet"*, and *"`scratch/` is never gitignored, in any repository.
  It is committed on the branch the work happens on, and never lands on `main`."* A temporary file
  the carry strands there could be committed, and the record would need an amendment to cover a
  tool's runtime files. Rejected by Peter (F-TMPLOC).
- **A sweep that empties the temporary directory** (the second amendment of 2026-10-28, commit
  `de7a7bc86476fcc6741d4dd280053d71f8537de9` on branch `worktree-agent-a1753117e5d197942`). It
  removed every entry directly inside the directory that was not a directory, whatever its name,
  and a link without its target. The reason it was chosen: F-TMPDIR's option text empties the
  directory, and R31 keeps every note of the carry out of it, so a name test would protect only a
  file another writer put in the carry's directory. Rejected by Peter (F-SWEEP): an entry another
  writer leaves under a name the carry never writes, such as a worktree's `.git` file, is named on a
  `memory: could not remove` line and never deleted.
- **Sweeping anything outside the carry's temporary directory** (R34). It could remove a file
  another writer owns. That includes the `.<file>.tmp-<pid>-<n>` names `puck home`'s
  `write_atomic` gives the list file.
- **Deciding the `MEMORY.md` separator from the bytes read at classify time** (revision 7 as first
  committed). The decision then sat inside the G5 window: another writer leaving the file without a
  final newline turned its line `z` and the carried `x` into `zx`. Also rejected: reading the last
  byte at write time, which narrows the window and leaves it open. R31 now always writes the newline.
- **A detector for G4**, about 8 lines that print `memory: index over 200 lines: <path>` from the
  harvest. Rejected: Peter accepted G4 as a known gap (F-G4).
- **A marker file on a failed hook carry.** An untracked file at the worktree root would make the
  harness keep the worktree (inherited fact). Rejected: it is failure machinery, which the option
  Peter chose excluded (F-B).
- **A separate `SubagentStop` registration for the carry.** It would have to meet the whole
  `scripts/check-hooks.py` lifecycle contract on its own. It would also run in parallel with
  `reclaim-agent-target`. Rejected: the carry goes inside the existing invocation (R32).
- **Temp-then-rename for harvest writes** (`write_atomic`). Rejected: the rename is the G5 race (R31).
- **Compare and retry before the rename.** Rejected: it narrows the window and leaves it open (R31).
- **The lock moved into `merge-core`.** Rejected: it would pull `upstream-core`'s dependencies into a
  crate whose dependencies are `git2` and `thiserror` (R29).
- **Two reason ids for a harvest failure, one per exit code.** Rejected: `puck home` already prints
  one id at both 3 and 4, and the id names the operation, not the outcome (`puck-merge.md` R7).
- **Exit 3 for every symlink in the store, in every caller (Warden's L1 everywhere).** Rejected on
  R30.
- **Revision 1's requirement numbers R1–R5, R9–R20 and R22–R25.** They retire with its design.
  R6, R7, R8 and R21 keep their numbers with new text (§4), because other files cite them.

## 2. Purpose

When a worktree is removed, ignored files are deleted with no warning. In a repository that ignores
its agent memory, that makes a note written in a worktree the only copy. This spec carries such notes
into the primary checkout's store at the moments the worktree is lost: when an isolated agent stops,
and before any `puck` verb removes a worktree. The carry never replaces anything already in the
primary store, and it says so when it cannot complete.

## 3. Threat model

Before this spec, the store crossed a trust boundary in one direction only: agent-written files in a
worktree went into the primary checkout through `puck home delete`. This spec adds three callers on
the same path. No network, credential or user-scope surface is touched.

| Threat | Control | Requirement |
|---|---|---|
| A link in the store redirects a read or a write outside it | A source-side link is skipped and named. A destination-side link refuses the carry, and so does a temporary directory that is a link. | R30, R31; `puck-home.md` R10 |
| A concurrent writer's bytes are replaced | Every write is exclusive-create or append-only | R31 |
| One repository's sensitive memory leaks into another | The destination is the same repository's store, never user scope | F3; R29 |
| The check passes on a population the carry never read | One population function serves both the carry and the check | R30 |
| A store entry's name, or the worktree directory's name that becomes the sidecar key, forges a line of the carry's own report (`written:`, `carry:`, `memory:`) | A name the walk reads, or a key, that holds a control character or is not UTF-8 refuses the carry before any write, and the refusal names it escaped | R30, R29 |
| R34's sweep deletes a carried note | The sweep removes entries only directly inside the carry's temporary directory, `.claude/.puck-carry-tmp/`, which sits beside the store. Every path the carry classifies, checks or writes lies under `.claude/agent-memory/`, and a link on the way to any of them refuses the carry before any write (R6) | R6, R31, R34 |
| R34's sweep deletes what another writer left in the carry's temporary directory, such as a link swapped in or a worktree's `.git` file | The sweep removes only entries whose names have the form R31 writes, and names every other entry on a `memory: could not remove` line. An entry another writer gives that form is removed | R34 |
| A caller removes a worktree without carrying its memory | Every public merge-core entry point that removes a worktree takes the check's proof, which only a passing R21 check returns. It refuses a proof made for another worktree, another primary checkout or another ignore policy | R35 |

## 4. Requirements

Requirements are top-level `- **R<n>.**` bullets, each with `- [ ]` criteria and one *Anchors:*
clause. R6, R7, R8 and R21 keep revision 1's numbers with new text, because other files cite them,
and each one's revision-1 text is marked superseded inside its Anchors clause. New requirements start
at R29, above every number revisions 1–6 used. They are listed in reading order, not numeric order.
"Ignored-memory fixture" below means a repository whose committed `.gitignore` ignores `.claude/`,
built with the global and system git config isolated, as the existing `r48_*` fixtures are.

### A. The harvest

- **R29.** The harvest and its check SHALL be one operation, `memory_carry::carry`, in a new module
  `cmd/puck/memory_carry.rs`. The write side moves there whole out of `cmd/puck/home.rs` (`walk`,
  `carry_one`, `first_symlink`, `merge_index`, `sidecar`, the body of `DeleteRun::harvest`, and the
  `Harvest` report). The operation takes the primary checkout's root, the worktree's root, a sidecar
  key and an optional no-commit policy tree. It computes R30's population first, without the lock,
  since the population reads only the worktree, which no `puck` writer touches. An empty population
  returns there a report that holds only R30's skipped links, with R35's proof, taking no lock and
  writing nothing.
  Otherwise it refuses a key that cannot be printed on a line, as exit 3 `operational-failure`,
  before the lock and before any write. The key is tested as the basename's bytes, before any
  conversion to a string. It is refused when it holds an `is_hostile` character (R36) or is not valid UTF-8,
  which is the predicate R30 applies to a name. The refusal's first line names the key, escaped as
  R30 escapes a path, and does not print the worktree's root, whose last component is the key.
  Then it takes R8's lock,
  then runs R6 for each file with R31's writes, then R21's check, then R34's sweep. It returns the report (copied, merged and conflict
  counts, skipped symlinks, written paths; §6.2 states what each count and each written path covers)
  with R35's proof, or an error that carries the written paths. Exactly four
  callers SHALL run it: `puck home delete` (`docs/specs/2026-10-16-puck-home.md` R9 step (4)),
  `puck merge delete-branch` and `puck merge delete-worktree` (`docs/specs/puck-merge.md` R48), and
  `puck hook reclaim-agent-target` (R32). In every caller the key is the worktree directory's
  basename. That is the home name for a home and `agent-<id>` for an isolated agent.
  *Anchors: `V-Consistency` — "the same problem gets the same shape": four callers lose or remove a
  worktree, so all four carry with one operation; `P-MinBlastRadius` — "Extract an abstraction on the
  third occurrence, and only when it deepens": the merge verbs are the third caller, and the
  extraction removes the sidecar naming that `home.rs` and `memory.rs` duplicate today; the lock stays
  in `cmd/puck`, because moving it into `merge-core` would pull in `upstream-core`'s dependencies
  (§1.5). The key is mine: the guard already documents "the worktree directory's name" as its key
  (`memory.rs:188`), and home's name is that basename. The unprintable-key refusal is Puck's
  decision (`#3614` activity 8865, trust-then-retro), on Warden's round-2 finding L1. A sidecar's
  name carries the key, and a sidecar's path is printed on `written:` and `carry:` lines, so a key
  holding a newline forges a line that scripts key on. `V-Consistency` — "the same problem gets the
  same shape": R30 refuses such a name inside the store with this predicate and this escaping, so
  the key gets both. Testing the bytes is mine: `memory_carry::key_of` (`cmd/puck/memory_carry.rs`
  in the delivery-1 build) converts the basename lossily, so a non-UTF-8 byte is already U+FFFD
  when a predicate on the converted string runs, and that predicate could never fire. Escaping the
  worktree's and the primary's paths on every output line is R36's (`#4369`), which specifies the fix for G14 (not built). A home's name
  (`puck-home.md` R5) cannot hold a control character, so `puck home delete` never meets this
  refusal. Rejected: rewriting the key, which makes the
  sidecar name diverge from R7's rule, shared by the writer and the check. Keeping the worktree's
  root off the refusal line is mine, on Warden's spec-stage finding L2 (activity 8948): the root
  ends in the key, so a line that printed it would carry the raw byte the escaping removed, and the
  criterion's "no `0x1b` byte" could not hold while G14 stands. `P-CheckCoversTheClaim` — "Key the
  check on the attribute the claim is about": the claim is that the refusal line carries no raw
  control byte, so the line must not print the one path known to hold it. R36 renders that
  root escaped wherever it is printed, which removes that reason once it is built. The root also stays
  off: the line names the key, which is the part the operator acts on, and the shipped test
  (`r29_a_key_holding_a_control_character_is_refused_naming_it_escaped`) pins it.
  Superseded (revision 7, as amended 2026-10-28 a fourth time): "a control character", R36's one predicate adding Cf, Zl and Zp (`#4405`).
  Superseded (revision 7, as amended 2026-10-28 a fourth time): "the worktree's root, whose last component is the key and which G14 leaves unescaped" and "Escaping the worktree's and the primary's paths on every output line is out of scope (§8, G14)" — R36 closes G14 (`#4369`).
  Superseded (revision 7, as amended 2026-10-25): "it refuses a key that contains `.puck-carry-tmp-`" — it guarded only the namespace R34's temporary files shared with notes, where a key such as `x.puck-carry-tmp-1` gave the sidecars of a file `.n` R34's temporary name from `-2` on; F-TMPDIR moved the temporary files into a directory of their own, and R31 keeps every placed file, a sidecar included, out of it, so no sidecar name can reach the sweep; its rejected alternative, skipping a matching sidecar number, lapses with it.*
  - [ ] An ignored-memory fixture holds a landed branch whose worktree directory's name is `wt`,
    the byte `0x1b`, then `x`, and the worktree holds an ignored note `x/n.md` with no primary
    copy. `delete-branch` exits 3. Stderr is exactly one line, which begins `operational-failure:`
    and contains `wt\x1bx`, does not contain the path of the directory that holds the worktree,
    and holds no `0x1b` byte. Nothing is written to the primary
    store, and the worktree and branch still exist. Control: the same fixture with the directory
    named `wtx` exits 0, and the note is carried. (Measured 2026-10-28 with plain git 2.54.0 in a
    scratch repository: `git worktree add -b feat <repo>/.claude/worktrees/wt<ESC>x` exits 0, the
    directory keeps the byte, and the registration is named `wt-x`. Whether `delete-branch` reaches
    the carry before anything else prints the path is not measured.)
  - [ ] Unit test (APFS refuses a non-UTF-8 name, R30): the key test refuses the basename bytes
    `a`, `0xff`, `b` and `a`, `0x0a`, `b`, and accepts `agent-abc123` and `café`. It is given the
    basename as bytes, not as a converted string.
  - [ ] An ignored-memory fixture holds a landed branch whose worktree directory is named
    `wt.puck-carry-tmp-1` and holds an ignored note `x/n.md` with no primary copy. `delete-branch`
    exits 0, and the primary's `x/n.md` is byte-identical to the worktree's.
  - [ ] `grep -rn 'fn r29_a_[a-z_]*temporary_infix' cmd/puck` prints nothing. The two delivery-1
    tests it matches there pinned the dropped refusal, and removing or rewriting them is a
    sanctioned edit. Control: at `dd936e5` the same grep prints two lines.
  - [ ] `cmd/puck/memory_carry.rs` exists, and `grep -c -e 'fn merge_index' -e 'fn carry_one' -e
    'fn first_symlink' -e 'fn sidecar' cmd/puck/home.rs` prints `0`. Control: at `3cf4b2b` the same
    grep prints `4`.
  - [ ] These ten tests in `cmd/puck/tests/home.rs` pass:
    - `r10_ignored_memory_is_copy_merged_never_overwritten`
    - `r10_sidecar_is_uniquified_and_an_identical_one_is_skipped`
    - `r10_tracked_files_travel_through_git_and_are_not_copied`
    - `r10_a_symlink_is_skipped_and_named`
    - `r10_read_only_store_is_exit_3_when_nothing_was_written`
    - `r10_read_only_after_one_write_is_exit_4_naming_the_written_file`
    - `r10_a_symlinked_source_root_is_skipped_and_listed_not_followed`
    - `r10_a_symlinked_destination_directory_refuses_the_harvest_and_keeps_the_source`
    - `r10_a_symlinked_primary_store_refuses_the_harvest_and_keeps_the_source`
    - `r10_a_link_after_a_write_is_exit_4_naming_what_was_written`

    `git diff 3cf4b2b -- cmd/puck/tests/home.rs` shows exactly one change inside their bodies. In
    the first test, the expected `MEMORY.md` bytes go from `"h\ny\nx\n"` to `"h\ny\n\nx\n"`. That is
    R31's always-written separator, and it is a sanctioned edit. New R10 tests may also take the
    `r10_` prefix.
  - [ ] Outside test code, `memory_carry::carry` is called from `cmd/puck/home.rs`,
    `cmd/puck/merge.rs` and `cmd/puck/hook_reclaim.rs`, and from no other file.
  - [ ] A sidecar written by the hook for worktree `.claude/worktrees/agent-abc123` is named
    `<stem>.carried-agent-abc123<ext>`. One written by `puck home delete h` is named
    `<stem>.carried-h<ext>`.

- **R30.** The files the harvest carries and the files R21 checks SHALL be one set, returned by one
  public function in `libs/merge-core/memory.rs`. The set is every entry under
  `<wt>/.claude/agent-memory/` that is neither a directory nor a symlink, reached by `lstat` without
  following a link, that is not in the worktree's index (asked first), and that
  `merge_core::content::library_ignored` reports as ignored.
  The set is returned in ascending order of the worktree-relative path, compared component by
  component, each component by its bytes. That is the order `home.rs::walk` produces today: each
  directory's entries sorted by name, walked depth first. R6's classification, R31's writes and the
  report's written paths all follow this order.
  When a no-commit policy tree is given, it is first fed with `feed_committed_policy`. A symlink at
  `.claude`, at `.claude/agent-memory` or anywhere below them is left out of the set and named on a
  `memory: skipped symlink <path>` line, by every caller, and also when the set is empty (§6.2). An entry in the set that is not a regular
  file (a FIFO, socket or device) is exit 3 `operational-failure` in the three verbs and a notice in
  the hook. The refusal's first line names that entry by its worktree-relative path.
  The population function returns that refusal, from `lstat` alone, before any file is
  read or written, so exit 3 holds its R6 meaning of nothing modified. For `puck home delete` this is new: its walk skipped such an entry without a word. A tracked-memory
  repository follows from the per-file rule: nothing there is ignored, so the set is empty and no
  caller writes into the primary store.
  The population function returns one more refusal with the same exit code, identifier and
  first-line rule, also before any file is read or written:
  - **A name that cannot be printed on a line.** This covers every entry the walk reads under
    `<wt>/.claude/agent-memory/`, whether file, directory or link, and whether or not it is in the
    set, so a tracked file and an untracked file that is not ignored are included. Such a name holds
    an `is_hostile` character (R36), or is not valid UTF-8.

  The first line shows the entry's worktree-relative path escaped:
  - each `is_hostile` character becomes the form R36 states;
  - each byte that is not part of a valid UTF-8 sequence becomes `\x` followed by that byte as two
    lowercase hex digits;
  - each `\` becomes `\\`;
  - every other character is unchanged.

  So a newline in `x/a<LF>b.md` prints as `.claude/agent-memory/x/a\x0ab.md`. Every name is read
  before any entry is classified, so a name refusal comes before any non-regular
  refusal. Within each of the two passes, the refusal names the first failing entry in the set's
  order. That order compares each component by its raw bytes, so a name that is not UTF-8 still has
  a place in it.
  *Anchors: `P-CheckCoversTheClaim` — "Key the check on the attribute the claim is about": the check
  verifies the carry, so its range is exactly what the carry read. Two instruments (`is_path_ignored`
  for the harvest, `library_ignored` plus the policy for the guard) would disagree in the no-commit
  case, where the file is skipped by one and refused by the other (Warden's H1 shape on `#3641`).
  F-E1 holds by construction. The symlink rule is mine and strikeable; `V-Maintainability` — "Changes
  land minimally": skip-and-name is what `puck home delete` ships and pins
  (`r10_a_symlink_is_skipped_and_named`), and no merge test pins the opposite. A skipped link carries
  no bytes of its own. Its target is lost with the worktree only when that target lies inside the
  worktree, which is G10, a named gap. L1's concern was reading through a link, which a skip never
  does. Rejected: exit 3 on a link in every caller, which flips home's test and refuses a delete
  whose link points outside the worktree and so loses nothing. The order is mine; `V-Maintainability`
  — "Changes land minimally": it is the order of the `walk` that moves here, and `puck-merge.md`
  S-DEL-41's exit 4 needs `x/` carried before `y/`. Rejected: leaving the order open and barring tests
  from depending on it, which leaves S-DEL-41 no deterministic fixture; a sort on the whole path
  string, which is not the order `walk` produces. The first-line rule is mine: the hook's notice
  carries only the error's first line (R32), so an entry named on a later line never reaches the
  lead. Rejected: naming it anywhere on stderr.
  No name is reserved in the store. The carry's temporary directory is `.claude/.puck-carry-tmp/`,
  beside the store (F-TMPLOC), and every path in the set begins with this requirement's root,
  `.claude/agent-memory/`, so a note's name cannot reach R34's sweep. A worktree entry under
  `.claude/agent-memory/.puck-carry-tmp/`, or under any spelling that folds to it, is an ordinary
  note and is carried (R31's criterion).
  Superseded (revision 7, as amended 2026-10-28 a fourth time): "a control character (a `char` for which Rust's `char::is_control` is true: U+0000 to U+001F and U+007F to U+009F)" and "each control character becomes `\x`" — R36's one predicate adds Cf, Zl and Zp (`#4405`).
  Superseded (revision 7, as amended 2026-10-28): "A worktree entry under `.claude/agent-memory/.puck-carry-tmp/` is not refused here: R31 refuses to place it" — the temporary directory moved out of the store (F-TMPLOC), so that path is an ordinary note directory; the case-fold measurement it rested on moved to §1.5 with the location it argued about.
  Superseded (revision 7, as amended 2026-10-25): "**A reserved name.** An entry in the set whose file name matches R34's pattern `^\..+\.puck-carry-tmp-[0-9]+-[0-9]+$`" (Puck's decision, activity 8563) — a sidecar of a note whose own name passes it, `..puck-carry-tmp-1-0`, is named `..carried-<key>.puck-carry-tmp-1-0` and was swept in the same run (activity 8865, H1); the "holds by construction" claim it supported was false; its rejected alternative, the sweep skipping this run's population, lapses with it.
  The name refusal is Puck's decision (activity 8563). A newline in a
  name would forge a `written:`, `carry:` or `memory:` line, and scripts key on those lines.
  Non-UTF-8 names were already exit 3 in the delivery-1 build, as Forge recorded. Its scope, every
  entry the walk reads, is mine. `P-SecurityLayered` — "a control that errors denies rather than
  passes through": a name that is not UTF-8 cannot be asked whether it is ignored, because
  `library_ignored` takes a UTF-8 path, so the walk must refuse it before it filters. The
  `memory: skipped symlink` line prints the names of links, and no link is in the set. A directory's name
  appears in every `written:` and `carry:` line below it. `V-Maintainability` — "Changes land
  minimally": the delivery-1 walk already refuses a non-UTF-8 name before it filters. Rejected:
  checking only names in the set, which leaves the skipped-link line forgeable and cannot classify a
  non-UTF-8 name at all. The cost, accepted here: a tracked memory file whose name holds a control
  character makes every caller refuse, in a tracked-memory repository as well. The refusal is exit
  3 with nothing written, and renaming the file clears it. The escaping is mine. `\\` keeps the
  rendering one-to-one for a name that is valid UTF-8, so such a line names exactly one path. For a
  name that is not valid UTF-8, a C1 control character and an invalid byte can render alike (both
  U+0085 and the lone byte `0x85` print as `\x85`). That is accepted, because the refusal's purpose
  is that no raw control byte reaches the line. Rejected: Rust's `escape_debug`, which
  also escapes quotes and so changes ordinary names. Rejected: dropping or replacing the bytes,
  which names a path that does not exist. A skipped link is printed even when the set is empty:
  that is Puck's decision (activity 8548, item 2), because a skipped link is the only signal of the
  loss G10 accepts. `V-Observability` — an instrument that "stops reporting silently is worse than
  no instrument". Rejected: printing every `memory:` line only when the set is non-empty, which says
  nothing about a store that holds only links.*
  - [ ] A no-commit detached worktree (`delete-worktree`'s case) holds `.claude/agent-memory/x/n.md`,
    ignored only by the trunk's committed `.gitignore`, and the primary has no copy:
    `delete-worktree` copies it and exits 0, and stderr carries no `memory-uncarried`.
  - [ ] In a fixture (`.gitignore` re-including `.claude/agent-memory/`), an untracked
    `<wt>/.claude/agent-memory/puck-X/n.md` gets each of the four callers run against it (the hook
    payload being S-CARRY-1's). No file under `<primary>/.claude/agent-memory/` is created or
    changed, and `git -C <primary> status --porcelain` is byte-identical before and after.
  - [ ] An ignored-memory fixture holds `<wt>/.claude/agent-memory/x/l.md`, a symlink to `n.md`, with
    `n.md` carried. `puck home delete`, `delete-branch` and `delete-worktree` each exit 0 and print
    `memory: skipped symlink .claude/agent-memory/x/l.md` on the §6.2 channel, and `<primary>/.claude/agent-memory/x/l.md`
    does not exist.
  - [ ] `l1_fifo_in_the_ignored_store_does_not_hang_delete_branch_and_is_refused_naming_it` and
    `l1_fifo_in_the_ignored_store_does_not_hang_delete_worktree_and_is_refused_naming_it` pass
    unedited. With a FIFO as the only ignored store entry of a landed branch's worktree,
    `delete-branch` exits 3, stderr's first line begins `operational-failure:` and contains the
    FIFO's worktree-relative path, `.claude/agent-memory/x/pipe` in those tests, and nothing is
    written to the primary store.
  - [ ] Unit test: a worktree store holding the ignored files `y/c.md`, `x-y/a.md` and `x/b.md`
    (shown relative to the store) yields them in the order `x/b.md`, `x-y/a.md`, `y/c.md`. A sort on
    the whole path string would put `x-y/a.md` first, because `-` sorts before `/`.
  - [ ] `grep -rn 'fn r30_a_note_named_like_a_carry_temporary_file' cmd/puck libs/merge-core`
    prints nothing. The delivery-1 tests of that name pinned the dropped refusal, and removing or
    rewriting them is a sanctioned edit; R34's criterion on lost notes now covers that note. Control: at
    `dd936e5` the same grep prints two lines.
  - [ ] An ignored-memory fixture with a landed branch whose worktree holds an ignored note
    `x/n.md`, and an ignored note whose name is `a`, the byte `0x1b`, then `b.md`. `delete-branch`
    exits 3. Stderr's first line begins `operational-failure:` and contains
    `.claude/agent-memory/x/a\x1bb.md`, and stderr holds no `0x1b` byte. No file under the primary's
    `.claude/agent-memory/` is created, and the worktree and branch still exist. The same holds,
    with the path `.claude/agent-memory/x/l\x0am`, when the second entry is a symlink named `l`, a
    newline, then `m`, pointing to `n.md`. Stderr then holds exactly one line.
  - [ ] In a re-including fixture, a landed branch's worktree holds a **tracked** file committed
    under `.claude/agent-memory/x/`, whose name is `a`, a newline, then `b.md`. `delete-branch`
    exits 3, stderr is exactly one line, which begins `operational-failure:` and contains
    `.claude/agent-memory/x/a\x0ab.md`, and the worktree and branch still exist.
  - [ ] Unit test (APFS refuses a name that is not UTF-8 with `EILSEQ`, measured 2026-10-25, so a
    fixture on this repository's gate platform cannot create one): the function that escapes a name
    renders the path whose last component is the bytes `a`, `0xff`, `b` as
    `.claude/agent-memory/x/a\xffb`, a component `a\b` as `a\\b`, and `café.md` unchanged. The
    predicate that tests a name refuses `a`, `0xff`, `b`, and accepts `café.md`.
  - [ ] An ignored-memory fixture with a landed branch whose worktree store holds only `x/l.md`, a
    symlink to a file outside the store, and no other entry. `delete-branch` and `delete-worktree`
    (the latter on a clean detached worktree at `main`'s tip) each exit 0. In each, stderr's last
    line is `memory: skipped symlink .claude/agent-memory/x/l.md`, no other stderr line begins
    `memory: `, and no `<git-common-dir>/<plugin>/memory-carry/` directory exists where none existed
    before the run.

- **R6.** Each population file SHALL be classified against the primary store's file at the same
  relative path:
  - Absent: the file is copied.
  - Byte-identical: nothing is done.
  - Named `MEMORY.md`, at any depth: each non-blank worktree line whose R21-normalised form is not
    among the primary's normalised lines is appended, in worktree order. Worktree lines are also
    de-duplicated among themselves by that normalised form: only the first is appended, written as
    its normalised form followed by `\n`. A line that is empty once normalised is blank.
  - Already carried under R7: nothing is done.
  - Otherwise: the file is written as an R7 sidecar.

  Nothing in the primary store is deleted, and no byte in it is replaced (R31). A symlink on the
  destination side (the primary's `.claude`, `.claude/agent-memory`, each subdirectory down to the
  file, or the file itself) refuses the carry as `memory-harvest-failed`, with nothing written
  through the link and the worktree's file untouched. So does any other non-regular file at the
  destination path, such as a FIFO, and that refusal comes from `lstat` before the destination is
  read. This rule moves unchanged from `puck home` (`docs/specs/2026-10-16-puck-home.md` R10, lead
  decision 7308; `home.rs` refuses `!meta.is_file()`), and every caller now has it. It applies to
  every population file, whatever that file's classification would be: the destination's path is
  `lstat`ed component by component, from the primary's `.claude` down to the file, before the
  destination is read or compared, so a file that would be byte-identical or already carried
  refuses too when a link stands on its way.
  *Anchors: F5 — "merged, never overwritten"; F-DEL — carry-out never deletes in the primary;
  F-TD — index lines are added and never removed, a cost Peter accepted; F-NOTE — the note half too.
  The de-duplication among worktree lines is mine; `V-Maintainability` — "Changes land minimally":
  `home.rs::merge_index` already appends each normalised line once, and the first criterion's bytes
  require it. Rejected: appending every worktree occurrence of a missing line. F-COUNT — a file
  written as a sidecar is counted once, as a conflict (§6.2).
  Applying the link refusal to every classification is mine, on Warden's spec-stage H1 (activity
  8948). It is what keeps R21's check and R34's sweep apart: the check reads only destinations and
  their directories, the sweep removes only inside `.claude/.puck-carry-tmp/`, and a destination
  can resolve into that directory only through a link on its path (R31). A check that read through
  a link would pass on bytes the sweep then deletes. `P-SecurityLayered` — "a control that errors
  denies rather than passes through"; `V-Maintainability` — "Changes land minimally": the
  delivery-1 `decide` (`cmd/puck/memory_carry.rs` at `dd936e5`) already runs the component walk
  before it reads the destination, so the rule states what the build does. Rejected: refusing only
  before a write, which leaves the byte-identical case to the link.
  Superseded (revision 1): a three-way merge per file with the copy-in snapshot as its base, propagating index line removals — it needs a copy-in, which F-TD retired.*
  - [ ] Worktree `x/MEMORY.md` holds the lines `h`, `x`, `x` with two trailing spaces, and an empty
    line, and the primary's holds `h\ny\n`. Afterwards the primary's bytes are `h\ny\n\nx\n`: its
    non-blank lines are exactly `h`, `y`, `x`. Its inode number is unchanged, because an append keeps
    the inode and every form of rename replaces it.
  - [ ] A FIFO at the primary's `x/t.md`, with a worktree `x/t.md` to carry: the carry refuses with
    `memory-harvest-failed` before the test's 10 s timeout expires. A run that blocks on the FIFO
    fails by the timeout.
  - [ ] An ignored-memory fixture with a landed branch whose worktree holds only the ignored note
    `x/k.md`, with the bytes `b`. The primary's `.claude/agent-memory/x` is a symlink to a
    directory outside the primary's `.claude/` that holds a regular file `k.md` with the bytes `b`.
    `delete-branch` exits 3. Stderr's first line begins `memory-harvest-failed:` and contains
    `.claude/agent-memory/x`. The link's target directory holds only `k.md`, with the bytes `b`, and
    the worktree and branch still exist. The same holds, with the first line containing
    `.claude/agent-memory`, when the link is the primary's `.claude/agent-memory` itself, pointing to
    a directory that holds `x/k.md` with the bytes `b`; that directory is unchanged afterwards.
  - [ ] A worktree-only `y/n.md` is copied byte-identical. A primary-identical `z/k.md` is not
    rewritten: its inode number and mtime are unchanged.
  - [ ] A worktree `t.md` that differs from the primary's leaves the primary's `t.md` byte-identical,
    and `t.carried-<key>.md` holds the worktree's bytes. With `t.md` the only population file,
    `delete-branch`'s stderr carries the counts line `memory: 0 copied, 0 merged, 1 conflicts`.
  - [ ] In every S-CARRY scenario, every primary-store path that existed before the run still exists
    afterwards. Its bytes are unchanged, except a `MEMORY.md`, whose prior bytes are a prefix of its
    new bytes.

- **R7.** A sidecar SHALL be named `<stem>.carried-<key><ext>`, then `-2`, `-3`, … on the key while
  that name is taken. A file counts as already carried when its directory in the primary store holds
  a regular file named `<stem>.carried-<anything><ext>` with identical bytes. That is the predicate
  `memory.rs::sidecar_matches` implements, and the writer and the check use the same function.
  *Anchors: `P-CheckCoversTheClaim` — "Check a correction by the predicate it corrects": if the
  writer's "already carried" were narrower than the check's (home's own-key match, §1.2), the writer
  would add sidecars the check does not need.
  Superseded (revision 1): the key was the hook payload's `agent_id` — that payload exists only in the hook, and three of the four callers have none.*
  - [ ] The primary holds `t.md` (bytes y) and `t.carried-other.md` (bytes x), and the worktree's
    `t.md` holds x. Nothing is written, and R21's check passes.
  - [ ] When `t.carried-<key>.md` exists with other bytes, `t.carried-<key>-2.md` is written.
  - [ ] S-CARRY-10 leaves exactly one `t.carried-*` file in the primary.

- **R31.** No harvest write SHALL replace or truncate bytes already in the primary store. A new file
  or sidecar is written to a temporary file in the carry's temporary directory,
  `<primary>/.claude/.puck-carry-tmp/`, beside the store and not inside it, named as R34 names it.
  It is then placed with
  `std::fs::hard_link`, which fails with `AlreadyExists` when the name is taken, and the temporary
  file is removed. A removal of that temporary file that fails is a write error of the carry, and
  ends the run as any write error does (R32). The carry refuses `memory-harvest-failed` at exit 4,
  never 3, and the temporary file is among its written paths (§6.2). R34's sweep does not run in
  that run; the file is in the temporary directory, so the next carry's sweep removes it.
  The temporary directory follows three rules:
  - **Created when first needed.** Before it writes a temporary file, the carry `lstat`s the
    directory's path. When nothing is there, it creates the directory with one `create_dir`, and
    the directory is a written path (§6.2). When a directory is there, it writes in it. When a link
    or anything other than a directory is there, it refuses `memory-harvest-failed`, naming that
    path, and writes nothing through it. A run that writes no temporary file never creates the
    directory, and no run removes it. The primary's `.claude` is created, when missing, as a
    directory on the first destination's path, before the temporary directory (§6.2).
  - **One filesystem.** The directory and every destination SHALL be on one filesystem, because
    `link(2)` fails with `EXDEV` when *"The link named by path2 and the file named by path1 are on
    different file systems"* (macOS `man 2 link`). The carry does not fall back to a copy or a
    rename: a placement that fails with any error other than `AlreadyExists`, `EXDEV` included, is
    a write error.
  - **A taken temporary name moves to the next counter value, twice at most.** When the name R34
    gives a temporary file already exists, whatever is there, the carry tries the counter's next
    value, then the one after it: three names in all for one temporary file. Each name tried uses
    up one counter value, so the run's next temporary file starts after the last name tried. When
    all three names exist, the carry refuses `memory-harvest-failed`, naming the third, and writes
    nothing through any of them. The bound is a fixed three, never a loop until a name is free.
  A `MEMORY.md` receives only its appended lines. They go in one `write` on a
  descriptor opened for append and without truncation, and always preceded by one newline, whatever
  the file's last byte is. R6 and R21 ignore blank lines, so the blank line this leaves when the file
  already ended in a newline changes nothing they compare. It counts toward G4's 200-line limit. A placement that meets `AlreadyExists` is classified again under R6 against
  the bytes now there. A sidecar name that meets it moves to the next number. Classification,
  writing and R21's check SHALL be three separate step functions: classification returns the planned
  writes, a second step applies them, and a third checks. A test can therefore interpose a write
  between any two of them. `carry()` itself SHALL call a test-only hook named `after_apply` (`AFTER_APPLY` if it is a static), after the
  apply step and before the check step:
  - The hook's item is declared under `#[cfg(test)]`, so it does not exist in any other build, and a
    call to it outside test code fails to compile.
  - It is thread-local, so parallel tests do not see each other's hook.
  - When unset, it does nothing.
  - It is given the primary checkout's root and the worktree's root, as `carry()` received them.

  A library-boundary test that asserts an identifier SHALL render the
  returned error through the same function the verb uses to write stderr, and assert on its first
  line. `puck home delete` gets the
  fix because it calls R29.
  *Anchors: F-G5 — *"to be fixed, not recorded as accepted"*, and Peter's dispatch said the fix
  covers `puck home delete`; F5 — "never overwritten"; `P-TestableByDesign` — "A specification
  answers how the behaviour is verified without booting the world, naming the observable behaviour
  and the injection seams": the seam is the classify/apply split, the same shape as `puck home`'s R9
  step functions. Rejected: temp-then-rename, because its rename is the race. Rejected: compare and
  retry before the rename, which narrows the window and leaves it open. Rejected: making the other
  writer take R8's lock, because the processes that write the primary store directly (§1.2,
  inferred) do it through the harness's own file tools, which take no `puck` lock. The separator is
  always written because deciding it from the bytes read put that decision inside the same window
  (§1.5); this follows from F-G5 and needs no further ruling. The opposite direction, where a
  writer's read-modify-write removes the carried bytes, is not closed by this requirement; Peter
  accepted it as a named gap (F-RACE). F-COUNT — a placement classified again into a sidecar is
  counted as a conflict only (§6.2). The failed temporary-file removal is Puck's decision, not
  Peter's (`#3614` activity 8473, trust-then-retro). It applies F-WRITTEN's option text, that the
  report accounts for *"everything the carry left on disk"*, and `puck-merge.md` R6, where exit 3
  means nothing was modified, which a stranded temporary file contradicts. F-G9's sweep already
  removes the file on the next carry. Rejected: exit 3, with the stranded file left out of the
  written paths. Rejected: treating the failure as R34's sweep treats its own, with one
  `memory: could not remove` line and the exit code unchanged, which on exit 0 prints no
  `written:` line and so leaves the file unreported. The black-box criterion is the author's;
  `P-TDDPairs` T1 — "written from the specification by a separate context": a directory flag reaches
  the failure through the binary with no race and no seam, so the acceptance-test author writes the
  test. Rejected: an implementer-written step test behind an injected removal, which adds a seam and
  a departure from T1 that the fixture does not need. Measured 2026-10-25 on macOS 26.6.2 (Darwin
  25.6.0), in a user-owned directory carrying the user flag `uappnd`: `open` with
  `O_CREAT|O_EXCL` and `link` succeed, and `unlink` fails with `EPERM`. Re-measured 2026-10-28,
  same system, for the temporary directory: with `uappnd` on it, a create in it and a `link` from
  it into another directory succeed, and `unlink` in it fails with `EPERM`. Linux's equivalent,
  `chattr +a`, needs `CAP_LINUX_IMMUTABLE` (inferred, not measured), so the test is macOS-only. This
  repository has no remote, so its one gate is a local `just ci` (`CLAUDE.md`), run on macOS today. Off macOS
  the criterion's `1 passed` is not met, so the missing coverage shows as a failed check, not a pass.
  The `after_apply` hook is Puck's decision (`#3614` activity 8551, trust-then-retro), on Glitch's
  finding M-H1 against the delivery-1 white-box tests. Nothing pinned `carry()`'s composition: that
  the check runs after the apply step, that its error is returned, and that the sweep runs only
  after a check that passed. `puck-home.md` R10's truncation test called the step functions one at a
  time and never ran `DeleteRun::run()`. `P-TestableByDesign` — "a seam is an exception a design
  justifies and names", and "A specification answers how the behaviour is verified without booting
  the world, naming the observable behaviour and the injection seams". This seam is named here, and
  the justification is that no black-box run can place a write between apply and check except by a
  race. It is not a test-only constructor: the test drives `carry()` and the callers' own
  production path, and the hook adds a call at one point inside it. Rejected: an injected parameter
  on `carry()`'s production signature, which all four callers would pass only to do nothing.
  Rejected: keeping the step-by-step tests as the only pin, because a `carry()` that skipped the
  check or swept before it still passes them. These tests are the implementer's under F-WB (§5).
  The temporary directory is Peter's ruling (F-TMPDIR). Its option text says the rename stays
  atomic. The carry places with `hard_link`, never a rename, because a rename replaces (above).
  `link(2)` needs one filesystem, as the option text relies on `rename(2)` needing; the `link(2)`
  text above is copied from the manual, and the reading of `rename(2)` is the lead's, not measured
  here. Its place beside the store is Peter's ruling (F-TMPLOC). Its name and its three rules are
  mine. `P-SecurityLayered` — "a control that errors denies rather than passes through": the
  directory's path is destination-side, so a link there refuses, as R6 refuses a destination link.
  **No note can resolve into the directory, checked against every path the carry composes.** The
  population's paths all begin with R30's root, `.claude/agent-memory/`, followed by names a
  directory read returned, and a directory read never returns `.` or `..`. A destination is the
  primary's root joined to one of those paths. A sidecar lies in its destination's directory. A
  created directory is a prefix of a destination's directory. A `MEMORY.md` append writes at its
  destination. R21's check reads the destination and the sidecars in its directory, and nothing
  else in the primary. So every one of these paths has `agent-memory` as its second component,
  where the temporary directory's has `.puck-carry-tmp`, and two names that no folding makes equal
  name two entries of `.claude`. The only way left from such a path into the temporary directory is
  through a link on it, and R6 refuses that for every population file before any write and before
  any check, whatever the file's classification. That closes Warden's spec-stage H1 (activity 8948,
  a byte-identical note whose primary copy sat in the temporary directory, deleted by the sweep at
  exit 0) and his M4 (a directory created inside the temporary directory before the guard ran) by
  construction: no classification and no `create_dir` reaches the directory. Not covered, and named:
  a directory reached through a mount inside the store whose source is the temporary directory (a
  bind mount on Linux, which needs `CAP_SYS_ADMIN`, inferred, not measured), and a directory hard
  link, which APFS and Linux filesystems do not let a user make (inferred, not measured). Also not
  covered, and named: a writer that takes no R8 lock and replaces a directory on a destination's
  path with a link into the temporary directory between R6's walk and R21's read. That is the
  same-user window R34 names for the sweep, and it gives such a writer nothing it lacks, since it
  can already remove every note in the store. So "by construction" holds absent a concurrent
  same-user writer of the primary's `.claude/`.
  `P-SecurityLayered` — a layer that "exceeds its marginal risk reduction is defense-in-*breadth*,
  not depth, and is not added": an actor who can mount a filesystem inside the store can already
  remove every note in it.
  Superseded (revision 7, as amended 2026-10-28): "**Never a destination.** No placement or append SHALL land in or below the temporary directory. Before each placement or append, … the carry compares every directory on the destination's path below `<primary>/.claude/agent-memory/` with it by `st_dev` and `st_ino`" — it ran only before writes, so a byte-identical note in the temporary directory reached the sweep (activity 8948, H1); with the directory beside the store, no destination can lie in it except through a link R6 refuses, so the comparison guards only the mount case named above. `V-Simplicity` — "Choose the smallest mechanism that solves the problem". Rejected by Peter: widening it to every note at classification (F-TMPLOC).
  Superseded (revision 7, as amended 2026-10-28): the criterion "the worktree holds the ignored note `.puck-carry-tmp/1-0` (store-relative) … `delete-branch` exits 3" — that note no longer lies in the temporary directory's path (F-TMPLOC); it is carried, and the criterion that replaces it is the one that tells the two locations apart.
  Persistence is mine;
  `V-Simplicity` — "Choose the smallest mechanism that solves the problem". A directory removed at
  the end of each run needs a removal on every exit path, and a removal that fails is itself a
  written path. A persistent one is reported once, by the run that creates it, as a created note
  directory is. Rejected: removing it at the end of each run. Trying the next counter values on a
  taken temporary name is Puck's call (`#3614` activity 9041, trust-then-retro), on the Medium of
  the security read of the second 2026-10-28 amendment. Under R8's lock a taken name is the
  leftover of an earlier run that crashed or failed to remove its temporary file, and nearly every
  run's first name ends `-0`, so a process that gets such a run's process id back meets its leftover
  first. In the merge verbs a refusal costs a re-run. In the hook (R32) nothing re-runs, so the
  refusal turns a crash's leftover, which F-G9 refused to accept as a gap (*"NOT accepted: fix
  it"*), into a G2 loss of the whole store. The bound of three is mine. A run leaves at most one temporary file, because R31 removes each
  one before it writes the next, and a run whose check passes sweeps them all. So three taken names
  need three earlier runs under one process id, each leaving a file, with no passing run between
  them. `V-Simplicity` — "Choose the smallest mechanism that solves the problem": a fixed count,
  where a loop until a name is free has no bound to state. Rejected: sweeping the directory before
  the first write, which moves the sweep ahead of R21's check, where the `after_apply` criterion
  below pins it after. Rejected: keeping the refusal and adding it to G2's list, which leaves the
  hook's expected leftover a loss.
  Superseded (revision 7, as amended 2026-10-28 again): "**A taken temporary name is a write error.** When the name R34 gives a temporary file already exists, the carry refuses `memory-harvest-failed`, naming it, and does not try another name", with its reason, "a retry loop for a case that already announces itself" — the case announces itself only to a caller that can re-run; the hook cannot, and there the refusal loses the store (activity 9041, M1).
  The cost of one filesystem,
  accepted here: a store, or a directory inside it, that is a mount point of a filesystem other
  than the one holding `.claude/.puck-carry-tmp/` refuses every placement below it, where a
  temporary file beside its destination did not. No criterion reaches `EXDEV`, because a fixture
  would need a second filesystem mounted inside the primary's `.claude/`. Its guard is the absence
  of a fallback, which the grep criterion below checks. A temporary file the carry strands outside
  an ignored path is untracked in the primary: G15.
  The two legs of the third criterion are mine, on the test review of the delivery-1 build
  (activity 9091) and the code-quality review (activity 9092). The criterion's "nothing is written"
  did not say whether the temporary directory existed before the run. The placement writes a
  temporary file before it meets `AlreadyExists`, and the first of the three rules above creates
  the directory for it and reports the directory as written, so "nothing" held only when the
  directory was already there. `P-CheckCoversTheClaim` — "Key the check on the attribute the claim
  is about": the claim is that the race writes no note, so the criterion pins the note and the
  report, and names the one written path the directory rule adds. Rejected: keeping only the leg
  with the directory absent, as the delivery-1 test has it, which leaves the literal "nothing is
  written" with no test. Rejected: keeping only the leg with the directory created first, which
  leaves the directory rule's written path untested at the point where a placement does not land.
  Superseded (revision 7, as amended 2026-10-28 a third time): "Same, with the test's `n.md` identical to the worktree's: nothing is written and the report counts 0 copied" — it did not state whether `.claude/.puck-carry-tmp/` existed beforehand, and with it absent the run writes that directory (activities 9091 and 9092).*
  - [ ] The primary's `MEMORY.md` holds `h\n` and the worktree's holds `h` and `x`. The test
    classifies, then appends the single byte-string `z`, with no final newline, to the primary file
    itself, then applies. Afterwards the primary's bytes are `h\nz\nx\n`: three separate lines, `h`,
    `z` and `x`. The inode number is unchanged. Seeded red, run once by the acceptance-test author
    when reviewing this test (§5): a mutant of `append_lines` (`cmd/puck/memory_carry.rs`) that
    behaves as `home.rs`'s `merge_index` did at `3cf4b2b`. It writes the bytes classification read,
    plus the lines to append, to a temporary file, and renames that file over the primary's
    `MEMORY.md`. Against the mutant, the test reports `1 failed` on the byte assertion, because the
    bytes hold no `z`. With the byte assertion removed, it reports `1 failed` on the inode
    assertion. A mutant that re-reads the file when it applies is not this mutant: it keeps `z`.
    How the mutant obtains the bytes classification read is the reviewer's choice. The reviewer's
    report carries both failing outputs.
  - [ ] A worktree note `n.md` is classified as absent. The test then creates the primary's `n.md`
    with other bytes, then applies. Afterwards the primary's `n.md` holds the test's bytes,
    `n.carried-<key>.md` holds the worktree's, and the report counts 0 copied and 1 conflict.
  - [ ] Same, with the test's `n.md` identical to the worktree's. The test has two legs, and keeps
    both. In each, the report counts 0 copied, 0 merged and 0 conflicts, the primary's `x/` holds
    exactly one entry, `n.md`, with the test's bytes, and the primary's `.claude/.puck-carry-tmp/`
    exists and is empty afterwards:
    - with the primary's `.claude/.puck-carry-tmp/` created by the test before it applies, the
      report's written paths are empty;
    - with the primary's `.claude/.puck-carry-tmp/` absent when the test applies, the report's
      written paths are exactly one, `<primary>/.claude/.puck-carry-tmp`.
  - [ ] A sidecar `t.carried-<key>.md` is planned. The test creates that name, then applies.
    Afterwards the test's file is unchanged and the worktree's bytes are at `t.carried-<key>-2.md`.
  - [ ] `grep -c 'fs::rename\|write_atomic\|fs::copy' cmd/puck/memory_carry.rs` prints `0`.
    Control: at `3cf4b2b`, `grep -c 'fs::rename' cmd/puck/home.rs` prints a non-zero count.
  - [ ] Black-box, macOS only: the test `r31_an_unremovable_temporary_file_is_written_and_exit_4` in
    `cmd/puck/tests/memory_carry.rs`, under `#[cfg(target_os = "macos")]`. An ignored-memory fixture
    with a landed branch whose worktree holds the ignored note `x/a.md`, with no primary copy. The
    primary's `.claude/agent-memory/x/` exists and is empty. The primary's
    `.claude/.puck-carry-tmp/` exists, is empty, and carries the `uappnd` flag, set
    with `chflags uappnd` and cleared with `chflags nouappnd` in teardown before the fixture's
    directory is removed. `delete-branch` exits 4. Stderr's first line begins
    `memory-harvest-failed:`. Stderr carries exactly two lines that begin `written: `, in this
    order: one ending `/.claude/agent-memory/x/a.md`, then one ending
    `/.claude/.puck-carry-tmp/` followed by a name matching `^[0-9]+-[0-9]+$`. Stderr
    carries no line beginning `memory: removed` and none beginning `memory: could not remove`. The
    primary's `x/a.md` holds the worktree note's bytes, `x/` holds exactly one entry, `a.md`,
    `.claude/.puck-carry-tmp/` holds exactly one entry, that temporary file, and the worktree and branch
    still exist. On macOS,
    `cargo test -p puck --test memory_carry r31_an_unremovable_temporary_file` reports `1 passed`.
    Elsewhere the test compiles out, and that count is `0`.
  - [ ] `grep -n -i -B2 'after_apply' cmd/puck/memory_carry.rs` shows a `#[cfg(test)]` line among
    the two lines above the match that declares the hook's item. When the item is a static, its
    name is `AFTER_APPLY`, and a `thread_local!` wrapper may sit between the two. `just ci` passes,
    and it builds the non-test targets, so no code outside tests calls the hook.
  - [ ] In-crate test of `carry()`: the primary's `x/MEMORY.md` holds `h\n`, the worktree's holds
    `h` and `x`, and the primary's `.claude/.puck-carry-tmp/` holds a regular file
    `4242-0`. The `after_apply` hook truncates the primary's `x/MEMORY.md` to zero bytes. `carry()`
    returns `memory-harvest-failed` with exit 4, and its written paths include the primary's
    `x/MEMORY.md`. `.claude/.puck-carry-tmp/4242-0` still exists, so the sweep did not run. Control, in the
    same test: with the hook unset, `carry()` returns the report, and that file no longer exists.
  - [ ] An ignored-memory fixture with a landed branch whose worktree holds the ignored note
    `x/n.md`, with no primary copy. The primary's `.claude/agent-memory/x/` exists, and the
    primary's `.claude/.puck-carry-tmp` is a symlink to a directory outside the primary's `.claude/`.
    `delete-branch` exits 3. Stderr's first line begins `memory-harvest-failed:` and contains
    `.claude/.puck-carry-tmp`. The link's target directory is unchanged, the primary
    holds no `x/n.md`, and the worktree and branch still exist. The same holds when
    `.claude/.puck-carry-tmp` is a regular file: its bytes are unchanged afterwards.
  - [ ] An ignored-memory fixture with a landed branch whose worktree holds the ignored note
    `.claude/agent-memory/.puck-carry-tmp/1-0` with the bytes `b`, with no primary copy. The
    primary's `.claude/.puck-carry-tmp/` holds one regular file, `4242-0`. `delete-branch` exits 0.
    Afterwards the primary's `.claude/agent-memory/.puck-carry-tmp/1-0` holds `b`, the primary's
    `.claude/.puck-carry-tmp/` is empty, and stderr carries
    `memory: removed 1 stale carry temporary file(s)`. A build that keeps its temporary directory
    inside the store, at `.claude/agent-memory/.puck-carry-tmp/`, fails this criterion on any
    volume: it either refuses the note or sweeps it.
  - [ ] In-crate test of `carry()`: the worktree's note `x/n.md` is byte-identical to the primary's,
    so the carry writes nothing. The `after_apply` hook deletes the primary's `x/n.md`. `carry()`
    returns `memory-uncarried` with exit 1, and its written paths are empty.
  - [ ] In-crate test of `carry()`, where `<p>` is the test process's id (`std::process::id()`): the
    worktree holds the ignored note `x/n.md`, with no primary copy. The primary's
    `.claude/agent-memory/x/` exists and is empty, and the primary's `.claude/.puck-carry-tmp/`
    holds a regular file `<p>-0` with the bytes `L`. `carry()` returns the report, the primary's
    `x/n.md` holds the worktree's bytes, and `<p>-0` no longer exists, because the sweep removed it.
    The same holds when the directory holds `<p>-0` and `<p>-1`, each with the bytes `L`. When it
    holds `<p>-0`, `<p>-1` and `<p>-2`, each with the bytes `L`, `carry()` returns
    `memory-harvest-failed` with exit 3, its message contains `<p>-2`, its written paths are empty,
    the primary holds no `x/n.md`, and each of the three files still holds `L`.

- **R34.** Every temporary file R31 writes SHALL be named `<pid>-<n>`, where `<pid>` is the process
  id in decimal and `<n>` a counter in decimal that starts at 0 in each run of R29's operation and
  goes up by one for each name R31 tries. It SHALL lie directly inside the temporary directory
  `<primary>/.claude/.puck-carry-tmp/` (R31). Every such name matches the temporary-name pattern
  `^[1-9][0-9]*-(0|[1-9][0-9]*)$`, compared byte by byte, with `[0-9]` the ASCII digits. After
  R21's check passes, and still under R8's lock, the carry SHALL remove from that directory the
  entries whose names match the pattern, SHALL remove no other entry, and SHALL remove nothing
  outside it:
  - It `lstat`s the primary's `.claude`, then the directory's path. When nothing is at either, the
    sweep ends. When a link or anything other than a directory is at either, it removes nothing and
    prints `memory: could not remove <path>: not a directory`, naming the first of the two that is.
  - Otherwise it `lstat`s each entry directly inside the directory and takes the first of these
    that applies. An entry `lstat` reports as a directory is left, and named on
    `memory: could not remove <path>: a directory`; the sweep does not recurse. An entry whose name
    does not match the pattern is left, and named on
    `memory: could not remove <path>: not a carry temporary file`. Any other entry is removed with
    one `unlink`. A link is removed and its target is not touched.
  - An entry it cannot `lstat`, an `unlink` that fails, and a directory it cannot read are each
    named on one `memory: could not remove <path>: <error>` line.
  - The directory itself is never removed.
  - Each `<path>` it prints is the primary's root joined to the path below it, the whole rendered
    as R36 states, so no part of it puts a raw control byte on a line.

  When it removes one or more entries, the carry prints
  `memory: removed <n> stale carry temporary file(s)` after the counts line. No sweep line changes
  the exit code. R31's failure to remove its own temporary file is not a sweep removal: it is exit 4
  (R31).
  Under the lock every file the carry wrote in the directory is stale: R31 removes its own temporary
  file before the lock is released, and no placement or append of the carry resolves into the
  directory (R31, R6).
  Every directory the carry creates is reported among the written paths, each on its own `written:`
  line (§6.2), so a later failure in the same run is exit 4 and lists it, and exit 3 never stands
  over a created directory. In the merge verbs, a refusal made after the carry by the verb itself
  is included: `puck-merge.md` R48 raises it to exit 4 with these lines. A directory a
  crash leaves behind outside the temporary directory is never swept; the worktree survives a
  crash, and its next carry writes into that directory.
  *Anchors: F-G9 — *"NOT accepted: fix it. Offered fix direction: sweep stale temp names on the next
  carry"*. F-TMPDIR — *"The cleanup then empties only that directory and never deletes by name
  among real notes"*. F-SWEEP — *"only files named like temp files could be deleted, not every
  file, a .git file included. Anything else left in the directory gets named on a 'could not
  remove' line instead."* `P-SecurityLayered` — "a control that errors denies rather than passes
  through": the sweep deletes files, so it never follows a link, never recurses, and reports its
  own failures without widening what it removes. `puck-merge.md` R6 — exit 3 means nothing was
  modified, which a created directory would contradict. Rejected: sweeping anything outside the
  temporary directory (§1.5); removing empty directories, which cannot tell one the carry made from
  one another writer made. F-WRITTEN — *"Directory gets a line"*. Rejected by Peter: reporting files
  only.
  The claim that everything removed is stale was checked against every path the carry composes,
  in R31's Anchors: each destination, sidecar, created directory and appended `MEMORY.md` lies
  under the primary's `.claude/agent-memory/`, and R6 refuses a link on the way to any of them, so
  none resolves into `.claude/.puck-carry-tmp/`. A temporary file is the sweep's own. A note that
  shares an inode with a file in the directory keeps its own name, because the sweep removes names
  with `unlink` and never truncates. Writers other than the carry are covered only by the name. A
  file another writer puts in the directory under a name that matches the pattern is removed by
  the next sweep. Under any other name it is named and left (F-SWEEP). The `lstat`
  of `.claude` is mine. R6 already refuses a link at `.claude` for every population file, so a run
  that reaches the sweep has seen none there, and the sweep's own `lstat` keeps that true at the
  sweep, one directory away from the store R6 walks. `P-SecurityLayered` — "a control that errors
  denies rather than passes through". Escaping the printed names is mine, on Warden's spec-stage
  finding L1 (activity 8948): the sweep now names any entry another writer leaves in the directory,
  under any name, so a newline in that name would forge a `memory:` or `written:` line.
  `V-Consistency` — "the same problem gets the same shape": R30 escapes a name in the store with
  this function, and R29 refuses a key that cannot be printed.
  The sweep's rules for what it cannot remove are mine. The name test is Peter's ruling (F-SWEEP).
  Its pattern is mine: it is the grammar R31 writes and nothing wider, so a name the carry never
  writes, such as `007-1`, is left. `P-SecurityLayered` — a control fails open when it "does not
  enumerate the permitted": the pattern lists the names the sweep may remove, and anything outside
  it, a name that is not UTF-8 included, is left. One pattern serves the writer's unit test and the
  sweep, so the two cannot disagree. The order, a directory before a name, is mine: every
  subdirectory gets the `a directory` line, whatever its name, as before this amendment.
  `V-Consistency` — "the same problem gets the same shape". A counter that starts at 0 in each run
  is mine. `P-TestableByDesign` — the specification "names the observable behavior and the
  injection seams that make it testable, rather than leaving the implementer to discover there is no
  seam": R31's criterion on taken names has to know the first name the carry tries, and a counter
  shared by the whole process, as the delivery-1 build has it (`TMP_COUNTER` in
  `cmd/puck/memory_carry.rs` at `dd936e5`), is advanced by every test running beside it in that
  process. A process that runs one carry writes the same names under either counter. Rejected:
  keeping the counter per process and reading its value in the test, which races with those tests.
  Rejected: recursing into a subdirectory. The carry never
  creates one, so a subdirectory there is another writer's. Rejected: refusing the run when the
  directory is a link. The check has passed by then and every file is carried, and the next
  placement through the link refuses (R31). Residual, named: a writer that replaces the directory
  with a link between the sweep's `lstat` and its `unlink`s turns the removals onto the link's
  target. Since F-SWEEP those removals reach only the entries there whose names have the form R31
  writes, and every other entry in the target is named and left; that narrowing is the risk Peter's
  option text names, *"a symlink swapped in by another writer"*. Such a writer already holds
  write access to the store under the same user, so the window
  gives it nothing it lacks. `P-SecurityLayered` — a layer that "exceeds its marginal risk
  reduction is defense-in-*breadth*, not depth, and is not added": removing through a descriptor
  opened without following a link would close the window, and it protects nothing that user could
  not already remove.
  The criteria on lost notes are Puck's request (activity 8872's next step) and are neutral between
  fix shapes: each passes for a build that carries the note and keeps it, and for one that refuses
  with the worktree intact. Of the four fixtures, only the first is expected to fail against the
  delivery-1 build (`dd936e5`). That expectation is inherited from Warden's derivation (activity
  8865), made with a Python port of the name rules and not run in Rust. By my reading of that
  build's code, not run either, the second and third pass against it through the refusals this
  amendment drops, and the fourth passes because that build's sweep matches only names of its old
  pattern, which `k.md` is not. Against the amended design, the second and third show that dropping
  those refusals loses no note, and the fourth is Warden's spec-stage H1 (activity 8948): a
  byte-identical note under the store's `.puck-carry-tmp/`, which a temporary directory inside the
  store would have swept at exit 0. Outcome 1 says "outside the temporary directory" on Warden's
  spec-stage L3, so that a build which leaves the only copy of `b` in that directory does not pass.
  Superseded (revision 7, as amended 2026-10-28 again): "After R21's check passes, and still under R8's lock, the carry SHALL empty that directory", removing "every entry directly inside the directory that `lstat` does not report as a directory" — Peter ruled that only temp-named entries are removed and every other entry is named (F-SWEEP, activity 9049).
  Superseded (revision 7, as amended 2026-10-28 again): "Rejected: removing only names of the `<pid>-<n>` form inside the directory. The ruled option text empties the directory, and R31 already keeps every note of the carry out of it, so the name would protect only a file another writer put in the carry's directory." — the reason still holds for the carry's own notes; Peter ruled the other way for what other writers leave there under a name the carry never writes, such as a worktree's `.git` file, which is named and never deleted (F-SWEEP, activity 9049).
  Superseded (revision 7, as amended 2026-10-28 again): "`<n>` a per-process counter" — a test could not know the first name the carry tries (above).
  Superseded (revision 7, as amended 2026-10-28 again): S-CARRY-16's "`.claude/.puck-carry-tmp/` holds only `7-3/`" and "`memory: removed 3 stale carry temporary file(s)`", and the unit test's `^[0-9]+-[0-9]+$` — `keep.md` is now left and named (F-SWEEP), and the pattern is the grammar R31 writes.
  Superseded (revision 7, as amended 2026-10-28): the fourth fixture "the worktree holds `.PUCK-CARRY-TMP/1-0` (store-relative) with the bytes `b` … On a case-insensitive volume, such as this repository's gate platform, that spelling opens the temporary directory" — with the directory beside the store, that spelling is an ordinary note directory under `.claude/agent-memory/`, so it can tell apart only a build that keeps the directory inside the store, which R31's plain-spelling criterion already fails on every volume, while it passed vacuously on a volume that does not fold case (Warden's spec-stage M3). The U+212A KELVIN SIGN fixture M3 asked for is not added, for the same reason.
  Superseded (revision 7, as amended 2026-10-25): "Every temporary file R31 writes SHALL be named `.<file>.puck-carry-tmp-<pid>-<n>` … The pattern `^\..+\.puck-carry-tmp-[0-9]+-[0-9]+$` matches that scheme and nothing else the carry or `puck home` writes. For the carry this holds by construction" and the sweep of every matching regular file across the store — the sidecar of a note named `..puck-carry-tmp-1-0` matched, so the claim was false (activity 8865, H1), and Peter ruled F-TMPDIR.
  The link `2-2` in S-CARRY-16 is mine, on the test review of the delivery-1 build (activity 9091).
  The sweep's per-entry `lstat` was not told apart from a `stat` that follows links: the only link
  pointed at a file, which either call reports as not a directory. A link with a temporary name
  that points at a directory is removed under `lstat` and is left and named `a directory` under
  `stat`. `P-CheckCoversTheClaim` — "Key the check on the attribute the claim is about": the
  sweep's rule is about what the entry is, not what it points to. By my reading of the build's
  `sweep` (`cmd/puck/memory_carry.rs` at `21adbe3`), not run, it calls `fs::symlink_metadata` for
  each entry and passes this leg.
  Superseded (revision 7, as amended 2026-10-28 a fourth time): "Each `<path>` it prints is the primary's root, as it is (G14), joined to the path below the root, escaped with R30's function" — R36 renders the whole path, so a control character in the primary's root no longer reaches the line (`#4369`, which closes G14).
  Superseded (revision 7, as amended 2026-10-28 a third time): S-CARRY-16's four entries, with one link `1-1` pointing to a file, and "`memory: removed 2 stale carry temporary file(s)`" — a sweep that followed links passed it (activity 9091).*
  - [ ] Unit test: the name the carry builds for a temporary file matches the temporary-name
    pattern, and the file's path is `<primary>/.claude/.puck-carry-tmp/` followed by that name. The
    test that decides whether the sweep may remove a name accepts `1-0`, `12-10`, `4242-0` and
    `4294967295-18446744073709551615`. It rejects `0-0`, `007-1`, `1-01`, `1-`, `-1`, `1-1.md`,
    `keep.md`, `1_1`, `.git`, the bytes `1-` followed by `0xff`, and `١-٠`, written with the
    Arabic-Indic digits U+0661 and U+0660.
  - [ ] S-CARRY-16: an ignored-memory fixture with one note to carry. The primary's
    `.claude/.puck-carry-tmp/` holds five entries:
    - a regular file `4242-0`;
    - a regular file `keep.md`;
    - a symlink `1-1` pointing to a file outside the store;
    - a symlink `2-2` pointing to a directory outside the primary's `.claude/`, which holds a
      regular file `8-8`;
    - a directory `7-3/` holding a regular file `9-9`.

    The primary's `.claude/agent-memory/x/` holds a regular file `.n.md.puck-carry-tmp-4242-0`.
    After `delete-branch` exits 0, `.claude/.puck-carry-tmp/` holds only `keep.md` and `7-3/`,
    `keep.md` holds its prior bytes, and `7-3/9-9` still exists. The two links' targets are
    unchanged, `8-8` included, and `x/.n.md.puck-carry-tmp-4242-0` holds its prior bytes. Stderr
    carries `memory: removed 3 stale carry temporary file(s)`, a line beginning
    `memory: could not remove ` that ends `/.claude/.puck-carry-tmp/keep.md: not a carry temporary file`,
    and a line beginning `memory: could not remove ` that ends `/.claude/.puck-carry-tmp/7-3: a directory`.
    No stderr line contains `2-2: a directory`.
  - [ ] An ignored-memory fixture with a landed branch and one note to carry, whose primary's
    `.claude/.puck-carry-tmp/` holds four regular files, `007-1`, `1-1.md`, `4242-0x` and `.git`,
    each with the bytes `k`. After `delete-branch` exits 0, each of the four still holds `k`, and
    stderr carries exactly four lines that begin `memory: could not remove `, one for each file,
    each ending `/.claude/.puck-carry-tmp/<name>: not a carry temporary file` with that file's name
    as `<name>`. No stderr line begins `memory: removed`.
  - [ ] An ignored-memory fixture with a landed branch and one note to carry, whose primary's
    `.claude/.puck-carry-tmp/` holds only a directory named `d`, the byte `0x0a`, then `e`. After
    `delete-branch` exits 0, stderr carries a line beginning `memory: could not remove ` that ends
    `/.claude/.puck-carry-tmp/d\x0ae: a directory`, and no stderr line begins `e: `.
  - [ ] An ignored-memory fixture with a landed branch whose worktree's ignored note `x/n.md` is
    byte-identical to the primary's, so nothing is placed. The primary's
    `.claude/.puck-carry-tmp` is a symlink to a directory outside the primary's `.claude/` that holds
    a regular file `1-0`. `delete-branch` exits 0. Stderr carries a line beginning
    `memory: could not remove ` that ends `/.claude/.puck-carry-tmp: not a directory`,
    and `1-0` in the link's target still exists.
  - [ ] Step-level test: note `x/n.md`, with the primary's `.claude/agent-memory/` present, its
    `.claude/agent-memory/x/` absent and its `.claude/.puck-carry-tmp/` absent. After apply, the
    report's written paths are `<store>/x`, `<primary>/.claude/.puck-carry-tmp` and
    `<store>/x/n.md`, in that order, where `<store>` is `<primary>/.claude/agent-memory`.
  - [ ] An ignored-memory fixture with a landed branch whose worktree holds the ignored notes `x/a.md`
    and `y/b.md`, with no primary copy of either. The primary's `.claude/agent-memory/` exists and is
    writable and holds no `x/`, and the primary's `.claude/` holds no `.puck-carry-tmp/`. The
    store's `y/` exists at mode `0500`, restored in teardown. `delete-branch` exits 4, stderr's
    first line begins `memory-harvest-failed:`, and stderr carries exactly three lines that begin
    `written: `, in this order: one ending `/.claude/agent-memory/x`, one ending
    `/.claude/.puck-carry-tmp`, then one ending `/.claude/agent-memory/x/a.md`.
  - [ ] Lost notes, neutral between fix shapes. Each fixture is an ignored-memory fixture with a
    landed branch, and in each a worktree note holds the bytes `b`. A run of `delete-branch`
    passes when one of two outcomes holds, and fails on any other:
    - it exits 0, a file outside the temporary directory, under the primary's
      `.claude/agent-memory/`, holds `b` afterwards, and every primary-store file that existed
      before the run holds its prior bytes;
    - it exits 3 or 4, the worktree and branch still exist, the worktree's note still holds `b`,
      and every path on a `written:` line exists afterwards.

    The four fixtures:
    - the primary holds `x/..puck-carry-tmp-1-0` with the bytes `a`, and the worktree's
      `x/..puck-carry-tmp-1-0` holds `b`;
    - the worktree directory is named `wt.puck-carry-tmp-1`; the primary holds `x/.n` with the bytes
      `a` and `x/.n.carried-wt.puck-carry-tmp-1` with the bytes `c`, and the worktree's `x/.n`
      holds `b`;
    - the worktree holds `x/.n.md.puck-carry-tmp-1-0` with the bytes `b`, and the primary has no
      copy;
    - the worktree holds `.puck-carry-tmp/k.md` (store-relative) with the bytes `b`, and the
      primary's store holds `.puck-carry-tmp/k.md` with the bytes `b`, so the note is classified as
      byte-identical and nothing is written for it.

- **R8.** R29's operation SHALL run its classification, writes and check under
  `libs/upstream-core/lock.rs#acquire`, on `<git-common-dir>/<plugin>/memory-carry/lock`, the path
  `puck home` builds today (`home.rs:1440`). It takes the lock only after R30's population came
  back non-empty. `LockError::Locked` after `acquire`'s 5 s is `memory-harvest-failed` with nothing
  written. Its message is the carry's own text, `the agent-memory store lock is held by another
  carry`, and never `LockError`'s Display, which names the docs cache. The lock serialises `puck`'s
  own writers. Every other writer is covered by R31.
  *Anchors: `V-Consistency` — one lock path for every `puck` writer of the store, already shared by
  contract with `puck home`'s R10.
  Superseded (revision 1): the lock was held by a `puck hook memory-carry` carry-out that also wrote receipts — the receipts and that verb left with F-TD.*
  - [ ] An ignored-memory fixture with a landed branch and an ignored note has the lock held by the
    test for 6 s. `delete-branch` exits 3 `memory-harvest-failed`, nothing is written to the primary
    store, and the worktree and branch still exist.
  - [ ] With the lock held the same way, the hook exits 0, and its `systemMessage` contains
    `memory-harvest-failed` and `the agent-memory store lock is held by another carry`, and does not
    contain `docs cache`.
  - [ ] A hook run on S-CARRY-5's re-including fixture (empty population) leaves no
    `<git-common-dir>/<plugin>/memory-carry/` directory where none existed before the run.

### B. The check

- **R21.** After the writes, and still under R8's lock, R29's operation SHALL check every population
  file. A file not named `MEMORY.md` passes when the primary store holds it byte for byte at the same
  relative path, or when R7's already-carried predicate holds. A `MEMORY.md` passes when every
  non-blank line of it is among the primary's lines, compared after the line normaliser removes
  trailing whitespace. That normaliser is one function in `libs/merge-core/memory.rs`, used by both
  R6's append and this check.
  A file that fails produces one of two errors:
  - when the harvest wrote nothing, `memory-uncarried` (exit 1), with its `carry:` lines;
  - when it wrote something, `memory-harvest-failed` (exit 4), whose tail carries one
    `written: <path>` line per written path (§6.2), then the failing files' `carry:` lines.
    `memory-uncarried` is never printed at exit 4.

  The hook reports either one as a notice.
  *Anchors: `#4138` (Warden, `#3641` merge gate) — "run the memory guard AFTER the harvest, with a
  rule that MEMORY.md passes when its lines are a subset of the primary's"; F-SC — *"never loses, at
  worst refuses"*; `P-CheckCoversTheClaim` — "Check a correction by the predicate it corrects": the
  harvest is checked by the predicate the stand-in already enforces. This closes activity 5422's
  finding 5. `error.rs:672` pins `memory-uncarried` to exit 1, which is why exit 4 takes the
  harvest's id.
  Superseded (revision 1): byte identity for every file, `MEMORY.md` included, or the branch-tip blob — byte identity contradicted the merged index (5422 finding 5), and F-SC dropped the blob condition.*
  - [ ] Unit test: a worktree `MEMORY.md` holding `a` and `b` with one trailing space, against a
    primary holding `a` and `b`, passes.
  - [ ] Unit test: a worktree `MEMORY.md` holding `a` and `b` against a primary holding `a` fails,
    naming `MEMORY.md`. Blank worktree lines are never required.
  - [ ] Step-level test: the harvest step returns with nothing written; the test deletes the primary
    copy of a carried-identical note; the check returns `memory-uncarried` (exit 1). Rendered through
    the verb's stderr function (R31), its first line begins `memory-uncarried:`. This test is
    `puck-merge.md` S-DEL-26, and it carries the assertions of
    `r21_standin_recovery_output_is_the_manual_cp_line_only`, which `puck-merge.md` R48 moves here.
  - [ ] Step-level test: the harvest step appends to `MEMORY.md`; the test truncates the primary
    `MEMORY.md` to zero bytes; the check returns `memory-harvest-failed` (exit 4). Rendered through
    the verb's stderr function, its tail carries the line `written: <path>` for the primary's
    `MEMORY.md` and a `carry:` line for `MEMORY.md`.

- **R35.** R21's check SHALL return a proof when it passes, and every public entry point of
  `libs/merge-core/cleanup.rs` that can remove a worktree SHALL require one. The proof is the type
  `merge_core::memory::MemoryCarried`. It is declared in a module of its own,
  `libs/merge-core/carried.rs`, which `libs/merge-core/merge_core.rs` declares without `pub` and
  `libs/merge-core/memory.rs` re-exports with `pub use`:
  - It is a struct with named fields, and no field is public. It implements none of `Clone`,
    `Copy` and `Default`, and its `#[derive(…)]` names no trait other than `Debug`, `PartialEq` and
    `Eq`.
  - It records three things: the primary checkout's root the check was given; the worktree root
    its population was computed from, or that there is none; and the no-commit policy tree its
    population was fed, or that there is none.
  - It is built in one place, the function `issue_memory_carried` in `carried.rs`, which is
    `pub(crate)` and whose body holds the only struct expression of the type. `carried.rs` holds
    nothing else but the type, its accessors taking `&self`, and that function. It never writes
    `Self`, and it holds no `impl` of a trait for the type.
  - `issue_memory_carried` is called in two places, both in `libs/merge-core/memory.rs`. One is the
    check, which returns a proof when every file of the population it was given passes, an empty
    population included. The other is `memory::no_worktree_proof`, which takes a
    `cleanup::DeleteReceipt` and returns a proof that records no worktree when the receipt names
    none, and returns none when the receipt names a worktree. No `#[cfg(test)]` item makes a proof
    another way: a test obtains one from these two functions.
  - The check takes R30's population value, never a list of paths. `memory::Population` has no
    public field and no public constructor, implements no `Default`, and is made only by R30's
    population function. It records the worktree root it was computed from and the policy tree it
    was fed, and the check copies both into the proof. So no caller can assemble an empty
    population to make the check pass.

  `cleanup::execute`, `cleanup::execute_staged` and `cleanup::worktree_execute` SHALL each take a
  `MemoryCarried` by value. Before any guard and any removal, each compares the proof with its
  receipt and its repository, on three attributes:
  - **The worktree.** The proof's worktree against the receipt's (`DeleteReceipt::worktree()`,
    `WorktreeReceipt::path()`), both canonicalised with
    `libs/merge-core/worktree.rs#lenient_canonical`. A proof that records no worktree matches only
    a receipt that names none.
  - **The primary.** For a proof that records a worktree, the proof's primary root against
    `merge_core::primary::workdir(repo)`, both canonicalised the same way.
  - **The policy.** In `execute` and `execute_staged`, whose `DeleteReceipt` carries no policy
    tree, the proof matches only when it records none. In `worktree_execute` the proof's policy
    tree equals `WorktreeReceipt::no_commit_policy()`, both none included.

  A mismatch on any of the three is exit 3 `operational-failure` with nothing modified, and in
  `execute_staged` it is `ExecuteError::NothingModified`. The removal primitives
  `worktree::remove_worktree_directory` and `worktree::remove_tree` stay `pub(crate)`. R29's
  operation returns the proof with its report. `puck merge delete-branch` and `delete-worktree`
  pass it to their removal (`puck-merge.md` R48). `puck home delete` passes step (4)'s proof to
  step (6), or `memory::no_worktree_proof`'s when there is no tree on disk and step (4) runs no
  carry (`puck-home.md` R9). The hook (R32) removes no worktree, and it drops its proof.
  *Anchors: F-TOKEN — *"the carry's check returns a value the removal step requires"*.
  `P-GuaranteeByMechanism` — "Enforce a guarantee with a mechanism that fails loudly when violated
  — a test, schema constraint, type, lint or hook — never with a convention a future reader must
  recall", and its Why names "a type-level token". Before this, the order was a convention written
  in a doc comment (`cleanup::predicate`, `libs/merge-core/cleanup.rs` in the delivery-1
  build): "A caller that runs
  [`execute`] without the carry deletes ignored memory with no signal". That is a silent-failure
  class, which the principle structuralizes "on first sighting". What the type proves is that R21's
  check passed for this worktree, not that the carry ran, and that is the property removal needs.
  `P-CheckCoversTheClaim` — "Key the check on the attribute the claim is about": the claim is that
  every ignored file is held by the primary. A caller that runs the check and skips the carry gets
  `memory-uncarried` instead of a proof whenever a file is uncarried, and a proof when nothing needed
  carrying. The binding to a worktree, the private population and the canonicalised comparison are
  mine. Without the binding, a proof made for one worktree would let another be removed. Without
  the private population, `memory::check` with an empty list would make a proof for any worktree.
  `puck home delete` gives the carry its canonical target, while the merge verbs give it the
  receipt's own path, so the paths are compared canonicalised. The mismatch refusal reuses
  `operational-failure` (`puck-merge.md` R7) and adds no identifier, so R6's per-variant pin is
  unchanged. Rejected: `#[must_use]` on the report, a warning that `let _` silences. Rejected: a
  proof taken by reference, which one proof could pass to two removals. Rejected: a type with no
  worktree in it, which a proof for another worktree satisfies.
  Binding the primary and the policy is mine, on Warden's spec-stage finding M1 (activity 8948).
  The check's verdict turns on three inputs, and the proof bound only one: a check given the
  worktree as its primary passes trivially, and a population built with no policy for
  `delete-worktree`'s no-commit case is empty, so either made a proof that removed ignored notes.
  `P-CheckCoversTheClaim` — "Key the check on the attribute the claim is about": the proof claims
  that this repository's primary holds this worktree's ignored files under this policy, so the
  comparison covers all three. The comparison sits where the proof is spent, beside the worktree
  comparison, so a proof from any population function is held to the receipt it is spent on.
  Rejected: building the population from the receipt, Warden's first fix. The hook (R32) has no
  receipt, so a population function that takes none must remain, and a proof made from it would
  still pass a removal unless the removal compares; with the comparison, a second signature adds
  no guarantee. Rejected: deriving the primary inside the check. The check would still not know
  which repository the proof is later spent on. A proof that records no worktree authorises the
  removal of a branch alone, which loses no memory, so its primary is not compared.
  The construction checks are mine, on Warden's spec-stage finding M2. A struct with fields
  private to its module can be built only by a struct expression inside that module, so the checks
  key on struct expressions and on the one function that writes one, never on return types, which
  `-> Self`, an `impl From` or a wrapper type escape. `P-CheckCoversTheClaim` — "Key the check on
  the attribute the claim is about". The module of its own is what makes the count exact: the grep
  ranges over a file that holds only the proof, where a ban on `Self` and on trait impls costs
  nothing. `V-Simplicity` — "Choose the smallest mechanism that solves the problem": one small file
  and thirteen one-line commands, where a source-parsing gate would be a new mechanism. Rejected: the return-type
  grep and the reading check of the revision this replaces. Rejected: `#[cfg(test)]` constructors,
  which would make the counts depend on what tests do; every test this spec names can get its proof
  from the check or from `memory::no_worktree_proof`. The baseline-and-one-edit rule exists because
  stable rustdoc does not check a `compile_fail` example's error code, so an example passes on any
  compile error. Only a baseline that compiles, plus one edit, ties the failure to that edit.
  `Population` keeps a one-line grep. It is built by the walk inside the population function, which
  cannot move out of `memory.rs` without moving that function. Two residuals are named, not
  covered. A constructor of `Population` written `-> Self` inside `memory.rs` escapes the grep;
  such a constructor is code inside the module that owns the walk. `unsafe` code that transmutes
  into either type escapes every check here; the only `unsafe` block in `merge-core` is
  `libs/merge-core/test_support.rs:48` at `3f0ee0b`.
  The three changes below are Puck's call on the three Lows of the security read of the second
  2026-10-28 amendment (`#3614` activity 9041, trust-then-retro). How each is pinned is mine.
  Comparing the policy in `execute` and `execute_staged`, and the row that tests it, answers the
  first: the clause had no criterion, so a build that skipped it passed every row. The code allows
  the case: `DeleteReceipt` holds no policy, and `memory::population` takes one from any caller
  (`libs/merge-core/memory.rs` at `dd936e5`), so a proof from a population fed a policy can be spent
  on a branch's removal. The read judged that harmless, because `feed_committed_policy`
  (`libs/merge-core/content.rs`) only adds an ignore rule, so such a population would be a superset.
  That is an inference about how the library orders an added rule against the worktree's own
  `.gitignore`, and neither the read nor I measured it. `P-CheckCoversTheClaim` — "Key the check on
  the attribute the claim is about": the proof claims a check under the policy its removal implies,
  and comparing it makes the inference unnecessary. Rejected: dropping the clause, which would rest
  on that inference. The field and derive commands answer the second: §7 runs every grep criterion,
  and a reading check is not one. The derive check on `MemoryCarried` is an allowlist, as the
  requirement states it. `P-SecurityLayered` — a control fails open when it "does not enumerate the
  permitted": a check that only bans `Clone`, `Copy` and `Default` passes a derive that builds the
  type from outside, such as `Deserialize`. The `impl … Default for Population` command covers the
  hand-written impl that a derive grep cannot see. Dropping comment lines from the `Population`
  return-type grep answers the third: a doc comment holding `-> Population` made "exactly one line"
  false. `V-Consistency` — "the same problem gets the same shape": the `carried.rs` greps already
  drop them.
  Superseded (revision 7, as amended 2026-10-28 again): "**The policy.** In `execute` and `execute_staged` the proof records no policy tree" with no criterion — a build that skipped the comparison passed every row (activity 9041).
  Superseded (revision 7, as amended 2026-10-28 again): the criterion "no field of `MemoryCarried` or `Population` carries a visibility modifier … the one above `Population` names no `Default`", a reading check — §7 runs every grep criterion and no command re-ran it (activity 9041).
  Superseded (revision 7, as amended 2026-10-28 again): "`grep -n -E -- '-> .*Population' libs/merge-core/memory.rs` prints exactly one line" — a doc comment holding `-> Population` made it false (activity 9041).
  Superseded (revision 7, as amended 2026-10-28): "`grep -n -E -- '-> .*MemoryCarried' libs/merge-core/*.rs` prints exactly two lines" — a constructor written `-> Self`, an `impl From` or a wrapper type escapes it, and the `#[cfg(test)]` constructors the requirement then permitted made "exactly two" false (Warden's spec-stage M2).
  Superseded (revision 7, as amended 2026-10-28): "Outside `#[cfg(test)]` items, every expression in `libs/merge-core/memory.rs` that builds a `MemoryCarried` … lies in the body of the check or of the no-worktree function" — a reading check that no command re-runs (M2); the module of its own replaces it with counts.
  Superseded (revision 7, as amended 2026-10-28): "It records the worktree root its population was computed from, or that there is none" as the proof's only binding — a check given the worktree as its primary, or a population built with no policy, made a proof that removed ignored notes (Warden's spec-stage M1).
  The wording of the two doc-test criteria is mine, on the test review of the delivery-1 build
  (activity 9091) and the code-quality review (activity 9092). This workspace is edition 2024
  (`Cargo.toml`'s `[workspace.package]`, which `libs/merge-core/Cargo.toml` inherits). Its
  doctests that can be merged run in one binary and its `compile_fail` examples run on their own,
  so the command prints one `test result:` line for each group and no single line reads 8. Inherited, not measured here: the test author ran both commands
  at `21adbe3` (toolchain 1.94.1) and read `1 passed` then `7 passed` for `MemoryCarried`, and
  `1 passed` then `1 passed` for `Population`, with the `no_run` example labelled `- compile ... ok`
  and each `compile_fail` example `- compile fail ... ok`. `P-CheckCoversTheClaim` — "Key the check
  on the attribute the claim is about": the claim is that the baseline compiles and each edit does
  not, so the criterion names the label of each, and `0 failed` on both lines, which a sum of passes
  alone could hide. Rejected: naming each line's count in order, which pins how rustdoc groups the
  examples rather than what they prove.
  Superseded (revision 7, as amended 2026-10-28 a third time): "`cargo test -p merge-core --doc MemoryCarried` reports `8 passed`" and "`cargo test -p merge-core --doc Population` reports `2 passed`" — edition 2024's merged doctests print two `test result:` lines, `1 passed` then `7 passed`, and `1 passed` then `1 passed`, so neither count can print (activity 9091).*
  - [ ] The doc comment of `MemoryCarried` carries one `no_run` example and seven `compile_fail`
    examples. The `no_run` example is a function that takes a repository, two
    `cleanup::DeleteReceipt`s, one `cleanup::WorktreeReceipt` and three proofs `p1`, `p2` and `p3`.
    It calls `cleanup::execute` with `p1`, `cleanup::execute_staged` with `p2` and
    `cleanup::worktree_execute` with `p3`, each call on a line of its own and each proof written as
    a bare identifier. Each `compile_fail` example is the `no_run` example with exactly one line
    changed:
    - three examples each drop the proof from one of the three calls;
    - one replaces `p1` with `MemoryCarried::default()`;
    - one replaces `p1` with `p1.clone()`;
    - one replaces `p2` with `p1`, so that one proof is passed to two removals;
    - one replaces `p1` with a struct expression of `MemoryCarried` that names every one of its
      fields, each with a value of that field's type.

    `cargo test -p merge-core --doc MemoryCarried` prints exactly two lines that begin
    `test result:`. Each reports `0 failed`, and their passed counts sum to 8. The line naming the
    `no_run` example ends `- compile ... ok`, and seven lines end `- compile fail ... ok`.
  - [ ] The doc comment of `Population` carries one `no_run` example and one `compile_fail` example.
    The `no_run` example is a function that takes a primary root, a key and a `memory::Population`
    named `pop`, and passes `pop` to the check, on a line of its own. The `compile_fail` example is
    the `no_run` example with that line changed so that `pop` is replaced by a struct expression of
    `Population` that names every one of its fields, each with a value of that field's type.
    `cargo test -p merge-core --doc Population` prints exactly two lines that begin `test result:`.
    Each reports `0 failed`, and their passed counts sum to 2. The line naming the `no_run` example
    ends `- compile ... ok`, and one line ends `- compile fail ... ok`.
  - [ ] In-crate test `r35_each_compile_fail_example_is_its_baseline_with_one_line_changed` in
    `libs/merge-core/memory.rs` reads `carried.rs` and `memory.rs` with `include_str!` and takes the
    fenced examples in the doc comments of `MemoryCarried` and `Population`. It asserts that each
    of the two has exactly one `no_run` example, that `MemoryCarried` has seven `compile_fail`
    examples and `Population` one, and that each `compile_fail` example has as many lines as its
    item's `no_run` example and differs from it in exactly one line. Seeded red, run once by the
    acceptance-test author when reviewing it (§5): a second changed line in one `compile_fail`
    example makes `cargo test -p merge-core r35_each_compile_fail_example` report `1 failed`.
  - [ ] Each of these prints what follows it, on the tree the delivery lands. The `awk` commands
    and the whole-file commands drop comment lines, so a doc comment does not count:
    - `awk '/^pub struct MemoryCarried/,/^}/' libs/merge-core/carried.rs | grep -v '^ *//' | grep -c -w pub`
      prints `1`, the struct's own line, so no field of `MemoryCarried` carries `pub` in any form,
      `pub(crate)` and `pub(super)` included;
    - `awk '/^pub struct Population/,/^}/' libs/merge-core/memory.rs | grep -v '^ *//' | grep -c -w pub`
      prints `1`, so no field of `Population` does;
    - `grep -v '^ *//' libs/merge-core/carried.rs | grep -c 'derive('` prints `1`, and
      `grep -v '^ *//' libs/merge-core/carried.rs | grep -c -E '^#\[derive\(((Debug|PartialEq|Eq)(, )?)*\)\]$'`
      prints `1`, so the one derive in the file names no trait other than `Debug`, `PartialEq` and
      `Eq`;
    - `grep -B1 '^pub struct Population' libs/merge-core/memory.rs | grep -c '^#\[derive('` prints
      `1`, and `grep -B1 '^pub struct Population' libs/merge-core/memory.rs | grep -c -w Default`
      prints `0`, so the derive directly above `Population` names no `Default`;
    - `grep -v '^ *//' libs/merge-core/memory.rs | grep -c -E '^impl.*Default for Population'` prints
      `0`.

    Controls. At `dd936e5` the `Population` field command prints `3`, for its two `pub` fields, and
    the two derive commands on `Population` print `1` and `1`. On scratch copies of the delivered
    `carried.rs`, each with one edit: a field written `pub(crate)` makes the first command print `2`,
    and `Clone` or `Deserialize` added to the derive makes the allowlist command print `0`. On a
    scratch copy of the delivered `memory.rs`, an added `impl Default for Population` makes the last
    command print `1`. (Measured 2026-10-28 on `dd936e5`'s `memory.rs`, on a synthetic `carried.rs`
    of the shape this requirement describes and on a synthetic `memory.rs` with `Population`'s
    fields made private: `1`, `1` and `1` on `carried.rs` before the edits, `1`, `1`, `0` and `0`
    on the synthetic `memory.rs`, and the counts above after each edit. A `///` line holding
    `pub` inside the struct raises the unfiltered count and not the filtered one.)
  - [ ] Each of these prints what follows it, on the tree the delivery lands. Each drops comment
    lines, so a doc example does not count:
    - `grep -v '^ *//' libs/merge-core/carried.rs | grep -c -w 'Self'` prints `0`;
    - `grep -v '^ *//' libs/merge-core/carried.rs | grep -c -E '^impl.* for '` prints `0`;
    - `grep -v '^ *//' libs/merge-core/carried.rs | grep 'MemoryCarried {' | grep -c -v -E '(struct|impl|for|->) MemoryCarried \{'`
      prints `1`, the struct expression;
    - `grep -v '^ *//' libs/merge-core/carried.rs | grep -c -E -- '-> .*MemoryCarried'` prints
      `1`, the return type of `issue_memory_carried`;
    - `grep -rn -F 'issue_memory_carried(' libs/merge-core | grep -v -E ':[0-9]+: *//'` prints
      exactly three lines: the declaration in `carried.rs` and two calls in `memory.rs`;
    - `grep -v '^ *//' libs/merge-core/memory.rs | grep -c -E -- '-> .*Population'` prints `1`, the
      population function's return type.

    Controls, run on scratch copies of the delivered `carried.rs`, each with one addition. An
    `impl From<u8> for MemoryCarried` whose `from` returns `MemoryCarried` and holds a second struct
    expression makes the second grep print `1`, the third `2` and the fourth `2`. An inherent
    `fn again() -> Self` returning `Self { … }` makes the first grep print `2`. A free function that
    pushes a second struct expression into a `Vec<MemoryCarried>` makes the third grep print `2`.
    (Measured 2026-10-28 on a synthetic `carried.rs` of the shape this requirement describes: `0`,
    `0`, `1` and `1` before the additions, and the counts above after each.) At `dd936e5` the last
    prints `1`. On a scratch copy of `memory.rs` with an added `/// returns -> Population` line, it
    still prints `1`, where the same grep without the comment filter prints `2` (measured
    2026-10-28).
  - [ ] Reading check at review, not re-run by `just ci`: of the two calls to
    `issue_memory_carried` in `memory.rs`, one lies in the body of the check and the other in the
    body of `memory::no_worktree_proof`.
  - [ ] `grep -n 'fn remove_worktree_directory(\|fn remove_tree(' libs/merge-core/worktree.rs`
    prints exactly two lines, and each declares a `pub(crate) fn`. Control: at `dd936e5` it prints
    the same two lines.
  - [ ] In-crate test in `libs/merge-core/cleanup.rs`, with two linked worktrees A and B of landed
    branches, and a worktree C in `delete-worktree`'s no-commit case (`puck-merge.md` R47), whose
    receipt carries a no-commit policy tree. Each refusal below is `operational-failure` at exit
    3, in `execute_staged` as `ExecuteError::NothingModified`, and leaves the worktree's
    directory, its registration and its branch, where it has one, in place:
    - `cleanup::execute` given B's receipt and the proof of a passing check on A's population
      refuses, and so do `execute_staged` and the no-worktree proof given with B's receipt;
    - `cleanup::execute` given A's receipt and the proof of a check whose primary root was A's
      own root refuses;
    - `cleanup::execute` given A's receipt and the proof of a passing check on A's population
      computed with `main`'s tip tree as its policy refuses, and so does `execute_staged`;
    - `cleanup::worktree_execute`, with two clean detached worktrees D and E at `main`'s tip,
      given E's receipt and the proof of a passing check on D's population refuses, and given D's
      receipt and the proof of a check on D's population whose primary root was D's own root
      refuses;
    - `cleanup::worktree_execute` given C's receipt and the proof of a check on C's population
      computed with no policy tree refuses.

    Control, in the same test: the proof of a passing check on A's population with the primary's
    root lets `cleanup::execute` remove A, and the proof of a passing check on C's population fed
    C's receipt's policy tree lets `cleanup::worktree_execute` remove C.
  - [ ] Unit test: `memory::no_worktree_proof` returns none for a receipt that names a worktree. For
    a landed branch with no worktree it returns a proof, and `cleanup::execute` given that proof
    deletes the branch.
  - [ ] Unit test: the check over a population holding one file with no primary copy returns no
    proof. It returns that file as uncarried.

### C. The finish hook

- **R32.** `puck hook reclaim-agent-target` SHALL run R29's operation on the worktree it has resolved.
  Resolution is its existing guard 2: the linked `agent-<agent_id>` under `.claude/worktrees/`, with
  `cwd` inside it. The operation runs straight after that resolution and before any `target/` check,
  with no policy tree. Its outcome never changes whether `target/` is reclaimed. When resolution
  returns `Skip` or a refusal, no harvest runs. The verb still exits 0 on every input and prints at
  most one `systemMessage` JSON line. Its text is the memory part, then ` | `, then the existing
  reclaim part (`agent-worktree target/ reclaim: …`, unchanged). Either part is left out when it has
  nothing to say. The memory part is one of:
  - absent, when nothing was written, nothing skipped, and the check passed;
  - `agent-worktree memory: <c> copied, <m> merged, <k> conflicts`, followed by one
    `; skipped symlink <path>` for each link left out;
  - `agent-worktree memory: NOT carried — <reason-id>: <first line of the error>`, on any failure.

  The memory part is cut to 1,000 characters, ending in `…` when cut. A failure also writes
  `reclaim-agent-target: <memory part>` to stderr. The primary checkout's root that R29 takes is
  resolved as `puck home` resolves it (`cmd/puck/home.rs`, `Home::discover`): the workdir of the
  repository opened at the resolved worktree's git common directory. A common directory with no
  workdir, or one that cannot be opened, is a `NOT carried — operational-failure` memory part, and
  nothing is written. The carry runs under its own `catch_unwind` inside the verb, separate from the
  verb-wide one in `cmd/puck/hook.rs`. A panic in it renders the memory part
  `agent-worktree memory: NOT carried — operational-failure: internal panic`, and the `target/`
  reclaim then runs as it would otherwise. A failure refuses the whole population: one FIFO in the
  store, or the first write error, leaves every not-yet-carried file uncarried (G2).
  *Anchors: F-B and F-G2 — the harvest runs inside the existing invocation, and its failure gets one
  `systemMessage` and no failure machinery; F6 — a failed carry is loud, which a panic swallowed by
  the verb-wide handler would not be; F-HYB — exit 0 on every input;
  `cmd/puck/hook.rs` module doc — "Every verb in this group MUST exit 0 on every input". The
  placement before the `target/` checks is required, not a preference: `reclaim` returns `Skip` when
  there is no `target/` (`hook_reclaim.rs:680–681`), and a memory-only dispatch, the loss this task
  was filed for, has none. Rejected: a separate registration, and a marker file on failure (§1.5).*
  - [ ] S-CARRY-1: an ignored-memory fixture holds linked worktree `.claude/worktrees/agent-abc123`
    with an ignored `.claude/agent-memory/x/n.md` and no `target/`. Stdin is `{"hook_event_name":
    "SubagentStop","cwd":"<wt>","agent_id":"abc123"}`. The verb exits 0;
    `<primary>/.claude/agent-memory/x/n.md` is byte-identical to the worktree's; stdout is one line,
    which parses as JSON, whose `systemMessage` contains `agent-worktree memory: 1 copied, 0 merged,
    0 conflicts`.
  - [ ] S-CARRY-2: the same, with a reclaimable cargo `target/` present. Stdout is still one line, and
    its `systemMessage` contains both `agent-worktree memory:` and `agent-worktree target/ reclaim:`.
  - [ ] S-CARRY-3: S-CARRY-1 run twice. The second run writes nothing and prints nothing on stdout.
  - [ ] S-CARRY-4: `cwd` is the primary checkout's root and `agent_id` names no worktree. Nothing is
    written to the primary store, stdout is empty, and the exit is 0.
  - [ ] With the primary's `.claude/agent-memory` directory mode `0500`, the verb exits 0, the
    `systemMessage` contains `NOT carried — memory-harvest-failed`, and stderr carries
    `reclaim-agent-target:`.
  - [ ] S-CARRY-1's carried note lands under the primary root that `git -C <wt> rev-parse
    --git-common-dir` names (its parent directory), and under no other directory.
  - [ ] An in-crate test in `cmd/puck/hook_reclaim.rs` makes the carry panic through the hook's
    existing `Seams` struct (`hook_reclaim.rs`), the same way `cmd/puck/hook.rs`'s
    `a_panic_in_the_verb_body_becomes_a_refusal_notice` tests its guard. With a reclaimable
    `target/`, the composed message contains `agent-worktree memory: NOT carried —
    operational-failure: internal panic` and the reclaim part, and `target/` is gone, so the reclaim
    ran. The shipped binary has no way to trigger a panic. `hook.rs::run` already pins exit 0.
  - [ ] S-CARRY-1 plus a FIFO at `<wt>/.claude/agent-memory/x/p`: exit 0, the `systemMessage`
    contains `NOT carried — operational-failure`, and the primary has no `x/n.md`.
  - [ ] `python3 scripts/check-hooks.py` passes with no edit to the script. Its event-shaped payload's
    `cwd` is `/nonexistent/nope`, which is refused before resolution, so the gate never drives a
    harvest.

### D. The lead's own worktree

- **R33.** Step 1 of `plugin-public/commands/end-session.md` SHALL add, for a session whose root is a
  linked worktree, the command `git status --short --ignored --untracked-files=all --
  .claude/agent-memory`. It SHALL also say that each `!!` line it prints is memory this worktree
  holds, which must be checked as present in the main checkout's store before the worktree is
  removed (`puck home delete` carries it for a home).
  *Anchors: F-E2 — the interactive exit is *"PARK[ED] ON /end-session"*; `P-Defer` DF1 — a parked
  item is valid only with a named cadence, and step 1's three commands list no ignored file (§1.2),
  so today the cadence cannot see the item it was parked on. The condition on a linked worktree is
  mine: in a primary checkout whose store is ignored, the command lists the destination store
  itself. `--untracked-files=all` is required: without it, git collapses an ignored `.claude/` to
  the single line `!! .claude/`. Warden measured this in round 2, and it was re-measured on
  2026-10-22 with git 2.54.0: without the flag the output is `!! .claude/`, with it
  `!! .claude/agent-memory/x/n.md`.*
  - [ ] `grep -c 'git status --short --ignored --untracked-files=all -- .claude/agent-memory'
    plugin-public/commands/end-session.md` prints `1`. Control: it prints `0` at `3cf4b2b`.
  - [ ] In an ignored-memory fixture's linked worktree holding `.claude/agent-memory/x/n.md`, that
    command prints the line `!! .claude/agent-memory/x/n.md`.

### E. Paths on report lines

- **R36.** *(Added 2026-11-03, `#4369`, `#4405`.)* Every line that `puck merge land`,
  `puck merge delete-branch`, `puck merge delete-worktree`, any `puck home` verb or `puck hook reclaim-agent-target`
  writes to stdout or stderr SHALL render each path, branch name and lock reason it holds with `merge_core::memory::escape_path`, over the
  value's bytes, and each commit subject with `cmd/puck/retro_types.rs#flatten`. `escape_path` SHALL escape exactly
  what `is_hostile` names: such a character up to U+00FF becomes `\x` and its code point as two lowercase hex digits,
  and one above U+00FF becomes `\u{` its lowercase hex `}`. A byte outside any valid UTF-8 sequence becomes `\x` and
  the byte, a `\` becomes `\\`, and every other character is unchanged. `is_hostile` SHALL move from
  `cmd/puck/retro_types.rs` to `libs/merge-core/support.rs`, re-exported there so `flatten` and its callers do not
  change, and `merge_core::memory::is_unprintable_name` SHALL test with it. `cmd/puck/home.rs#escaped` SHALL go, its
  callers using `escape_path`. This holds wherever the value sits: in a refusal's first line
  and message (`docs/specs/puck-merge.md` R7), on a keyed line (`written:`, `worktree: removed`,
  `worktree: left open at`, `directory:`, `registration:`, `removed:`, `adopted:`, `unlisted:`, `launching:`,
  `launch-env:`, `landed:`, `deleted:`, `delivery:`, the `memory:` lines), in the hook's stderr line and decoded
  `systemMessage`, and on the unkeyed path line `cmd/puck/merge.rs` prints after a
  `branch-delete-failed` first line. A path joined from a root and a part below it is rendered
  whole, so the primary's and the worktree's roots are escaped too, which is the fix for G14.
  `merge_core::error::written_line` stays the one producer of `written:` lines.
  A **shell command** printed on any such line SHALL name a path, branch name or lock reason only when that value is
  **printable**: valid UTF-8 and holding no `is_hostile` character, which is R30's predicate
  (`merge_core::memory::is_unprintable_name`) applied to its whole bytes. This covers a
  `recover:`, `rollback:` or `carry:` value, and a command inside a message's `Recover with:` or
  `Recover:` clause. `launching:` reports an argv and is not such a command. A printable path is quoted per
  `docs/specs/puck-merge.md` R32, as before. Where a command would name a value that is not printable, the command is
  not printed. In its place stands `none (a path cannot be printed: <value>)`, or `a branch name` or `a lock reason`
  for `a path`, `<value>` being the first such value the command holds, rendered as above. A command that names no
  unprintable value is unchanged.
  *Anchors: `#4369`, on Warden's `#3614` round-2 review (L1, Security Low): a path is not escaped
  on a report line. `V-Observability` — "An instrument that reports success without verifying,
  reports a failure that did not occur, or stops reporting silently is worse than no instrument". `V-Consistency` — "The same problem gets the same shape": R30 already renders a name in
  the store with this function, and a root is the same problem one component up. Using
  `escape_path` unchanged is mine, on `V-Simplicity` — "Choose the smallest mechanism that solves
  the problem": it exists, it is tested (`libs/merge-core/memory.rs`). The rendering rule is `#4405`'s, in one
  predicate and two functions. `is_hostile` already names Cf, Zl and Zp (Warden's `#4545` review), which
  `char::is_control` leaves on the line, U+202E among them. An identifier must stay recoverable, so `escape_path`; a
  subject is read, so `flatten`, whose lossy single line retro, status and two hooks pin. Merging
  `flatten` in rewrites those surfaces for no line this rule covers, so it stays, and that is the regression pin
  below. `escaped` goes: `escape_path` now covers what it did, and no test asserts its form
  (`cmd/puck/tests/home.rs#assert_echo_is_safe` asserts no raw ESC and one line, read 2026-11-03).
  `\u{..}` above U+00FF is mine: `\x202e` reads as `\x20` then `2e`. Widening R30's refusal is mine: 0 of 46102 memory
  entries over 161 standing trees here and in `<sibling-repo>` hold such a character (measured 2026-11-03).
  Rejected: one sink at the print macros. `memory_uncarried_message` and `Outcome::report`'s `Several` compose lines
  with `\n`, so a sink cannot tell a separator from a path's newline, and it cannot double `\` without breaking
  `shell_quote`'s `'\''`. The command rule is mine. `docs/specs/puck-merge.md` R32's anchor is 5035 LOW, a
  printed command "that does something other than what it reads as". Escaped text inside a quoted
  command names a different path, one that does not exist, or that `mkdir -p` in a `carry:` line
  would create. And `shell_quote_path` converts a non-UTF-8 path lossily, so it already names a
  different path today. Rejected: `shell_quote_path` as the rendering, since single quotes keep a
  raw newline, so a quoted path still forges a line. Rejected: escaped text inside the quoted
  command, for the reason above. Rejected: ANSI-C `$'…'` quoting, which R32's "valid POSIX `sh`
  command" excludes. Rejected: refusing every run on an unprintable repository or worktree path
  up front. The entries inside a tree that `docs/specs/puck-merge.md` R38 and R46 name are
  arbitrary file names and need the same rendering, so that adds a mechanism and removes none, and
  it leaves such a worktree with no `puck` verb that removes it. The source-scan criterion is mine,
  on `P-GuaranteeByMechanism` — "A class that produces no signal when it fires structuralizes on
  first sighting, because "has this happened often enough to be worth fixing" is unanswerable for
  that class by construction". A new line that prints a path with `.display()` forges nothing until
  a hostile path arrives, and then reports nothing. The scan's range is the `.display()` spelling,
  which every path rendering in its files used at `35394b0d` (132 lines). A path rendered through
  `to_string_lossy` or a `{}` on a string built from one is outside the scan, and is covered only by
  the black-box criteria below.*
  - [ ] Unit test, `libs/merge-core`: `escape_path(b"a\nb\rc\td")` returns `"a\\x0ab\\x0dc\\x09d"`
    (Rust literals), and `written_line` on the path whose bytes are `b"/r\x1bo/n\nm.md"` returns
    `"written: /r\\x1bo/n\\x0am.md"`.
  - [ ] Unit test, `libs/merge-core`: `UncarriedFile::carry_command` on a destination whose bytes
    are `b"/p\x1bq/x/n.md"` returns `"none (a path cannot be printed: /p\\x1bq/x/n.md)"`, and on a
    source whose bytes are `b"/w/\xffn.md"` returns `"none (a path cannot be printed: /w/\\xffn.md)"`.
    The same file with printable paths `/p q/x/n.md` and `/w/n.md` returns the R32-quoted `cp`
    command, the control.
  - [ ] Unit test, `libs/merge-core`: `escape_path("a\u{202e}b\u{2028}c".as_bytes())` returns
    `"a\\u{202e}b\\u{2028}c"`, `escape_path("a\u{ad}b".as_bytes())` returns `"a\\xadb"`, and `is_unprintable_name` is true on
    `a\u{202e}b` and false on `café`. `git grep -c 'fn is_hostile' -- cmd libs` prints one line, for `libs/merge-core/support.rs`.
    `grep -c 'fn escaped' cmd/puck/home.rs` prints `0` (at `35394b0d`: `1`).
    `cmd/puck/retro_types.rs#flatten_removes_control_characters` passes unedited.
  - [ ] Black-box, `cmd/puck/tests/hook_reclaim.rs`, moved from `docs/specs/2026-10-16-puck-home.md` R21's hook fixture:
    the decoded `systemMessage` contains `ho\x1bld` as text and holds no U+001B, and stderr holds no byte `0x1b`.
  - [ ] Black-box, `cmd/puck/tests/merge.rs`: a branch named `f`, U+0085, `x` (git accepts it, measured 2026-10-28)
    holding one commit whose subject, task number included, holds ESC. `land` exits 0: `landed:` holds `f\x85x` as text,
    and `delivery:` holds the subject with a space for ESC. `delete-branch` exits 0: `deleted:` holds `f\x85x` as text, and stdout's
    `recover:` line is `recover: none (a branch name cannot be printed: f\x85x)`. Neither stream holds the byte `0x1b`
    or the bytes `c2 85`.
  - [ ] Library boundary, in-crate in `cmd/puck/home.rs`: R9's `chmod 0500` restore-failure criterion with the
    step-(2) lock bytes `claude session h (pid <dead pid> start x\ny)\n`, a newline left after R9 removes the last one. The handler's lines are `lock: restore-failed: <err>`, then
    `recover: none (a lock reason cannot be printed: claude session h (pid <dead pid> start x\x0ay))`, and none starts `y)`.
  - [ ] Black-box, `cmd/puck/tests/merge.rs`: a repository whose branch `feat` is checked out in a
    linked worktree at `<tmp>/ho` ESC `ld/wt`, the byte `0x1b` in a parent component so R29's key
    `wt` is printable (git 2.54.0 accepts the path, measured 2026-10-28). The worktree holds an ignored
    `.claude/agent-memory/x/n.md` with no primary copy. `land --branch feat` exits 0, and its
    `worktree:` line is `worktree: left open at ` followed by the path with `\x1b` in place of the
    byte. Then `delete-branch --branch feat` exits 0, its `worktree:` line is `worktree: removed `
    followed by the same rendering, and the primary holds `.claude/agent-memory/x/n.md`. In both
    runs neither stdout nor stderr holds the byte `0x1b`.
  - [ ] Black-box, `cmd/puck/tests/merge.rs`: the same fixture, landed, with the worktree locked
    before the run by `git -C <repo> worktree lock --reason other <wt>`. `delete-branch` exits 4
    `worktree-locked`, the lock guard's refusal raised by R48 after the carry wrote. Its first
    line contains `ho\x1bld/wt` as text and `none (a path cannot be printed: `, and no
    `worktree unlock` command. Each `written:` line follows. The worktree and the branch remain,
    and neither stream holds the byte `0x1b`.
  - [ ] Black-box, `cmd/puck/tests/merge.rs`: the same fixture, landed and unlocked, holding an
    ignored `target/locked/` at mode `555` with a regular file inside (restored to `755` in
    teardown). `delete-branch` exits 4 `worktree-remove-failed`. stderr carries
    `directory: <rendered wt> not completed` and the line
    `recover: none (a path cannot be printed: <rendered wt>)`, and neither stream holds the byte
    `0x1b`.
  - [ ] Black-box, `cmd/puck/tests/merge.rs`: a repository whose primary checkout is at
    `<tmp>/re` ESC `po`, with branch `feat` landed and no worktree. `delete-branch --branch feat`
    exits 0, and stdout's `recover:` line is
    `recover: none (a path cannot be printed: <rendered primary>)`, `<rendered primary>` holding
    `re\x1bpo` as text. stdout is still exactly four lines (`docs/specs/puck-merge.md` R35), and
    neither stream holds the byte `0x1b`.
  - [ ] Black-box, `cmd/puck/tests/merge.rs`: a detached worktree at `main`'s tip, at
    `<tmp>/ho` ESC `ld/dt`. `delete-worktree --worktree <it>` exits 0, its `worktree: removed` line
    renders the path with `\x1b`, its `recover:` line is
    `recover: none (a path cannot be printed: <rendered dt>)`, and neither stream holds the byte
    `0x1b`.
  - [ ] Black-box, `cmd/puck/tests/home.rs`: a primary checkout at `<tmp>/ro` ESC `ot` holding a
    landed, clean home `h` locked with reason `claude session h (pid <dead pid> start x)`, and an
    unlisted worktree `b` on `worktree-b`. `puck home check` exits 0, and its `unlisted:` line for
    `b` contains `ro\x1bot` as text.
    `puck home adopt b` exits 0 and its `adopted:` line contains `ro\x1bot` as text.
    `puck home delete h` exits 3 `liveness-unknown` (`docs/specs/2026-10-16-puck-home.md` R21), its first line
    contains `ro\x1bot` as text, and `h` is unchanged. In every run neither stream holds the byte `0x1b`.
  - [ ] Library boundary, in-crate in `cmd/puck/home.rs`, through `DeleteRun::run()` with the test
    `Liveness` double: the same fixture's delete exits 0, and its `removed:` line contains `ro\x1bot` as text.
  - [ ] Library boundary, in-crate in `cmd/puck/home.rs`: R9's `chmod 0300` and `chmod 0500`
    criteria (`docs/specs/2026-10-16-puck-home.md` R9) re-run on a fixture whose primary checkout
    path holds the byte `0x1b`. Every `recover:` line `failure_lines` and the failure handler's
    function return starts `recover: none (a path cannot be printed: `, and no returned line holds
    the byte `0x1b`.
  - [ ] Source scan: one test in `libs/merge-core` and one in `cmd/puck` each read, as text, the
    part above the `#[cfg(test)]` line that opens the file's `mod tests` (the attribute directly
    before `mod tests {`, or before the `#[path = …]` line ahead of `mod tests;`), and the whole
    file where it has none, of each file in their crate's half of this list. The cut is not the
    first `#[cfg(test)]`: at `35394b0d`, `libs/merge-core/cleanup.rs` (line 614),
    `libs/merge-core/merge_core.rs` (line 76) and `cmd/puck/memory_carry.rs` (line 726) each have
    one on an earlier item with production code below it. Each test drops the lines whose first
    non-space characters are `//`. The list is every `.rs` file directly
    in `libs/merge-core` except `test_support.rs` and `content_tests.rs`, which compile only under
    `cfg(test)`, and `cmd/puck/merge.rs`, `cmd/puck/home.rs`, `cmd/puck/memory_carry.rs` and `cmd/puck/hook_reclaim.rs`. Each test
    asserts that no remaining line contains `.display()`, with the needle assembled from parts so
    the test's own source holds no match, and that its file list is the one named here. Its
    positive control, in the same test: the line counter returns 1 on the text `p.display()`. At
    `35394b0d` the same count over the same list and range is 132 lines.

## 5. Scenarios

**White-box tests, and who writes them.** These criteria call step functions or seams whose
signatures this spec leaves to the implementer (§6.1 is illustrative):
- R29's unit test of the key;
- R30's order criterion and its unit test of the name predicate and the escaping;
- R31's first four criteria, which are S-CARRY-11 and S-CARRY-12;
- R31's two in-crate tests of `carry()` through the `after_apply` hook;
- R21's four criteria, the fourth being S-CARRY-14 and the third `puck-merge.md` S-DEL-26;
- R35's doc examples, its in-crate test of the examples, its in-crate test in
  `libs/merge-core/cleanup.rs` and its two unit tests;
- R34's unit test and its step-level test;
- R32's panic criterion;
- `docs/specs/2026-10-16-puck-home.md` R10's truncation criterion, through `DeleteRun::run()` and
  the `after_apply` hook;
- `docs/specs/puck-merge.md` R48's in-crate `delete-worktree` criterion, through the same hook;
- `docs/specs/puck-merge.md` R48's `error_codes_pin_the_table` criterion.

The implementer (Forge) writes them, as unit tests inside the file whose function they call
(`cmd/puck/memory_carry.rs`, `cmd/puck/hook_reclaim.rs`, `cmd/puck/home.rs`, `cmd/puck/merge.rs`,
`libs/merge-core/error.rs`, `libs/merge-core/memory.rs` for R30's and R35's unit tests and R35's
examples test, `libs/merge-core/carried.rs` and `libs/merge-core/memory.rs` for R35's doc examples, and
`libs/merge-core/cleanup.rs` for R35's in-crate test). Each test's Given/When/Then is its criterion's text, and that text
binds: a test may add an assertion and may not drop or weaken one. Before the delivery lands, the
acceptance-test author (Glitch) reviews each of these tests against its criterion for assertion
strength. The acceptance-test author writes every other test this spec names.
*Anchors: F-WB — *"Forge can write them but glitch is also the test reviewer"*;
`P-HeterogeneousReviewers` H3 — "The participant who produced an artifact does not gate it", so the
implementer's own tests are gated by the acceptance-test author's lens; `P-TDDPairs` — "Assertions
are spec-derived, not implementation-derived": the assertions are fixed here, and the acceptance-test
author restated each criterion as a Given/When/Then in the red phase, so the implementer chooses
only how to drive the function. For these tests alone this departs from `P-TDDPairs`' "a red-phase
test task dispatched separately from the implementation task" and from T1's "written from the
specification by a separate context": the code of the test is the implementer's. The departure is
Peter's ruling (F-WB), not a lock of mine. Rejected by Peter: the acceptance-test author writing
them against proposed signatures, and locking the step functions' signatures in this spec.*

Each row is one `#[test]`. The step-level rows (S-CARRY-11, -12 and -14) live in
`cmd/puck/memory_carry.rs`'s in-crate tests. Every other row is one integration test in a new file,
`cmd/puck/tests/memory_carry.rs`. It drives each caller the row names through the `puck` binary, and
the hook through its stdin, in sequence within the one test. `grep -c 'S-CARRY'` over the tree returned no
match at `3cf4b2b`; the same count over `docs/specs/puck-merge.md` for `S-DEL-` printed 57 there
(the control). The test for row S-CARRY-<n> is named `s_carry_<n>_<description>`. S-CARRY-5 and
S-CARRY-15 are written at delivery 1 with the verbs' half only. Delivery 2 adds the hook half to the
same test, and renames it where its description names only the verbs (§7, §11).

| ID | Given | When | Then | R |
|---|---|---|---|---|
| S-CARRY-1 | ignored-memory fixture, agent worktree with one ignored note, no `target/` | hook | note in the primary; one `systemMessage` line, `1 copied` | R32 R6 |
| S-CARRY-2 | S-CARRY-1 plus a reclaimable `target/` | hook | one line holding both parts | R32 |
| S-CARRY-3 | S-CARRY-1, already carried | hook again | nothing written, stdout empty | R32 R6 |
| S-CARRY-4 | `cwd` the primary root, no matching worktree | hook | nothing written, stdout empty | R32 |
| S-CARRY-5 | re-including fixture, untracked memory note | each caller | primary store untouched, `status --porcelain` unchanged | R30 |
| S-CARRY-6 | ignored-memory fixture, landed branch, ignored note, no primary copy | `delete-branch` | exit 0, note carried, stderr `memory: 1 copied, 0 merged, 0 conflicts` | R29 R6 |
| S-CARRY-7 | same note in a clean detached worktree on `main` | `delete-worktree` | exit 0, note carried | R29 R6 |
| S-CARRY-8 | S-CARRY-6 with the branch not landed | `delete-branch` | exit 1 `branch-not-landed`; primary store untouched | R29 |
| S-CARRY-9 | S-CARRY-6 with the primary store `0500` | `delete-branch` | exit 3 `memory-harvest-failed`; worktree and branch intact | R8 R21 |
| S-CARRY-10 | differing `t.md`; the hook has already run on the worktree | `delete-branch` | exactly one `t.carried-*` | R7 |
| S-CARRY-11 | `MEMORY.md` classified; the test appends `z` with no final newline | apply | bytes `h\nz\nx\n`, inode unchanged | R31 |
| S-CARRY-12 | note classified absent; the test creates it | apply | the test's bytes kept; a sidecar written | R31 |
| S-CARRY-13 | a symlink in the store | each verb | exit 0, `memory: skipped symlink …` | R30 |
| S-CARRY-14 | harvest appended; the test truncates the primary index | check | exit 4 `memory-harvest-failed` | R21 |
| S-CARRY-15 | the lock held 6 s | `delete-branch` / hook | exit 3 / `NOT carried` notice | R8 |
| S-CARRY-16 | the temporary directory holds a stale `4242-0`, a file `keep.md`, a symlink `1-1` to a file, a symlink `2-2` to a directory and a subdirectory; `x/` holds a note `.n.md.puck-carry-tmp-4242-0` | `delete-branch` | exit 0; `4242-0` and both links removed, their targets untouched, `keep.md` and the subdirectory kept and named, the note kept; `memory: removed 3 stale carry temporary file(s)` | R34 |

## 6. Data model and contract

**6.1 The operation.** The signature below is *illustrative*; the inputs and outputs are what is
normative:

```text
// ILLUSTRATIVE — not normative code
memory_carry::carry(primary_root, worktree_root, key, no_commit_policy: Option<Oid>)
  -> Ok((Harvest { copied, merged, conflicts, skipped_symlinks, written }, MemoryCarried))
  |  Err(CarryError { reason_id, exit /* 1, 3 or 4 */, message, written, carry_lines })
// MemoryCarried records primary_root, the population's worktree_root and its
// no_commit_policy; each cleanup removal compares all three (R35).
```

**6.2 Output.** The three verbs print the lines `puck home` already prints (`home.rs:1190–1201`):
one `memory: skipped symlink <path>` line for each skipped link, then
`memory: <c> copied, <m> merged, <k> conflicts`, then R34's `memory: removed <n> stale carry
temporary file(s)` and `memory: could not remove <path>: <error>` lines when they apply. They print these on exit 0, and on every refusal
that comes after the harvest ran. `puck home delete` prints them on stdout, as today. The merge
verbs print them on stderr, so that their stdout stays `puck-merge.md` R35's (`puck-merge.md`
R48). They print the `memory: skipped symlink` lines whenever a link was skipped, and the other
lines only when the population is non-empty. So a store holding only links prints its
skipped-symlink lines and no counts line (R30). The hook prints R32's `systemMessage`.

**The three counts** are the report's (R29). The verbs' counts line and R32's memory part print the
same three numbers. Each population file adds one to at most one count:
- `copied`, when it is placed at its own path (R6's absent case);
- `merged`, when it is a `MEMORY.md` that received at least one appended line;
- `conflicts`, when it is written as an R7 sidecar, including a planned copy that R31 classifies
  again into a sidecar.

A sidecar is never also counted as copied. A file the carry writes nothing for (byte-identical,
already carried, or an index with no line to add) adds to no count. So `<c> + <m> + <k>` is the
number of population files the carry wrote for.

**The written paths** are the report's too. A `memory-harvest-failed` refusal at exit 4 prints one
`written: <path>` line for each, in the order the carry wrote them (R21, `puck-merge.md` R48). They
are:
- each directory the carry created, whether or not the file it was placing there was then placed,
  `.claude/` and `.claude/agent-memory/` included when it created them, and the temporary directory
  `.claude/.puck-carry-tmp/` when it created it (R31);
- each file it placed or appended to;
- each temporary file R31 failed to remove.

A created directory's line comes before the line of any path below it. For a placement, the
destination's missing directories come first, then the temporary directory when this placement
created it, then the placed file. A temporary file takes its
place in that order when its removal fails, not when it was created. The failure ends the run
(R31), so its line is the last `written:` line, after the line of the file it was placing when that
file was placed. Two kinds of path are not written paths. One is R8's lock directory and lock file
under the git common directory. The other is a temporary file R31 has removed.
*Anchors: F-COUNT — *"Conflict only"*. The rule agrees with the counts the specs already pin:
`puck-merge.md` R48's differing note beside a taken sidecar name prints
`memory: 0 copied, 0 merged, 1 conflicts`, and its byte-identical note prints
`memory: 0 copied, 0 merged, 0 conflicts`. The second pin is why the sum counts the files written
for, not every file in the population. F-WRITTEN — *"Directory gets a line"*, matching R34. The
order is mine: R30 has the report's written paths follow the population's order, and a directory
is created before the file it holds, as R34's step-level criterion lists `<store>/x` before
`<store>/x/n.md`. Leaving out the lock path and removed temporary files is also mine.
F-WRITTEN's option text has the report account for *"everything the carry left on disk"*, and a
removed temporary file is not left. R31 says "No harvest write SHALL replace or truncate bytes
already in the primary store", and the lock is not a harvest write. Counting the lock directory
would make a run's first failure exit 4 and break exit 3's meaning, nothing modified
(`puck-merge.md` R6), which S-CARRY-9 and `puck-merge.md` S-DEL-40 assert. Rejected by Peter: a
sidecar counted as copied as well (F-COUNT), and files only (F-WRITTEN). A temporary file R31
failed to remove is left on disk, so it is a written path: Puck's decision (`#3614` activity 8473),
on the same option text, with its rejected readings in R31. Its position is mine;
`V-Simplicity` — "Choose the smallest mechanism that solves the problem": it is recorded when the
removal fails, which is the last thing the run does, so the line is last. Rejected:
placing it before its destination's line because it was created first, which needs a recorded
creation that the report only learns is a written path later.*

**6.3 Reason identifiers.**

| Id | Exit | Producer | Callers |
|---|---|---|---|
| `memory-harvest-failed` | 3 when nothing was written, 4 otherwise | R6 (a destination link, for every population file), R8, R21, R31 (an I/O error, the lock, a temporary directory that is a link or not a directory, three taken names for one temporary file) | the three verbs; a notice in the hook |
| `memory-uncarried` | 1 | R21, with nothing written | the three verbs; a notice in the hook |
| `operational-failure` | 3 | R30 (a FIFO, socket or device in the population; a name holding a control character or not UTF-8); R29 (a key holding a control character or not UTF-8); R32 (a panic in the carry, an unresolvable primary root); R35 (a proof for another worktree, another primary or another policy tree, in `merge-core`'s removal) | the three verbs; a notice in the hook |

**6.4 Data handling.** Nothing new is collected. Memory moves only within one repository, from a
worktree's store to the primary checkout's store (F3), and no copy is written anywhere else.

## 7. Verify contract

A downstream check re-validates:

- `just ci` exits 0, its output read rather than its status alone.
- The S-CARRY tests are checked by row number, on the tree the delivery lands. Take each line of
  `cargo test -p puck -- --list` that ends `: test`, and the `<n>` of each whose name's last `::`
  component begins `s_carry_<n>_`. At delivery 1 the numbers are exactly 5, 6, 7, 8, 9, 11, 12, 13,
  14, 15 and 16, each once. From delivery 2 on they are exactly 1 to 16, each once (§11). The
  acceptance-test author's red-phase branch holds no S-CARRY-11, -12 or -14, which the implementer
  writes inside delivery 1 (§5), so this is not a red-phase check.
- The ten `r10_*` tests R29 names pass, with their bodies changed only as R29 sanctions.
- `python3 scripts/check-hooks.py` passes, and the script is unedited.
- Every `- [ ]` grep criterion in §4 is run, together with its stated control.
- The merge-side test amendments are those `docs/specs/puck-merge.md` R48 lists.
- From delivery 4 on, R36's two source-scan tests pass, each with its positive control, and each
  file R36's criteria name holds the test the criterion describes.

## 8. Out of scope and known gaps

Each gap carries one `P-Defer` DF1 label, or Peter's ruling.

- **G1 — the harness removes an isolated agent's worktree that holds only ignored files.** Closed for
  the success path. The hook carries before the harness removes the worktree (R32), which rests on
  the inherited order of `SubagentStop` and removal (§1.2); G6 re-measures it.
- **G2 — the hook's carry fails in a repository that ignores memory.** The harness then deletes the
  worktree, and the uncarried files go with it. The only signals are one `systemMessage` and a
  stderr line. Ruled: Peter confirmed this (F-G2, activity 7985) and rejected keeping a copy on
  failure. The blast radius is the whole store, not the failing file: one FIFO refuses the whole
  population, and the first write error aborts the rest (R32). So does any name R30 refuses (a
  control character, or not UTF-8), wherever it sits in the store, tracked entries included, and a
  key R29 refuses. So does R31's refusal of a temporary directory that is a link or not a
  directory, and R6's refusal of a destination-side link for a file that would need no write. That
  widens what can trigger the loss F-G2 accepted, and it is flagged for Peter's retrospective review
  of activities 8563, 8865 and 8948. R31's refusal of a taken temporary name is also a trigger, now
  only when three names in a row are taken (activity 9041).
- **G3 — the interactive `--worktree` exit, a home session's exit, and the `cleanupPeriodDays`
  sweep of a non-agent worktree.** Parked on `/end-session` (F-E2). The cadence is every
  `/end-session` run in a session rooted in a linked worktree, which R33 makes able to see ignored
  memory.
- **G4 — the index only grows.** Lines past the 200-line load limit go unread with no signal.
  Accepted by Peter (F-G4, activity 7914 ruling 2). R31's blank separator line adds to it.
- **G5 — the lost-update race.** Fixed by R31. Its opposite direction is accepted by Peter as a named
  gap (F-RACE, activity 7985). A direct writer of the primary `MEMORY.md` reads it before the
  harvest appends, then writes it back after R21's check, and so removes the carried lines with no
  signal.
- **G6 — the harness facts were measured on 2.1.272.** Parked on two existing cadences:
  - the per-release `puck upstream delta` triage (`CLAUDE.md`, "Claude Code upstream review");
  - the one-time post-deploy check in `cmd/puck/hook_reclaim.rs`'s module doc (lines 31–37). In this
    repository it already observes, through the `target/` notice, the two facts the carry rests on:
    the hook ran with the worktree present, and its `systemMessage` was shown.

  The `agent-worktree memory:` notice appears only in a repository that ignores memory. When a
  session there first sees it, that is an observation, not a cadence.
- **G7 — hand removal** (`git worktree remove`, `rm -rf`, `prune`). Out of scope: F9 names
  harness-managed teardown.
- **G8 — a branch's `.gitignore` stops ignoring what the primary's ignores.** The harvest then writes
  a file the primary shows as untracked. Self-announcing: `just package` and `puck merge land` refuse
  a dirty primary.
- **G9 — leftovers of a crash in the middle of a carry.** Peter did not accept this gap and ruled it
  fixed (F-G9, activity 8026). R34 is the fix:
  - a stale temporary file is removed by the next carry, which removes, in the carry's own
    temporary directory and nowhere else, only names of the form R31 writes (F-TMPDIR, F-SWEEP);
  - a directory the carry creates is reported as written, so exit 3 never stands over one;
  - a directory a crash leaves behind is reused by the next carry of the same worktree, since the
    worktree survives a crash.

  The third residue of a crash, a torn `MEMORY.md` line, is G13.
- **G10 — a link in the store whose target is inside the worktree**, for example
  `.claude/agent-memory → ../mem` with `mem/` ignored. R30 skips and names the link, and the target's
  bytes are deleted with the worktree at exit 0. Nothing fires it. It predates this spec (`puck
  home`'s lead decision 7309 d; the old guard returned `Ok` on a symlinked store root,
  `memory.rs:205`). Accepted by Peter as a named gap (F-G10, activity 8015). He rejected following
  inside-worktree links with traversal checks.
- **G11 — `SubagentStop` also fires when an agent is resumed** (`hook_reclaim.rs`, "KNOWN COST").
  Each stop of a resumed agent whose note changed adds another `.carried-agent-<id>-N` sidecar.
  Nothing fires it. Accepted by Peter as a named gap (F-G11, activity 8026). He rejected skipping a
  sidecar identical to an existing one.
- **G12 — a `memory: local` store (`.claude/agent-memory-local/`) is not carried.** Nothing fires
  it. The census over `plugin-public/agents` and `plugin-private/agents` on 2026-10-22 found 12
  `project`, 1 `user` and 0 `local`. The hook ships to every repository, so the gap stays named.
  Accepted by Peter as a named gap (F-G12, activity 8015). He rejected adding the local store to the
  population.
- **G13 — a torn `MEMORY.md` line after a crash mid-append.** A `write` cut off mid-append can
  leave a fragment of a line. The next carry appends the whole line again, so no bytes are lost, but
  the fragment stays as one stray line. Accepted by Peter as a named gap (F-TORN, activity 8035). He
  rejected a write-ahead step to detect and repair it.
- **G14 — the worktree's and the primary's own paths are printed unescaped. Open: R36 specifies the fix,
  not built.** R30 escapes a name inside the store, and R29 refuses a key that cannot be printed. The rest
  of a `written:`, `carry:` or `memory:` line is the primary's or the worktree's root path, printed as it
  is. Filed as `#4369`.
- **G15 — a temporary file stranded beside the store is untracked where only the store is
  ignored.** R31 leaves a temporary file behind when its removal fails (exit 4, on a `written:`
  line), and a crash can leave one. It sits in `.claude/.puck-carry-tmp/`, outside
  `.claude/agent-memory/`. In a repository that ignores the store and not `.claude/`, `git status`
  lists it, and the primary is dirty until the next carry's sweep removes it. Nothing mechanical is
  shown to fire in the repositories where it can occur: this repository's dirty-tree refusals never
  see one, because its store is tracked and the carry writes nothing here (§1.2), and a repository
  that lands by pull request has no `puck merge land` refusal. A `git add -A` there would commit
  the file. Parked: the cadence is every `/end-session` run in a session rooted at the primary
  checkout, whose step 1 runs `git status --short` (`plugin-public/commands/end-session.md` line
  33), which lists an untracked file. Accepted by
  Peter as the trade-off the option he chose named: *"a temp file left behind by a failed run is
  visible in git status wherever .claude/ is tracked"* (F-TMPLOC, activity 8964). On that failure
  path it departs from F4 (§1.1: the carry must not dirty a tree in a way that blocks a step
  refusing on a dirty tree), and that departure is flagged for Peter's retrospective review.
- **G16 — the hook's own lines. Open: R36 specifies the fix, not built.** `puck hook
  reclaim-agent-target` (`cmd/puck/hook_reclaim.rs`) prints its own notices with paths, and those paths
  are not rendered by R36's rule.
- **G17 — values on a line that are not paths. Open: R36 specifies the fix, not built in full.** A lock
  reason, a commit's first message line and a branch name are printed on report lines and are not all
  rendered by R36's rule.
- **G18 — raised 2026-11-03 (`#4405`), not ruled: error text on a line.** An `io::Error` or `git2::Error` message is
  neither a value R36 names nor a `.display()` its scan would see, and libgit2's can quote a path (inferred from its
  `failed to read '<path>'` form, not run). R36 (not built) bounds it only on the paths its fixtures are to reach.
  `P-Defer`, as G16 was: not a deferral. Recommendation: route `MergeError::OperationalFailure`'s source text and
  `cmd/puck/home.rs#Refusal::op`'s through `escape_path`, in a task of its own.
- **Accepted in activity 7865 and not reopened:** no copy-in, and no report of a background carry.

## 9. Decisions of note

Each of these locks is mine, and each one's anchor is on its requirement.

- One operation and four callers, keyed by the worktree's basename. The population is computed
  before the lock, and an empty one takes no lock (R29, R8).
- One population for both the carry and the check. A symlink is skipped and named everywhere (R30,
  strikeable).
- The writer and the check share one "already carried" predicate and one line normaliser (R7, R21).
- Writes are exclusive-create or append-only, behind a classify/apply/check seam, and the
  `MEMORY.md` separator is always written (R31).
- The temporary directory is named `.puck-carry-tmp`, is created when first needed and never
  removed, and no path the carry composes resolves into it, because every one lies under
  `.claude/agent-memory/` and R6 refuses a link on the way. The sweep removes only entries named as
  R31 names its temporary files, without recursing or following a link, and escapes every name it
  prints (R6, R31, R34). The directory is Peter's ruling (F-TMPDIR), and so are its place beside
  the store (F-TMPLOC) and the sweep's name test (F-SWEEP). A taken temporary name moves to the next
  counter value, twice at most (R31): Puck's call (activity 9041), with the bound mine.
- The check's proof is bound to a worktree, a primary checkout and a policy tree, each compared
  where the proof is spent. It is built in one function of a module of its own, and the population
  it is made from cannot be built by hand (R35). The proof itself is Peter's ruling (F-TOKEN).
- In the merge verbs, the carry and the check run after the landed predicate and before any
  destructive step. `memory-harvest-failed` exits 3 or 4 depending on whether anything was written
  (`docs/specs/puck-merge.md` R48).
- The hook carries straight after resolving the worktree and before any `target/` check, under its
  own panic guard, and it prints one `systemMessage` (R32).
- `/end-session` lists ignored memory in a linked worktree (R33). This is the one surface beyond the
  sizing note's file list, and it is strikeable if Peter reads F-E2 as covering the probe only.

### 9.1 Rulings received on this revision's escalations (activity 7985)

Each escalation stays below with its options, so the decision space survives. The ruling heads
each one.

- **E1 — the race in the opposite direction. RULED: accepted as a named gap (F-RACE, G5).** The
  question put: a direct writer of the primary `MEMORY.md` (the lead session or a non-isolated
  subagent, §1.2) reads it before the harvest appends and writes it back after R21's check, removing
  the carried lines with no signal. Is that accepted? *Options put:*
  - **(a) Accept it as named.** Chosen.
  - **(b) After the removal in the three verbs, re-read the primary and re-append any carried line
    that is missing, from the process's own copy.** Rejected by Peter. It is about 20 lines; the hook
    cannot do it; and a re-append can itself be undone the same way.
  - **(c) Keep a copy of the carried bytes outside the worktree,** the salvage of revisions 3–6.
    Rejected by Peter, as activities 7848 and 7865 had rejected it before.

  *Canon gap, as raised:* no canon item says what to do when the other party to a race is a tool that
  takes no lock.
- **E2 — a note the agent rewrote. RULED: accepted (F-NOTE).** A rewritten note lands as a sidecar
  beside the main copy and never replaces it. The note half of ruling 2 in activity 7805 lapses with
  the index-line half. *Options put:*
  - **(a) Confirm notes as part of the same cost.** Chosen.
  - **(b) Overwrite with the newer, keeping a pre-image.** Rejected by Peter.

  *Canon gap, as raised:* none. The question was which of two rulings governs.
- **G2 — a failed hook carry. RULED: confirmed (F-G2).** It loses that memory, announced by one
  `systemMessage`, as option B was offered. *Rejected by Peter:* keeping a copy on failure.

## 10. Exit-gate pass (author's, revision 7, 2026-10-22)

The gate ran as a script (`gate.py`, about 150 lines in the session scratchpad, not kept) over this
file, `docs/specs/puck-merge.md` and `docs/specs/2026-10-16-puck-home.md`, and it was run last. It
checks these predicates:
- every requirement header in the requirements section has the extractor's exact form;
- each requirement has exactly one Anchors clause and at least one criterion;
- every superseded marker sits on one line, inside its Anchors clause;
- no hedge vocabulary appears;
- every scenario id named in either file is a row here, and no row id repeats;
- the number of S-CARRY rows equals the `s_carry_` test count §7 states (added after Warden's round
  2, because a dropped row was otherwise invisible);
- every reason identifier in §6.3 has a producer among the criteria or rows, and every identifier used
  is in the table;
- every F and G reference resolves, and E1 and E2 exist;
- every gap carries a DF1 label (closed, fixed, parked, self-announcing, out of scope) or a ruling
  reference (an `F-` id or an activity id), and a gap that says "accepted", "ruled" or "confirmed"
  carries a ruling reference. This was keyed on the reference rather than the word after Warden's
  round-2 N1;
- the six revision SHAs appear in full;
- in `puck-merge.md`, R6, R7, R36, R44 and R48 pass the requirement predicates, and both memory
  identifiers in R7's table have a §5 producer row;
- in `puck-home.md`, R10 passes the requirement predicates.

**Controls.**
- Run with `main`'s `puck-merge.md`, the gate gave 2 failures: `memory-harvest-failed` is absent
  from R7, and it has no producer.
- On `main`'s copy of this file, the requirement extractor counted 25 requirements, the figure
  revision 1's own record gives (activity 5411).
- The control runs exposed two defects in the instrument itself, both fixed before the result
  below. A header predicate keyed on `- **R` matched decision bullets such as `- **Read`. The
  producer key missed the `` `id:` `` form of a first stderr line.

**Result on the amended files, re-run after the edits for activity 8026: 0 failures.**
- This file: 10 requirements (R6, R7, R8, R21 and R29–R34), 16 scenario rows and 13 gaps.
- `puck-merge.md`: 49 requirements and 124 scenario rows.
- `puck-home.md`: 15 requirements.

**Seeds.** Thirteen seeded copies were run, each carrying one defect, and eleven fired with a FAIL
line that names the seeded target. Two of them put a ruling word on G11 and on G13 with no ruling
reference, which is N1's case. The two that missed each removed only one of two producers or
criteria, which is not a defect, and their strengthened forms, which remove both, are among the
eleven.

**Binary-observable, by reading.** Each criterion names an exit code, a file's bytes, an inode, the
presence of a line, a grep count with its control, or a test count. Two criteria rest on a diff of
the test files at review: R29's ten pinned `r10_*` bodies, with their one sanctioned change, and the
test list in `puck-merge.md` R48.

**Re-run for the amendment of 2026-10-22: 0 failures.** The gate was re-derived (`gate.py`, about
200 lines, in the session scratchpad and not kept) with the predicates above, plus these:
- each amended sentence and criterion is present: R30's order and first-line rule, R6's
  de-duplication, R21's two rendered lines, §5's white-box list, R48's exit-0 position and its
  three sanctioned edits;
- each count the white-box list relies on holds: R21 has four criteria, R31 at least four, R34 at
  least three;
- every test the specs name by function name exists under `cmd/puck/tests/`, except the one R48
  renames;
- each new canon quote appears word for word in `plugin-public/canon/`.

On `main`'s copies (`f4701571b6d6c507288b1908a58f33b744a117a2`), the control reproduced the counts
above: 10 requirements, 16 rows and 13 gaps here; 49 requirements and 124 rows in `puck-merge.md`;
15 requirements in `puck-home.md`. Every predicate the amendment added failed there, as it should.
It also exposed two defects in the re-derived instrument, both fixed before the result. The marker
check rejected `puck-merge.md`'s marker forms that carry a suffix, and its struck build-finding form.
The header check read `puck-home.md`'s decision bullets as requirements. On the amended files the
counts are unchanged. Fifteen seeded copies were run, each carrying one defect, and all fifteen
fired with a FAIL line naming the seeded target; the fifteenth unresolves F-WB, added for activity
8107. One more defect was caught on the first live run: an expected stderr line in R48 was wrapped
across two lines, which a reader's grep would miss.

**Re-run for the amendment of 2026-10-25: 0 failures.** The gate was re-derived again (`gate.py`,
about 285 lines, in the session scratchpad and not kept). The row-count predicate is replaced by a
row-set one. §7's delivery-2 numbers must equal the rows. Its delivery-1 numbers must repeat none and
must equal the rows less those whose When cell is the hook alone or whose Given says the hook has
already run, a set derived from the table independently of §7. These predicates were added too:
- each amended sentence is present, §11's list of hook-driven criteria included;
- neither spec still words the `written:` lines per file;
- R48's two new criteria state a line count equal to the lines they list, and the
  `delete-worktree` one lists no `current:`;
- the two new canon quotes appear word for word in `plugin-public/canon/`;
- no added line carries an odd number of backticks.

On `main`'s copies (`4bcaf0f15a7ec4df577b5fdd66257135f23e29de`), the control reproduced the counts
above: 10 requirements, 16 rows and 13 gaps here; 49 requirements and 124 rows in `puck-merge.md`;
15 requirements in `puck-home.md`. Every predicate the amendment added failed there. The control also
exposed two defects in the re-derived instrument, both fixed before the result. The hedge check
matched the phrases `puck-merge.md`'s own §10 sentence quotes in backticks. The marker check rejected
`puck-home.md` R10's struck-criterion form. On the amended files the counts are unchanged. Fourteen
seeded copies were run, each carrying one defect, and all fourteen fired with a FAIL line naming the
seeded target. They dropped row S-CARRY-16, repeated a delivery-1 number, put S-CARRY-10 in
delivery 1, shortened the delivery-2 range, unresolved F-COUNT, removed R34's Anchors clause, added a
hedge to §6.2, restored R48's per-file wording, miscounted R48's seven lines, gave the
`delete-worktree` criterion a `current:` line, dropped S-CARRY-10 from §11, narrowed §6.2's written
directories to those holding a placed file, wrapped a marker, and wrapped a backticked literal
across two added lines. The narrowing seed was added after review: §6.2's first wording left out a
directory the carry created and then failed to fill, which is the case R34's exit-3 rule and
F-WRITTEN's rejected option both turn on.

**Re-run for Puck's decision of 2026-10-25 (activity 8473): 0 failures.** The same `gate.py` was run
once, unchanged, on the amended files, with the added lines of this change as its diff input. The
counts are unchanged. Three seeded copies were run. A doubled Anchors clause in R31 fired, and so
did an odd backtick on an added line. Removing R31's new black-box criterion did not fire, because
the gate has no predicate for this pin. Its sentences in R31, R34 and §6.2 were checked by `grep`
instead.

**Re-run for Puck's decisions of 2026-10-25 (activities 8548, 8551 and 8563): 0 failures.** The
gate was re-derived (`gate.py`, about 170 lines, in the session scratchpad and not kept). It ran
over this file, `docs/specs/puck-merge.md` and `docs/specs/2026-10-16-puck-home.md`, with the lines
this change adds as its diff input. Its predicates:
- the requirement-header form;
- one Anchors clause and at least one criterion per requirement, in all three files, with
  `puck-home.md` scoped to R9 and R10;
- each superseded marker on one line;
- no repeated row id, and every S-CARRY, S-DEL, S-DWT and S-HOME id named in any of the three
  files is a row;
- a producer among the criteria or rows for each §6.3 identifier;
- no hedge and no odd backtick count on an added line;
- eight canon quotes, word for word after whitespace is normalised;
- 26 presence and absence checks, at least one per decision, each scoped to the requirement or
  section it amends;
- R48's raised-refusal criterion lists as many lines as it states.

On `main`'s copies (`5dcd270282a6b3d50e68b3a50102a5a70f08acaa`), the structural predicates passed
and reproduced the counts above: 10 requirements, 16 rows and 13 gaps here; 49 requirements and 124
rows in `puck-merge.md`; 15 requirements and 19 rows in `puck-home.md`. All 26 decision checks
failed there. The control exposed one defect in the instrument, fixed before the result: the gap
count read §9.1's G2 bullet as a gap and gave 14. The first live run found a backticked literal
wrapped across two added lines in R30's Anchors clause, which was fixed. On the amended files the
counts are unchanged. Sixteen seeded copies were run, each carrying one defect, and all sixteen
fired with a FAIL line naming the seeded target, at least one per decision. One seed first
reported that it was not applied, because its anchor text was wrapped. It was re-aimed and then
fired.

**Re-run for `#4311` (Puck's decisions in activities 8564 and 8575): 0 failures.** The same
`gate.py` gained nine checks for `docs/specs/puck-merge.md` R37, R38 and R44 and for
`docs/specs/2026-10-16-puck-home.md` R9 and S-HOME-9. It ran on the three files with this change's
added lines as its diff input. Against the copies without this change, all nine failed. On the
amended files the counts are unchanged. The first live run failed twice, and both fixes were to
the spec. R38's new criterion first said that `<wt>/.git` "exists" rather than "still exists". The
S-HOME-9 row carried the superseded outcome in its Given cell, and that outcome moved into R9's
Anchors. A follow-up pass found two contradictions that the presence checks could not see. R9
step (6) still made every `cleanup::execute` error exit 4, against the new exit-3 criterion. R37
said `delete-branch` re-reads a lock its predicate never reads. Both were fixed, and each got a
predicate and a seed that fired. Ten seeded copies were run, and all ten fired with a
FAIL line naming the seeded target. The seeds dropped R37's identity re-check, R38's order and its
criterion, restored R44's fifth row, restored the three-row unit test, restored S-HOME-9's exit 4,
restored the stale R9 anchor, unstruck R9's old criterion, wrapped a marker, and added an odd
backtick.

**Follow-up for activities 8551 and 8563: 0 failures.** Three statements from the first pass were
corrected:
- R48's example said `delete-branch` re-reads the lock, which it reads for the first time.
- R31's hook check was a case-sensitive grep for a line directly below `#[cfg(test)]`, which a
  static named `AFTER_APPLY` inside a `thread_local!` wrapper would fail.
- R30's Anchors claimed the escaping is one-to-one for every name, which fails for a name that is
  not UTF-8.

Each got a predicate. All three failed on the uncorrected copies, passed on the corrected ones, and
fired on a seed that restored the old text.

## 11. Landing order the requirements impose

There are four deliveries. The fourth was added 2026-11-03 (`#4369`).

- **Delivery 1 is one build:** R29, R30, R6, R7, R31, R34, R8, R21 and R35, together with
  `docs/specs/puck-merge.md` R48 and `docs/specs/2026-10-16-puck-home.md` R10 as amended in the same
  change. The merge verbs cannot run the operation before it exists, and home's ten `r10_*` tests pin
  the move. It closes `#4138`.
- **Delivery 2 is R32**, which depends on R29.
- **Delivery 3 is R33**, which depends on nothing.
- **Delivery 4 is R36** (`#4369`, `#4405`), which depends on delivery 1, whose `escape_path`,
  `is_unprintable_name` and `written_line` it uses. It adds no S-CARRY row, so §7's row numbers do
  not change with it. It builds after `#3598`, by Cerberus's call, and needs `docs/specs/2026-10-16-puck-home.md` R21 first.
  Waiting on it: the rendering half of R21's hook fixture, R9's printable rule on `<reason>` and `<lock>`,
  `is_hostile`'s move, `escaped`'s removal, `docs/specs/puck-merge.md` R37's wider escape of a lock reason, and G16 and G17.

The criteria of delivery-1 requirements that drive the hook are met at delivery 2, with R32:
- R29's caller criterion, its `cmd/puck/hook_reclaim.rs` half. At delivery 1 its other half holds:
  outside test code, `memory_carry::carry` is called from `cmd/puck/home.rs` and
  `cmd/puck/merge.rs`, and from no other file;
- R29's sidecar-name criterion, its hook half. Its `puck home delete h` half is met at delivery 1;
- R30's second criterion, its hook leg;
- R7's third criterion, which is S-CARRY-10;
- R8's second and third criteria;
- the hook halves of S-CARRY-5 and S-CARRY-15.

§7's row numbers for each delivery follow this split.
*Anchors: `P-CheckCoversTheClaim` — "Key the check on the attribute the claim is about": §7 claims
that every row has its test, so it is keyed on row numbers, not a count. A count of 16 cannot be met
at delivery 1, where the hook does not yet carry and rows S-CARRY-1 to -4 and -10 cannot run.
Rejected: one count per delivery, which a missing row plus a duplicated number would satisfy.
Rejected: keeping the count at 16, which delivery 1 cannot meet. The two R29 entries are mine, on the
code-quality review of the delivery-1 build (activity 9092), which found the caller criterion
naming `cmd/puck/hook_reclaim.rs`, a file whose call arrives with R32. The sidecar-name entry is the
same case, found by checking every delivery-1 criterion for the hook. Measured at `21adbe3`:
`grep -rl 'memory_carry::carry(' cmd/puck` prints `cmd/puck/home.rs` and `cmd/puck/merge.rs`, and
`grep -rn 'use .*memory_carry' cmd/puck` prints two lines, each importing `{self, Harvest}`, so
no file imports `carry` by its bare name. Rejected: rewording R29's criterion to two files, which
would leave delivery 2 with no criterion for the hook's call.*

Code comments that cite this file (`libs/merge-core/memory.rs:1` and `:18`, `libs/merge-core/error.rs:158`,
`cmd/puck/tests/merge_content_tier.rs:11` and `:23`) still resolve, because R7 and R21 keep their
numbers. Delivery 1 rewrites their "strict stand-in" wording.
