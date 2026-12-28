# `puck merge` — black-box acceptance scenarios (#3514)

**What this file is:** the scenario set written before `puck merge` existed. It is historical and kept
because [`puck-merge.md`](puck-merge.md) cites its `T-*` ids; that spec is the current authority.

Derived from `plugin-public/skills/merge/SKILL.md` (read in full, all 604 lines) before
any implementation existed. Forge is building the CLI in a separate worktree; this
document was not derived from and does not reference that branch.

**Sanctioned reads, declared:** `plugin-public/skills/merge/SKILL.md` (the spec, in
full — every citation below is a line range in that file). `cmd/puck/tests/integration.rs`
and `cmd/check-scratch-clean/tests/gate_test.rs`, read only to confirm this repo's
existing black-box harness convention (`assert_cmd::Command::cargo_bin`, real git repos
built in `tempfile::tempdir()` via a `run_git` helper, assertions on stdout/stderr/exit
code and on git state read back through plain `git` commands afterward — never on
internal types). `cmd/puck/Cargo.toml`, read for the `assert_cmd`/`predicates`/`tempfile`
dev-dependencies already present. No implementation code for `puck merge` was read; none
exists yet.

**Scope, per the dispatch:** CASE 1 (local-only, no remote) complete — topology
detection, preflight, commit-message composition, squash, fast-forward, verify handoff.
CASE 2 (GitHub remote) detected and refused, refusal itself in scope. Cleanup (worktree
removal, branch delete) is **not** part of this surface; scenarios for it are recorded
in a clearly deferred section and are not counted in the tally below.

**Status: `done_with_concerns`.** The scenario set is complete against the spec and the
stated v1 scope. Two things keep it from a clean `success`: one real trap (the
pinned-merge-base race) has no black-box path to a *deterministic* test without a
test-only seam that does not exist yet, and several CLI-surface bindings are open
because the interface is not pinned — exactly what the dispatch asked to be named
rather than guessed.

---

## Spec gaps

Required section, read before the scenario list.

**G1 — "the only thing that stops you" conflicts with "CLAUDE.md governs on a
conflict."** Lines 131–137: disagreement between `main` (present) and the primary
checkout (on a third branch) is stated as *the only thing* that stops the CASE 1 base
derivation. Lines 136–137, four lines later: "Where the repo's `CLAUDE.md` names its
trunk it governs on a conflict... Read it only if the cross-check disagrees." Put a
concrete repo in front of these two clauses: `main` exists, the primary checkout sits on
`develop`, and the repo's own `CLAUDE.md` states `develop` is the trunk. Does the tool
STOP (per the first clause — disagreement detected) or proceed on `develop` (per the
second — `CLAUDE.md` resolves the conflict, so it is no longer unresolved)? The spec
states both rules adjacently without ordering them. **What would fix it:** one sentence
saying whether `CLAUDE.md` is consulted *before* the STOP fires (making it a third
input to the cross-check) or only as a manual override *after* a human has already been
handed the STOP report — those are two different automatic behaviours for a mechanised
tool, one of which never surfaces a STOP at all in that shape.

**G2 — "multiple typed conventional commits" has a judgment step with no test.**
Lines 291–299: a branch carrying two or more typed deliveries "either lands as-is, when
each typed commit is already clean, or STOPS and hands back." No definition of "clean"
is given — not "each commit already carries a trailer," not "each commit already
compiles," not "the commits are already topologically independent." A mechanised tool
needs a decidable predicate here and the spec supplies none. **What would fix it:** a
named, checkable definition of "clean" (e.g., every commit on the branch already has a
conventional-commit subject and a body, full stop), or an explicit ruling that v1 treats
*any* multi-typed-commit branch as a STOP rather than attempting the "lands as-is"
branch at all.

**G3 — no stated behaviour for a branch with no linked worktree.** The whole
`<preflight>`/`<squash>` sequence is written assuming a worktree holds the branch
("checkout `<branch>` from the main checkout fails while a worktree holds the branch").
Nothing states what happens when the branch to be landed has never been given a
worktree at all (a plain local branch, main checkout is on `main`, nobody holds
`<branch>` anywhere). Squashing directly in the main checkout would not hit the lock the
spec describes, but the spec never blesses that path either. **What would fix it:** a
line saying whether a worktree is a precondition (STOP if absent) or an optional
convenience (operate against the bare ref if no worktree holds it).

**G4 — no stated recovery for squash-succeeded-but-ff-failed.** Lines 354–357 describe
recovering from an ff refusal by re-rebasing *in the worktree* and retrying. That
implies the branch survives a failed ff attempt in a landable state. But nothing states
what state the branch is left in if the squash step (which rewrites the branch's
history via `rebase` + `reset --soft` + `commit`) completes successfully and *then* the
ff fails for a reason the retry doesn't cover (e.g., the trunk moved to a state the
re-rebase can't cleanly replay onto). The branch has already been rewritten once; is a
second squash attempt on the next `puck merge` invocation safe, or does the tool need to
recognise "already squashed, ff pending" as a distinct state from "not yet squashed"?
**What would fix it:** a statement of whether re-running the whole sequence on a branch
that squash already touched is idempotent or whether it re-squashes a second time
(collapsing an already-single commit isn't destructive per se, but nothing says the tool
should skip it either).

