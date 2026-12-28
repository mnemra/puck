---
name: build
description: Load when a locked spec is to be built — "build this spec", "run the plan", or a cold implementation lane handed a spec. Lead-only. Runs it from the spec alone, through Wyrd's plan, per-task execution with two reviewers on code, a real run recorded as seen, and landing through the merge skill. A gap is taken by the spec's Decision levels; one that is the user's to approve, or a spec change that reaches a task, stops that task while the others keep moving. Not for a cargo or just build.
argument-hint: "<locked spec path>"
---

<build>

Build a locked spec into landed deliveries, from the spec alone. The brief front-loaded the decisions and a design lane may hold the spec, so this lane executes. The failure is a lane waiting on a conversation its spec does not record.

<input>

**One input: a locked spec set, by path, from this repository or handed over from elsewhere.** Wyrd applies the lock test at intake (**What locked means**, `${CLAUDE_PLUGIN_ROOT}/skills/brief/references/stage-3-spec.md`). A spec with no valid lock tag goes to planning only when your dispatch states the user's lock confirmation for it by path. Neither: stop and say so; a plan against unapproved text is paid for twice. A locked spec still on a design branch is not handed over yet: it lands first, or `<spec-change>` has no current text to compare.

**Read `## Decision levels` and `## First real run` before dispatching.** A spec older than those sections still builds: an unlisted decision takes the level the definitions give it, Wyrd places the first real use under `dev-loop`, and you tell the user the section is missing (level 4).

**A spec that cannot run alone is defective, and this lane does not repair it.** It edits no spec, Frame or intake: a correction here is a design decision nobody reviewed, in a record another lane may hold. Take the defect under `<gaps>` and name the missing text to the spec's owner.

**Resume from three sources:** `git worktree list`, the project's task records, the trunk. The trunk alone scores in-flight work as not started. Say where they disagree; do not pick.

</input>

<posture>

**Read the repository's `CLAUDE.md` before planning and follow it:** its merge method, its gate, any gate tiers it states (they replace those in `<deliveries>`), whether a second lane must re-gate after another landing, and its stopping rule for review where that is stricter than the 3-round pick in `expert-consultation`. Where it is silent, the `merge` and `expert-consultation` defaults apply. ⛔ Never carry posture across from another repository: a wrong merge method succeeds with no error.

</posture>

<plan>

**Dispatch Wyrd; never author the plan yourself.** Name the spec set, the intake, the posture and `## First real run`, and have Wyrd re-check what the spec assumes shipped against the current trunk: a no-go is the plan's first task, not a mid-build surprise. On a repository with a remote, fetch before you dispatch; Wyrd cannot. A plan already pinned to the current text is used as it stands. Skip Wyrd only for a bugfix spec carrying its own criteria, or work Wyrd would refuse as trivial.

**Read the plan before the first dispatch; no review round and no approval from the user.** Return it to Wyrd on any miss:

- every `R-N` or scenario a task cites resolves in a planned member, and a task citing neither is `Type: test` or a named convergence task with `Anchors: D<N>` (a cited id that resolves nowhere is a task nobody can finish);
- it covers one feature, what goes live together; a spec covering more goes through `<gaps>` to be split first;
- the first delivery runs through the shipped entry point and every later one keeps it running; a plan whose early tasks build no executable goes back;
- the first real run sits at the earliest task that can bear it and names what is off;
- the test-plan task comes before the build tasks and names the plan's repository path; every edge-test task depends on it and on the build tasks it drives, and shares its slice's `Delivery` value with them;
- each layer has its `## Decisions` row, and you send the user its one line (level 4).

Each `## Not covered` row and each Spec gaps entry goes through `<gaps>`. A locked requirement left uncovered is level 3 (`P-LockContract`): with no plan approval, nothing else catches it.

Land the plan first, so every worktree and any cold lane read one copy.

</plan>

<spec-change>