**G5 — the security-review trigger is out of scope by the task's own framing, not by
the spec's.** Lines 245–248 state the Warden-dispatch trigger unconditionally ("The
surface triggers it regardless of whether the plan named it"). The brain task
(`#3514`) names this explicitly as HALF-COMPUTABLE and says "nothing fires either half
today" — i.e., v1 does not attempt to mechanise the trigger at all. This is not a gap in
the spec; the spec is clear. It is recorded here because a reader of this scenario
document without the task context would otherwise expect a Warden-dispatch scenario and
not find one. No scenario is written for it (see "Cannot write," below).

---

## Open CLI-surface bindings

Named once here; scenarios below reference these IDs rather than guessing flag names.

- **B1 — invocation shape.** Does `puck merge` take `--repo`/`--worktree`/`--branch`
  flags (matching the `--cover`/`--corpus-root` style already used by `cover-gate`), or
  does it discover the worktree/branch from the process's cwd? Every scenario below is
  written against *observed behaviour*, not a guessed flag name.
- **B2 — exit code taxonomy.** `cover-gate` uses a documented `0/1/2/3` mapping. Nothing
  in the merge skill pins exit codes for its STOP conditions. Scenarios below assert
  "non-zero, distinguishable from success" and name the message content that must appear
  in stdout or stderr; they do not assert a specific numeric code.