**At every task's start, compare the plan's pinned blob (`spec_version`) with the current text:** `git rev-parse <trunk>:<path>`, where `<trunk>` is `main` in a local-only repository and, in a remote-backed one, `<remote>/<base>` straight after `git fetch <remote>` (the `merge` skill's CASE 2). Your worktree and a local mirror both stay on the old text after another lane lands an amendment, so neither counts. With no plan, the pin is the blob at the lock tag. For a spec held outside this repository, `git hash-object <path>` on the copy handed to you, and say the comparison is only as fresh as that copy; its diff is `git -C <owning-repo> cat-file blob <pinned-blob>` written to a temp file, then `git diff --no-index` against the copy.

**A missing path exits 128, which is not "different": there is no diff to read, so hold every task on that member until you have found where the text went. Equal: go. Different: read the diff once** (`git diff <pinned-blob> <trunk>:<path>`; the blob survives a squash-land where the commit may not), **then:**

- hold every task citing a changed requirement id, in flight included, by having Wyrd write `held: spec change <ids>` on it before the re-pin, and clear that when it has re-cut the task from the new text. A hold left in prose, the re-pin releases silently;
- have Wyrd add a follow-up task for each landed task citing one, since its work was built from the old text;
- text no id covers (a definition, a preamble, a section others read) holds every task until you have read it and said which it touches;
- in doubt, hold;
- have Wyrd re-pin, the re-pin commit's body saying per unheld task that the change does not touch it. An unmoved pin re-fires on every later task.

Tasks the change does not reach keep running. A member re-opened to `status: draft` holds all its tasks until it locks again. ⚠ Which task a change reaches is your judgment, and nothing checks it.

</spec-change>

<gaps>

**A gap may have nobody on the other end, so it never parks the lane.** A gap is a spec that is silent, wrong, or carries a criterion that cannot fire; a material-deviation halt under `two-register-contract` is one. Agents report it; you take it by its row in `## Decision levels` or, with no row, by the definitions in **Decision levels** in the reference above, and record which:

- **The row holds an answer:** act on it. Never re-ask.
- **Level 5:** decide, under `dogfooder-default` on a revisitable surface; one line in the landing report.
- **Level 4:** decide, and tell the user at once.
- **Level 3:** stop that task, say so, and hold it for the user with your recommendation attached. In doubt, and it can be undone: it is level 4 or 5.
- **A locked requirement that cannot be built or observed as written** (`P-LockContract`): hold that task for the spec's owner, with the text you recommend. It reaches the user through the spec's own gate, or at once where the fix changes what the user asked for.

Log each under one of the three kinds in the Puck definition's retro paragraph.

Other tasks continue. No answer yet: the hold stays, the lane finishes everything else, reports its holds and ends. A run parked overnight on one question is the failure.

</gaps>

<holds>

⚠ **Unenforced prose: nothing refuses a start or a cut yet.** Written so a tool can. A hold is one line in the plan, a task's `held:` field or a criterion `- [ ] held: <reason>`, and `grep -n 'held:' <plan>` lists them all.

- **A held criterion does not start, nor does a task carrying `held:`.** The rest of a task with one held criterion may go on.
- **No release cut while that grep returns a line.** Landing other deliveries goes on.
- **Wyrd writes and clears the line.** A hold that lives in a message is one the next lane cannot see.

</holds>

<deliveries>

Per delivery, in plan order, in a worktree that lives as long as the work, not the delivery (the Puck definition's `<orchestration>`):

1. **Dispatch by the plan's `Type`** (backend Forge, frontend Rune, full-stack both on their halves, infra Bolt, test Glitch), the task text under `two-register-contract`. Per `P-TDDPairs` (`${CLAUDE_PLUGIN_ROOT}/canon/principles/P-TDDPairs.md`), the implementer writes the unit tests red then green inside its task and Cerberus reviews their assertions against the spec; Glitch writes the test plan from the spec before the build, at the path its task names, and the edge tests against the built artifact after it, inside the same delivery; pass that path and the spec to the edge-test dispatch. Never dispatch Glitch's edge tests ahead of the build: with no artifact they skip or encode a guess.
2. **Narrow tests inside the task.** Name the command for what changed in the brief. The task's report scopes its claim to what it ran.
3. **Two reviewers on code, Cerberus and Warden, on every delivery of code, and no build or test on a review dispatch.** They catch what the build's own tests pass. Paste the project's signed actor set into each dispatch, and give Cerberus the spec and the implementer's red-run commits so it grades the unit-test assertions against the spec and diffs red against green. The implementer fixes the class each finding names and adds no new mechanism, which comes back to you as a build-or-defer call; the reviewers read what every fix changed and what depends on it, stating the search that found the dependents and its range, told which text a ruling or a lead edit answering no finding added, under `<posture>`'s stopping rule. A security-tagged finding closes per the `brief` skill's `<roles>`, a level never closes one, and an open one holds the delivery until its closure route has run.
4. **The repository's full gate once, before landing, after the last fix.** Running it per dispatch is what turns the clock into waiting; the landing bar does not fall. It runs again on the merged trunk after landing (the Puck definition's `<orchestration>`), whatever else the repository states about `--verify-cmd`.
5. **Land through the `merge` skill,** building and running through the shipped entry point, an unfinished feature off per `dev-loop`'s `<slicing>`. Tag the commit's `Retro:` line truthfully: a layer, a material deviation and a locked-requirement escalation reach the user by it and by their level.

</deliveries>

<real-run>

**A delivery is not done until its real run is recorded as seen; nothing counts as working until seen working for real, and a green suite is not that.** Run the built thing through the shipped entry point and read what it did, on real input, or realistic input with a fake credential before the task that can bear real data. Record one line:

`Real run: <real|realistic> · <command and input> · <what you saw> · <tree or version>`; kind `real` adds `· approved: <the user's answer, where it is recorded>`, and a later real run cites the first run's. `Real run: none · wired by T<N>` is valid only for a task whose `Reaches` says so, or `none · no entry point` where the repository declares that.

An exit code is not what you saw. Describe real data, never copy it. The line goes in the landing commit's body when the run came first, or on the task record when the run needs the landed artifact, and the task stays open until it exists. ⚠ Unenforced: nothing fires this but you; `verify-work` reads it afterwards.

**The first run on real data waits for the user:** Bolt walks the runbook, the user approves, the run is attended, and other tasks continue. An open security-tagged finding on the code also holds this run, and the ask to the user names it. An answered row does not lift the stop.

</real-run>

<report>

**State what you decided, each at its level, never a list for the user to rule on; only what `<gaps>` holds reaches the user as a question.** Per delivery: the landed commit, the gate's exit code, the reviewers, the real-run line, each `protection-settled` call. Then every hold with its reason.

**⛔ Never tell the user another tree is safe to delete unless you show it is yours:** its `git worktree list` line and the dispatch that cut it. A tree from another lane can hold ignored work, and deleting it reports nothing.

</report>

</build>

*Reinforces: `P-IncrementalSlicing`, `P-LockContract`, `P-TrustThenRetro`.*