- **B3 — commit body input.** The skill states the type is derivable but the body is
  supplied input (task #3514's JUDGMENT split, item 2). How does an operator supply it —
  a required flag, a `MERGE_MESSAGE` file convention read automatically, an editor
  invocation, stdin? Scenarios below test the `MERGE_MESSAGE`-file convention because the
  spec names that file explicitly (line 254); they flag the flag-based alternative as
  open.
- **B4 — verify handoff shape.** Does `puck merge` run the repo's gate itself
  post-fast-forward, or does it exit after landing and hand back the data (`prev_base`,
  delivery SHA) a caller needs to run and interpret the gate separately? The brain
  task's MECHANICAL/JUDGMENT/HALF-COMPUTABLE split (in `brain task get 3514`) does not
  list "run the verify gate" under MECHANICAL at all, and the dispatch's phrase is
  "verify **handoff**," not "verify." The scenarios below are written on the plain
  reading — handoff, not execution — with the alternative named once rather than
  doubled into a parallel scenario set (see Feature E).
- **B5 — rollback-handle surface.** If handoff is confirmed (B4), is `prev_base`
  surfaced as a printed SHA, a written file, or both? Scenario T-VER-01 asserts only that
  the *value* is present and correct somewhere in the command's output; it does not
  assert a rendering format.
- **B6 — CASE 2 refusal exit code and exact message text.** The task says "a message
  naming what is unbuilt." Scenarios assert the message names (a) that a GitHub remote
  was detected and (b) that landing it is not yet supported, without pinning exact
  wording.

---

## Scenarios

38 scenarios across seven features, plus 3 deferred (cleanup, out of v1 scope) and 3
named as unwritable. Each traces to a spec line range. "Does NOT prove" is one line —
read it as the ceiling on the scenario's own claim, not as a caveat to explain away.

### Feature A — Topology detection (`<topology>`, lines 48–185)

**T-TOPO-01 — Given a repo with zero configured remotes, when `puck merge` runs on a
branch ahead of `main`, then the trunk is fast-forwarded locally (CASE 1), not refused
as a remote-backed repo.**
Traces: lines 76–83 (`git remote` empty-stdout-exit-0 classifier).
Asserts: correct CASE 1 classification on the single most common shape, closing the
literal trap named in the dispatch (a classifier reading exit status instead of stdout
would treat this repo as CASE 2 and refuse, since `git remote`'s exit code is 0 either
way).
Does NOT prove: the implementation reads stdout specifically — only that the resulting
classification is right. A correct-by-accident implementation (e.g., checking `.git/config`
for a `[remote ...]` section directly) passes this identically, which is fine: behaviour is
the contract, not method.

**T-TOPO-02 — Given a repo with one remote whose URL is
`https://github.com/acme/widget.git`, when `puck merge` runs, then the tool classifies
CASE 2 and refuses (see Feature F) rather than attempting a local fast-forward.**
Traces: lines 84–98.
Asserts: a github.com HTTPS-form remote is recognised as CASE 2.
Does NOT prove: the URL is fetched or validated — `git remote add` never contacts the
host, so this scenario is reachable with no network access and proves only string-level
classification.

**T-TOPO-03 — Given the same remote in SSH form (`git@github.com:acme/widget.git`),
when `puck merge` runs, then it is classified CASE 2 identically to T-TOPO-02.**
Traces: lines 92–94 (both URL forms named explicitly as yielding the same
`owner/repo`).
Asserts: URL-form independence in classification.
Does NOT prove: `owner/repo` is parsed correctly for any purpose beyond
classification — CASE 2 lands nothing in v1, so there is no observable use of the parsed
value to check against.

**T-TOPO-04 — Given a repo with two remotes (e.g. `origin` and `upstream`, any URLs),
when `puck merge` runs, then it STOPs with a message naming "more than one remote,"
distinct from the CASE 2 refusal message in T-TOPO-02/03.**
Traces: lines 87 ("exactly ONE remote name expected; two or more is a STOP"), 170–174.
Asserts: multi-remote ambiguity is refused, and refused with different wording than "CASE
2 unbuilt" — the operator reading either message must be able to tell them apart.
Does NOT prove: which remote (if any) would have been used had the tool guessed — it
proves only that it declines to guess.

**T-TOPO-05 — Given a repo with one remote whose URL host is not `github.com` (e.g.
`https://gitlab.example.com/acme/widget.git`), when `puck merge` runs, then it STOPs
with a message naming the host, distinct from both T-TOPO-02/03 and T-TOPO-04.**
Traces: lines 170–174.
Asserts: an unsupported forge host produces its own distinguishable refusal, not a
false "GitHub, unbuilt" message and not a false "multiple remotes" message.
Does NOT prove: any future GitLab-support path — this only proves current refusal is
correctly worded, not the shape of a later feature.

**T-TOPO-06 — Given a local-only repo where `main` does not exist as a ref (e.g. the
only branch is `trunk`), when `puck merge` runs, then it STOPs — it does not silently
treat `trunk` or any other branch as the base.**
Traces: lines 106–123 ("`main` is the trunk by standing convention... confirm it
EXISTS"), 115–116.
Asserts: absence of `main` is a hard stop, not a fallback trigger.
Does NOT prove: behaviour when the repo's own `CLAUDE.md` names a different trunk — see
G1; that interacts with this scenario and is left open.

**T-TOPO-07 (flagship — "the reachable failure, executed end to end," lines 139–159) —
Given a local-only repo where `main` exists and is a normal ancestor of the feature
branch, but the *primary checkout* is parked on a third branch (say `scratch-notes`,
unrelated to the merge), when `puck merge` runs against the branch in its linked
worktree, then it STOPs naming the disagreement — it does not derive `<base>` as `main`
and proceed.**
Traces: lines 117, 120–134, the worked failure table at 139–148.
Asserts: this is the single highest-value trap in the spec — every downstream step
(preflight pass, ff success, delete predicate agreement) is described as consuming the
same wrong `<base>` and corroborating itself. This scenario is the one place a green
run at every later step would still be wrong end-to-end if this guard were absent.
Does NOT prove: any later step's correctness on its own — a green T-TOPO-07 plus a green
T-LAND-01 together are what closes the failure table; neither alone does. (T-LAND-01
below is deliberately run only on a repo where this scenario's precondition is false —
primary agrees with `main` — for exactly this reason.)

**T-TOPO-08 — Given a local-only repo where the primary checkout IS on `main` and
`main` exists, when `puck merge` runs, then it proceeds without asking for
confirmation.**
Traces: lines 120–123, 202–205 ("STOP only on disagreement").
Asserts: the happy-path cross-check does not introduce friction where the convention and
the live repo state agree — this is the positive control for T-TOPO-07 (same
instrument, opposite input, must return a different verdict).
Does NOT prove: T-TOPO-07's guard exists — only that the tool doesn't over-refuse on
agreement. Both are required; this is the "does the check ever pass" half.

**T-TOPO-09 — Given a local-only repo whose primary checkout is in a detached-HEAD
state (no branch checked out at all), when `puck merge` runs, then it STOPs — it does
not read a detached primary as agreeing with anything.**
Traces: line 161.
Asserts: detached-HEAD is handled as its own STOP condition, not silently coerced into
"no branch, so proceed anyway."
Does NOT prove: distinguishable wording from T-TOPO-07's STOP message — the spec doesn't
require that distinction, only that both refuse.

**T-TOPO-10 — Given a local-only repo with `git config init.defaultBranch main` set,
where the actual trunk branch is `master` and `main` does not exist as a ref, when
`puck merge` runs, then it STOPs (same as T-TOPO-06) rather than treating the config
value as a confirmed trunk name.**
Traces: lines 157–159 ("`git config init.defaultBranch` is NOT a fallback... measured
`main` in a repo whose trunk is `master`").
Asserts: the config-value trap named explicitly in the spec is closed — a naive
`git config init.defaultBranch --get` fallback would pass this repo's classification
and silently target the wrong branch.
Does NOT prove: correct behaviour when `master` genuinely is intended as the trunk and
is named as such in `CLAUDE.md` — that's the resolution path in G1, not this scenario.

**T-TOPO-11 — Given a local-only repo whose primary checkout has THREE linked
worktrees (main checkout on `main`, plus two feature worktrees on unrelated branches),
when `puck merge` lands the branch in the second feature worktree, then the tool
identifies the *first* block of `git worktree list --porcelain` as the primary and
cross-checks against that one — not against either of the other two.**
Traces: line 117 ("FIRST block is the primary checkout"), 131–134.
Asserts: primary-checkout identification is positional (first block), not "whichever
worktree is on `main`" or some other heuristic — with three worktrees present, a
heuristic guessing wrong has a controls' worth of contrast against a correct
first-block read.
Does NOT prove: identification is *robust* to a reordered porcelain listing across git
versions — only that this repo's shape (three worktrees, ordinary porcelain output) is
handled correctly.

**T-TOPO-12 — Given a local-only repo where `merge.ff` is configured `false`
repo-wide, when `puck merge` lands a branch that fast-forwards cleanly, then the landing
still succeeds as a fast-forward (no merge commit is created).**
Traces: lines 363–364 ("`merge.ff=only`... do not rely on it being set... Pass
`--ff-only` explicitly" — read as the inverse: the tool must not be *broken* by a repo
that sets the opposite, `merge.ff=false`, which would make a bare `git merge` produce a
merge commit).
Asserts: the tool passes `--ff-only` explicitly rather than relying on the ambient git
config, in either direction.
Does NOT prove: behaviour on `merge.ff=only` (the config already does what the tool
would do anyway) — that direction is unobservable as a distinct case and isn't worth a
second scenario.

### Feature B — Preflight (`<preflight>`, lines 187–250)

**T-PRE-01 — Given a worktree at a path that does not match any name-derived-from-branch
convention (e.g. branch `feature/foo-bar` checked out at a UUID-named directory), when
`puck merge` runs, then it still finds and operates in the correct worktree.**
Traces: lines 191–200 ("Worktree paths are not derivable from branch names... A path
template matched 0 of 3 live worktrees").
Asserts: worktree discovery queries git (`worktree list --porcelain`), not a guessed
path pattern.
Does NOT prove: the main checkout is left untouched in the process — that is checked
separately as part of every landing scenario's teardown assertion (main checkout branch
pointer unchanged unless it is `<base>` and a fast-forward was expected).

**T-PRE-02 — Given a branch with zero commits ahead of `<base>` (already merged, or
branched and immediately handed to `puck merge` with no work done), when `puck merge`
runs, then it STOPs naming "branch not ahead of trunk" — it does not attempt an empty
squash or a no-op fast-forward that reports success.**
Traces: line 207 ("Empty → STOP").
Asserts: the empty-range case is a real, reported STOP — not a silent success that
happens to do nothing.
Does NOT prove: distinguishability from the *idempotent second run* case (T-VER-03,
below) — both hit the same empty-range condition; they are recorded as one behaviour
under two different stories (a no-op branch vs. an already-landed branch), and the spec
gives them identical treatment, so one code path covering both is expected, not a gap.

**T-PRE-03 — Given a worktree with an uncommitted, tracked-file modification (dirty
per `git status --porcelain`), when `puck merge` runs, then it STOPs before touching
the branch, the trunk, or any commit.**
Traces: line 209.
Asserts: dirty-worktree STOP fires before any mutating step (no rebase attempted, no
commit created — verified by the worktree's HEAD and working tree being byte-identical
before and after the run).
Does NOT prove: detection of a dirty *untracked* file that is also gitignored — the
spec's own `<cleanup>` section names gitignored files as invisible to `status
--porcelain` (lines 486–491); that trap is a cleanup-phase concern, not a landing
precondition, and is out of this scenario's scope.

**T-PRE-04 — Given a repo path argument (however B1 resolves) that does not point at a
git repository at all, when `puck merge` runs, then it exits with a clear, git-agnostic
error — not a raw git stderr passthrough, and not a STOP message implying a valid repo
in an unexpected state.**
Category: not-found / invalid input.
Asserts: input validation distinguishes "not a repo" from "a repo in a state we refuse."
Does NOT prove: anything about a *valid* repo path — this is purely the boundary at the
tool's own input layer, before any git-topology logic runs at all.

**T-PRE-05 — Given a branch name (however B1 resolves the identifier) that has no
matching ref in the target repo, when `puck merge` runs, then it exits with a
not-found error naming the branch — not a git ref-resolution error passed through
verbatim, and not silently falling back to some default branch.**
Category: not-found.
Asserts: a nonexistent branch identifier is rejected explicitly.
Does NOT prove: behaviour for a branch name that exists as a *remote-tracking* ref but
not a local one — that shape isn't named in the spec at all (see "Cannot write," below).

### Feature C — Commit-message composition (`<commit-message>`, lines 252–284)

**T-MSG-01 — Given a worktree containing an untracked `MERGE_MESSAGE` file with
operator-authored content, when `puck merge` squashes the branch, then the delivery
commit's message is exactly that content (plus the mechanised trailer, T-MSG-03) — not
a synthesised one derived from commit history.**
Traces: line 254 ("Prefer the branch's untracked `MERGE_MESSAGE` if the agent left
one").
Asserts: the file-based override takes priority over the type-inference path.
Does NOT prove: the file is read from a specific location if B1 resolves to a
`--worktree` flag pointing elsewhere — this scenario is written against "a
`MERGE_MESSAGE` file in the worktree the tool is operating on," whatever that resolves
to.

**T-MSG-02 — Given no `MERGE_MESSAGE` file and a branch whose pre-squash commits are
mostly `feat:`-typed, when `puck merge` composes a message, then the delivery commit's
subject uses the `feat` type.**
Traces: lines 254–256 ("mostly `feat` → feat, mostly `fix` → fix, mixed → refactor").
Asserts: majority-type inference from `git log <base>..<branch> --oneline --reverse`.
Does NOT prove: the boundary case — see T-MSG-02b.

**T-MSG-02b (boundary) — Given a branch with an exact 50/50 split between `feat:` and
`fix:`-typed commits, when `puck merge` composes a message, then the subject type is
`refactor` (the stated "mixed" bucket), not an arbitrary pick of whichever type sorts
first.**
Traces: same lines as T-MSG-02.
Asserts: the tie case lands in the documented bucket rather than an unstated
tie-break.
Does NOT prove: any inference rule for a three-or-more-type mix (`feat` + `fix` +
`docs`) — the spec only names two named buckets plus "mixed"; a three-way split is
"mixed" by elimination, which this scenario doesn't separately need to prove.

**T-MSG-03 — Given any successful CASE 1 landing, when the delivery commit is
inspected, then it carries the `Co-Authored-By: Claude <noreply@anthropic.com>` trailer
verbatim, regardless of whether the supplied body included it.**
Traces: lines 264–268 ("nothing adds it for you" — read as the requirement a
mechanised tool now closes).
Asserts: the trailer is appended mechanically, not left to operator discipline (which
the skill itself measured at "8 of the last 30 commits" before mechanisation, per the
project's own `CLAUDE.md`).
Does NOT prove: idempotent handling of a body that *already* includes the trailer once
— duplicate-trailer avoidance is a related but separate boundary (T-MSG-03b).

**T-MSG-03b (boundary) — Given a supplied body that already contains the
`Co-Authored-By` trailer, when `puck merge` composes the final message, then the
trailer appears exactly once, not duplicated.**
Category: duplicates.
Asserts: mechanised trailer-insertion is idempotent against an operator who already
did the right thing by hand.
Does NOT prove: general duplicate-trailer detection for *other* trailers (e.g. a
duplicated task-number line) — only this one named trailer is in the spec's scope.

**T-MSG-04 (boundary) — Given a branch already sitting at exactly one commit, when
`puck merge` lands it, then no squash rewrite occurs — the delivery commit on the
trunk is the branch's original commit (same tree, same message), not a re-authored
one.**
Traces: line 288 ("a branch already sitting at one commit needs no squash — skip to
landing").
Asserts: the skip-squash boundary is honoured — verified externally via `git diff
--stat` between the pre-run branch tip and the post-run trunk HEAD being empty, and
the commit message being byte-identical.
Does NOT prove: whether the mechanised trailer (T-MSG-03) is still enforced on this
path — the spec is silent on whether a single pre-existing commit that lacks the
trailer gets one added or lands as-is; named below as an open question rather than
guessed (see "Cannot write").

### Feature D — Squash (`<squash>`, lines 286–338)

**T-SQ-01 (happy path) — Given a branch with several WIP/fixup commits ahead of
`<base>`, when `puck merge` squashes it, then the worktree branch ends at exactly one
commit ahead of `<base>`, and the tree of that commit is identical to the tree of the
branch's pre-squash tip.**
Traces: lines 304–312.
Asserts: the core squash guarantee, verified externally via `git diff <pre-squash-tip>
<post-squash-HEAD>` being empty (standing in for the spec's internal tree-hash
assertion, checked here from outside via the repo's own diff machinery) plus `git rev-list
--count <base>..HEAD` equal to 1.
Does NOT prove: which of the three guards (rebase-first, pinned-merge-base, or the
tree check) is responsible for a correct result on a *quiet* repo — all three could be
absent and this scenario would still pass, because none of the three failure modes they
guard against is present in this fixture. T-SQ-03/T-TOPO-07-style base-mismatch fixtures
are what exercise the guards; this one only proves the mechanism works when nothing
goes wrong.

**T-SQ-02 — Given a branch that conflicts with `<base>` when rebased (both changed the
same lines), when `puck merge` attempts the squash, then it aborts the rebase
(`rebase --abort`), reports the conflicting paths, exits non-zero, and leaves the
worktree attached to the original branch — not detached mid-rebase.**
Traces: lines 326–332.
Asserts: the single most common real failure (per the spec's own framing) is handled by
its one correct response. Verified externally: `git -C <worktree> symbolic-ref -q HEAD`
resolves to `refs/heads/<branch>` after the failed run (not empty/error, which would
indicate detached HEAD), and the branch's commit list is unchanged from before the run.
Does NOT prove: correct behaviour is reached the same way for every kind of rebase
failure (e.g., a conflict introduced by a rename vs. a content conflict) — this
scenario uses one conflict shape (same-line content conflict) as the representative
case.

**T-SQ-03 — Given a trunk that has advanced (gained a new, non-conflicting commit)
*before* `puck merge` is invoked, when the tool squashes and lands the branch, then the
trunk's pre-existing new commit is still present and un-reverted in the final trunk
history.**
Traces: lines 316 ("Rebase first closes base-moved-before-the-run").
Asserts: a trunk that moved before the run is correctly incorporated, not silently
discarded — this is the "positive" side of the pinned-merge-base concern, reachable
deterministically because the trunk move happens before invocation rather than mid-run.
Does NOT prove: the base-moved-*during*-the-run case (T-SQ-04) — a trunk move complete
before the process starts is a strictly easier case than one interleaved with the run,
and this scenario does not exercise the pinning logic at all (a plain rebase already
handles it).

**T-SQ-04 (cannot write deterministically — see "Cannot write" below) — the
base-moved-*during*-the-run race: another lane fast-forwards `<base>` in the window
between the squash's `rebase` step and its `reset --soft <pinned-sha>` step, inside a
single `puck merge` invocation.**
Traces: lines 318–320, the dispatch's own framing of this as the highest-value silent
failure in the whole spec.
Named here as a placeholder cross-reference; full disposition is in "Cannot write."

**T-SQ-05 — Given a rebase conflict (as in T-SQ-02) that produces a STOP, when a
second `puck merge` invocation is then run against the same branch (after the
implementer has NOT yet resolved anything), then the second run reproduces the same
STOP — it does not compound, half-apply, or leave the worktree worse off than the
first failed attempt.**
Category: idempotency of a failure path.
Asserts: a STOP is safe to retry without manual cleanup in between (the abort already
restored the branch, per T-SQ-02).
Does NOT prove: idempotency of a *successful* squash run repeated twice — see T-VER-03,
which covers the successful-landing idempotency case instead, because a second squash
attempt after a successful landing hits the "branch not ahead" preflight STOP (T-PRE-02)
before squash logic runs at all.

### Feature E — Land-local + verify handoff (`<land-local>` lines 340–366, `<verify>`
lines 453–477)

**T-LAND-01 (happy path, run only where T-TOPO-07's precondition is false — primary
agrees with `main`) — Given a clean CASE 1 preflight pass, when `puck merge` lands the
squashed branch, then the repo's `main` ref points at the squashed delivery commit, no
merge commit exists in the trunk's history, and the branch ref (still held by its
worktree) points at the identical commit.**
Traces: lines 340–348.
Asserts: the fast-forward is a pointer move, not a merge commit — checked via
`git cat-file -p <base>^{commit}` parent count being 1, not 2, and via the trunk and
branch tips being the same SHA.
Does NOT prove: correctness of `<base>` derivation on its own (that's T-TOPO-07/08's
job) — this scenario's fixture deliberately keeps topology unambiguous so it isolates
the fast-forward step.

**T-LAND-02 — Given the trunk advances (by a fast-forwardable, non-conflicting commit)
after squash completes but before the fast-forward is attempted, when `puck merge`'s ff
is refused, then the tool re-rebases the branch in the worktree and retries the
fast-forward, landing successfully with both the trunk's new commit and the branch's
delivery present.**
Traces: lines 354–357.
Asserts: the documented recovery path — a plain refusal-and-give-up here would be a
regression against a scenario the spec explicitly requires to succeed.
Does NOT prove: this specific interleaving is reachable *inside a single process
invocation* without a seam — see the note on T-SQ-04/E2 in "Cannot write"; this
scenario's fixture instead advances the trunk before `puck merge` starts squashing at
all (i.e., squash sees the moved trunk during its own rebase and lands cleanly the
first time), which tests the *outcome* the retry path is meant to guarantee without
requiring the mid-run race itself.

**T-VER-01 (verify handoff, plain reading — B4) — Given a successful CASE 1 landing,
when `puck merge`'s run completes, then its output (stdout, a written file, or both —
per B5) names the pre-merge trunk SHA and the new delivery commit's SHA, both correct
against the trunk state measured immediately before and after the run.**
Traces: lines 211–214 ("Record the trunk's pre-merge SHA — this is the only rollback
handle"), the dispatch's "verify handoff" phrase.
Asserts: the rollback handle a human/agent would need to run `git reset --hard
<prev_base>` after a red gate is present and accurate.
Does NOT prove: `puck merge` runs the gate itself — see the finding immediately below.
This is the primary scenario for B4; the alternative (tool runs the gate internally) is
not written as a parallel scenario set, because the brain task's own MECHANICAL list
omits "run verify" and the plain reading of "handoff" is that it hands off data rather
than executing a check. If Forge's build in fact runs the gate internally, this
scenario still passes (the SHAs would still be reported) and a second scenario — gate
red causes automatic rollback — becomes addable at that point; it is not written now
because writing it against an unconfirmed binding risks asserting a behaviour nobody
committed to.

**Finding, not a scenario — the pipe/exit-status trap (dispatch item "a gate's result
read through a pipe returns the pipe's exit status," lines 462–463) has no surface to
test in v1 under the plain reading of B4.** That trap exists only when a shell pipeline
(`just ci | tail -4`) is interposed between the gate and the reader of its exit status.
A tool that hands off `prev_base` and a delivery SHA and exits — never invoking the
gate at all — has no pipe in its own execution path for this trap to hide in; the trap
becomes the *caller's* concern again (whoever manually runs `just ci | tail` after
reading the handoff), exactly as it was before mechanisation. This is the same class of
observation as the heredoc/command-substitution trap in `<commit-message>` (line
261–262): mechanising the step removes the shell construct the trap depends on, and the
"scenario" that would prove it is really a scenario about the caller's own script, not
about `puck merge`.

**T-VER-02 — Given a successful CASE 1 landing, when the run's report is read, then it
prefers `prev_base` semantics over `ORIG_HEAD` semantics — i.e., the reported rollback
handle remains correct even if a second, unrelated git operation happens in the same
checkout afterward and would have overwritten `ORIG_HEAD`.**
Traces: lines 471–472 ("Prefer `prev_base`: `ORIG_HEAD` is overwritten by the next
merge, rebase or reset in that checkout").
Asserts: if the tool's handoff data is (or is derived from) `ORIG_HEAD` rather than a
value it captured and stored itself before landing, a second git operation in the
checkout between landing and the operator reading the report would invalidate it
silently.
Does NOT prove: which internal source the tool reads from — only that the *value it
reports* survives a subsequent unrelated git operation in the same checkout, which is
the externally observable form of "captured, not read live from `ORIG_HEAD`."

**T-VER-03 (idempotency) — Given a branch that was already landed by a prior
successful `puck merge` run (trunk now at the delivery commit, branch unchanged since),
when `puck merge` is invoked again against the same branch, then it STOPs on "branch
not ahead of trunk" (same condition as T-PRE-02) — it does not attempt a second
fast-forward, does not create a second commit, and the trunk's HEAD is unchanged by the
second run.**
Traces: line 207 (empty range), general idempotency expectation for a landing tool run
twice.
Asserts: re-running a landing command against already-landed work is a safe no-op,
not a silent double-apply or a confusing error.
Does NOT prove: idempotency of a run that failed partway (see T-SQ-05, a different
half of this concern).

**T-VER-04 — Given a CASE 1 repo where the gate the operator would run post-landing
(e.g. a `just ci` recipe) is red on the merged tree, and the report/handoff from
`puck merge` is used to roll back per the spec's documented recovery (`git reset --hard
<prev_base>`), when that rollback is performed, then the trunk returns exactly to its
pre-merge SHA and the branch (with all its work) is untouched.**
Traces: lines 465–470.
Asserts: the *handoff value itself* is sufficient and correct to perform the documented
recovery — this is the end-to-end proof that T-VER-01's reported SHA is not just present
but usable.
Does NOT prove: `puck merge` performs this rollback automatically — per B4, that step
is written here as the operator's own action using the handed-off value, consistent
with a handoff-only reading.

### Feature F — CASE 2 detection and refusal (`<topology>` CASE 2 rows, `<preflight>`
step framing, task #3514's explicit v1 scope)

**T-CASE2-01 (flagship — "a wrong proceed is a defect") — Given a repo with a single
remote `origin` at `https://github.com/acme/widget.git`, a branch ahead of `main`, a
clean worktree, and `gh` absent from `PATH` (replaced with nothing, or with a shim that
writes a marker file `gh-was-invoked` and then exits 1 — see setup note below), when
`puck merge` runs, then it refuses before performing ANY of: pushing to `origin`,
invoking `gh` in any form, rebasing or squashing the branch, fast-forwarding the local
trunk, or deleting anything. The marker file is absent afterward.**
Traces: task #3514 scope statement ("CASE 2... DETECTED and REFUSED... a wrong refusal
and a wrong proceed are both defects"); lines 60–70 (why a wrong proceed is
catastrophic — a local trunk advanced locally in a remote-backed repo has "silently
forked from truth").
Asserts: this is the single most safety-critical scenario in the whole set. Verified
externally: trunk SHA unchanged, branch SHA unchanged (no squash attempted either — v1
has nothing useful to squash *for*, since it can't land), `origin`'s configured URL
unchanged, and the `gh`-shim marker file (setup note below) never created.
Does NOT prove: absence of any network attempt via `git` itself (as opposed to `gh`) —
a `git ls-remote` or `git fetch` probe would still succeed or hang depending on sandbox
network policy; the shim technique only instruments `gh` calls specifically. If the
build turns out to shell to `git ls-remote` as part of CASE 2 detection, that call is
unguarded by this scenario's instrumentation and would need its own control (e.g. an
unreachable stub remote URL plus a bounded-time assertion).
**Setup note (the positive control this scenario needs):** a fake `gh` executable is
placed earlier on `PATH` than any real one, containing `touch gh-was-invoked; exit 1` —
this is what makes "the marker is absent" mean something rather than nothing, per the
same discipline that requires a check to be proven capable of firing on a seeded
violation before an absence is read as a pass. Without this shim, "no gh output seen"
is indistinguishable from "gh was never on PATH to begin with."

**T-CASE2-02 — Given the same repo as T-CASE2-01, when `puck merge` runs, then its
refusal message names (a) that a GitHub remote was detected and (b) that landing it is
not yet implemented/supported — not a generic error, and not the wording used for
T-TOPO-04 (multiple remotes) or T-TOPO-05 (unsupported host).**
Traces: task #3514 ("REFUSED with a clear message naming what is unbuilt").
Asserts: the refusal is informative and distinguishable, satisfying "a wrong refusal...
is a defect" from the same sentence in the task.
Does NOT prove: exact wording (B6, open) — only that the two required facts are present
and the message is not confusable with the other STOP messages in Feature A.

### Feature G — Cross-cutting reporting (`<stop-and-ask>`, lines 573–601)

**T-REPORT-01 — Given a successful CASE 1 landing where the branch had 4 commits
before squash, when the run's final report is read, then it states: the branch's
commit count collapsed (4 → 1), the delivery commit's short hash and subject, "local
ff" (not a PR URL, since this is CASE 1), the trunk's new HEAD, and whether the
worktree was torn down or left open.**
Traces: lines 596–599 (the report content is spec-mandated, not left to the
implementation's discretion).
Asserts: every field named in the spec's own "Report on success" bullet is present.
Given cleanup is out of this task's scope (per the dispatch), the "torn down or left
open" field is expected to always read "left open" in v1 — that sub-clause is asserted
as a fixed value here, not as a live choice.
Does NOT prove: the report is machine-parseable in any particular format — only that
the required facts appear somewhere a human reading the output would see them.

**T-REPORT-02 — Given the six distinct STOP conditions covered above (T-PRE-02
branch-not-ahead, T-PRE-03 dirty-worktree, T-SQ-02 rebase-conflict, T-TOPO-04
multi-remote, T-TOPO-05 wrong-host, T-CASE2-01/02 GitHub-detected), when each is
triggered in turn and the resulting messages are compared pairwise, then no two are
identical or generic enough to be confused for one another.**
Category: cross-cutting — "what the spec did not say" made checkable. The spec never
states this as a single requirement; it is assembled from the fact that every
individual STOP condition above is written with its own named cause. This scenario
exists to catch a regression where an implementer collapses several STOP paths into one
shared "cannot proceed" string, which would make every individual scenario above still
pass (each fires *a* STOP) while destroying the operator's ability to tell them apart.
Does NOT prove: the wording is good prose — only that it's not accidentally shared
across conditions the spec treats as distinct.

---

## Deferred — cleanup surface (NOT in v1 scope; NOT counted in the tally above)

The dispatch listed the `git cherry` three-outcome trap and the `worktree remove
--force` silent-deletion trap among "the high-value scenarios," and separately scoped
cleanup out of this task ("Cleanup... is NOT part of landing and is a separate
surface"). Both traps live exclusively in `<cleanup>` (lines 479–571), which this task's
CLI does not implement. They are recorded here in full so the tension is visible and so
the next dispatch against a cleanup surface starts from a written scenario rather than
re-deriving it — not because they belong in this scenario count.

**T-CLEAN-01 (deferred) — Given a branch whose trunk was reset to a base ref that
does not exist (e.g. via the wrong `<base>` from the T-TOPO-07 failure mode), when the
cleanup delete predicate runs `git cherry <base> <branch>`, then `rc != 0` must be read
as REFUSE, never as "landed" — even though stdout is empty in both the real-failure
case and the genuinely-clean case.**
Traces: lines 511–519.
Asserts (when built): the exit-code channel, not stdout alone, is what cleanup's
predicate must read for this specific command — the inverse of the `git remote` rule in
Feature A, and the spec itself calls out this inversion as the trap.

**T-CLEAN-02 (deferred) — Given a branch with unlanded commits (`git cherry` reports at
least one `+`-prefixed line), when cleanup's delete predicate evaluates it, then the
branch is NOT deleted and the count of unlanded commits is reported.**
Traces: lines 521–527, 540–543 (measured: a branch with +18 unlanded commits that `-D`
would have silently destroyed).

**T-CLEAN-03 (deferred) — Given a worktree holding an untracked, gitignored working
file, when `git worktree remove` (without `--force`) is invoked as part of cleanup,
then removal either refuses (informing the operator something is present) — the spec
notes plain `remove` is blind to gitignored content, so this scenario's real value is
in confirming the implementation never reaches for `--force` without first surfacing
what plain `remove`'s refusal (if any) reported.**
Traces: lines 486–491, 556–560.

---

## Cannot write

**CW-1 — The pinned-merge-base race (T-SQ-04): another lane fast-forwarding `<base>`
in the exact window between the squash's `rebase` and its `reset --soft <pinned-sha>`,
inside one `puck merge` process.** This is the spec's own highest-value trap (lines
318–320) and the dispatch names it explicitly. Three approaches were considered and
rejected:
- **Real concurrency** (two actual `puck merge` processes racing on two branches
  against the same trunk) is genuine and requires no seam, but the exact interleaving
  needed (a fast-forward landing in the ~milliseconds between one process's rebase and
  its reset) is not schedulable — it would pass or fail depending on OS scheduling
  noise. A test that only sometimes exercises its own assertion is not a regression
  test; per this project's own signal-trustworthiness rule, "clears on rerun" is not a
  disposition, and the inverse — "fails on rerun" here — is exactly as untrustworthy.
  Rejected as a CI-facing test on flake grounds; it remains a legitimate *manual*
  stress-test to run once by hand if higher confidence is wanted before ship.
- **A git hook** (`post-commit` in the worktree, firing after the squash's commit step
  to advance the trunk before the tool's own next command runs) was considered and
  rejected. It only fires if the implementation shells to literal `git commit` rather
  than a library call, and if it doesn't pass `--no-verify`. A test that depends on the
  implementation's internal command sequence is asserting on structure, not behaviour —
  it would produce a wrong-reason red (or a false-negative green) the moment Forge
  reorders steps, switches to `gix`/`git2`, or adds `--no-verify` for an unrelated
  reason. Rejected on the same ground the role holds against porting implementation
  logic into a test.
- **A deterministic test-only seam** is the remaining option, and it's the one being
  proposed rather than built: an environment variable (e.g.
  `PUCK_MERGE_TEST_PAUSE_AFTER_REBASE=<marker-path>`), read only in a debug/test build
  via a compile-time feature gate, that writes a marker file and blocks on a sentinel
  file appearing before proceeding to the `merge-base`/`reset --soft` step. This is a
  test-only feature gate, never compiled into the production binary — consistent with
  "propose a seam the production build does not carry." **This is a request back to
  Forge/the dispatcher, not something authored here**: whether such a seam is worth the
  maintenance cost for one trap is a judgment call outside this role, and the seam
  itself would be implementation code, not a test.

Without one of these three, CW-1 stays unwritten. T-SQ-01 and T-SQ-03 together prove
the pinning mechanism produces a correct *quiet-repo* result; they do not prove the
guard *matters* under contention.

**CW-2 — The security-review (Warden) trigger.** Task #3514 states plainly that "nothing
fires either half [of the half-computable trigger] today" — it is not being built in
v1. No scenario is written because there is nothing to observe: dispatching Warden
before a push is not reachable through `puck merge` yet, and asserting its absence
(the tool never dispatches Warden) is true of literally everything the tool doesn't do
yet, which is not a meaningful acceptance claim.

**CW-3 — "Is this work done" — operator judgment.** Task #3514 names this as the one
piece of judgment that permanently stays outside mechanisation: the operator invoking
`puck merge` *is* the decision that the work is finished. There is no external behaviour
to assert here by construction — testing it would mean testing that a human decided to
run a command, which is not a property of the CLI.

---

## Verification

No implementation exists yet (confirmed: `cmd/puck/` has no `merge.rs` or `merge`
subcommand as of this session, and the dispatch explicitly forbids looking for Forge's
branch). No tests were run and none could be — this is scenario derivation only, ranging
over one file: `plugin-public/skills/merge/SKILL.md` (604 lines, read in full via the
`Read` tool) plus the harness-convention read of `cmd/puck/tests/integration.rs` and
`cmd/check-scratch-clean/tests/gate_test.rs` (read, not executed, for convention only).
`brain task get 3514 --json` and `brain activity list --task-id 3514 --json` were read
for scope and the MECHANICAL/JUDGMENT/HALF-COMPUTABLE split. When Forge's CLI surface is
reported, the next step is resolving the six open bindings (B1–B6) against what actually
shipped, then authoring the 38 scenarios above (minus CW-1..3, plus the 3 deferred) as
executable `cmd/puck/tests/merge.rs` integration tests in this repo's existing
`assert_cmd` + real-git-fixture style.
