# /brief — Stage 3: Spec (the Architect authors; holds the Spec-exit gate)

Read at Stage 3 entry, with the `expert-consultation` skill loaded.

> **Authoring role:** the Architect (DaVinci) authors the Spec from the locked Frame and holds the Spec-exit canon-conformance gate before the decomposer's human touchpoint. That self-held gate is not the independent check; Charon's review (below) is. The Architect never writes a lock tag — Puck does, after the decomposer's confirm.

## Contents

- The spec shape
- Decision levels
- First real run
- Review pass
- Frame-scope closure — security findings against the locked Frame
- Dry decompose — Wyrd, one pass, before Charon
- Canon-conformance check — Charon, once, before the gate
- Designed-tier vs committed-tier separation
- Backfill requirements
- Spec-exit gate — human touchpoint 3
- What "locked" means — the test a plan author applies

## The spec shape

**1. Determine spec type.** A **bug fix** (fix, patch, regression) uses the bugfix template; a **feature** (new capability, page, endpoint, refactor, dependency upgrade, migration with runtime effects, config change that affects behaviour) uses the feature template. Both are in `skills/brief/references/output-templates.md`. Work that fits neither uses the feature template and narrates the constraint in the spec's Purpose.

**2. Gather context.** Before writing, read: the locked Frame and intake docs; relevant existing code to understand current patterns; the project's own instructions for conventions.

**3. Write the spec.**

- **A spec stops at behaviour.** State behaviour, boundaries, acceptance and lock-in surfaces: schema, wire format, public contract, security control. API shapes on a revisitable surface, internal types, exact test cases and file layout settle in code under the `dogfooder-default` skill, recorded by one line in the builder's report; a gap a build meets there does not reopen the spec. The failure is a spec that grows while nothing is built: sixteen rounds on one spec added 2,906 lines, and six tasks moved once they stopped. ⛔ **Trust-boundary and credential text stays in the spec at whatever depth it needs:** a check that passed on anything and a fail-open refresh were caught there and nowhere else.
- **Adopt, don't re-derive.** Where a design already exists (a project ADR, a sibling project's authentication choice), the spec adopts it by name under `## Purpose` and explains only where it departs. Re-deriving spends rounds on a settled question and leaves a copy that drifts (`V-Consistency`: a divergence with no written reason is the defect).
- **Requirements:** each carries an `R-N` id (integer `N`), unique across the feature's whole spec set and never reused (**Requirement ids**, below). Full RFC 2119 keywords. Prohibitions are as important as requirements — `SHALL NOT` / `MUST NOT` clauses are the primary defence against over-helpful behaviour (retry logic, default substitutions, added scope). `SHOULD` preferred but negotiable · `SHOULD NOT` discouraged · `MAY` optional. A promise word the intake's read-back lists keeps that observable meaning here.
- **Out of scope:** every spec SHALL list what the agent SHALL NOT build, even if adjacent or seemingly required: "OAuth is out of scope" is not obvious to an agent that has learned auth systems usually include OAuth.
- **Scenarios:** Given/When/Then for the primary happy path, key edge cases (empty data, invalid input, auth failures), and any behaviour called out in the Frame.
- **Data Model:** only if the feature creates or modifies stored data. A field table, not SQL.
- **API Contract:** only if the feature creates or modifies endpoints. Method, path, request/response shapes, error codes.
- **UI Behavior:** only if the feature has a frontend. User interactions and responsive behaviour, NOT markup or CSS.
- **First real run** and **Decision levels:** below.

**4. What NOT to include.** No code blocks. No "create this file with this content" — instead "create endpoint that satisfies these scenarios." No implementation decisions. No test code — describe what to test. Exception: a specific algorithm, formula or data format that is non-obvious and critical to correctness goes in as a constraint. No `## Changelog`, no `## Tasks`, no `## Verify Contract`. No commit mechanics, tooling steps or library versions: a spec carrying them locks what is not the design and must be amended when the tool moves. A new dependency the design turns on is a **Decision levels** row, by name.

**An amendment leaves one effective text.** Replace the requirement in place; the prior text is at the prior lock tag and the reason is in the commit. Old text kept beside its amendment leaves no agent a single reading.

**Requirement ids.** A definition is the bold list form `- **R-N** …` at the start of a line; references are unbolded. Ceiling, before assigning: `grep -ho '^- \*\*R-[0-9]\+' <every file of the set> | grep -o 'R-[0-9]\+' | sort -t- -k2 -n | tail -1`. Uniqueness, at every spec-exit: `grep -ho '^- \*\*R-[0-9]\+' <every file of the set> | grep -o 'R-[0-9]\+' | sort | uniq -d` prints nothing. ⚠ **Namespace trip-wire, at every spec-exit:** `grep -n 'R-[0-9]\{4\}' <every file of the set>`. Risk-register ids are `R-NNNN` and share this prefix; a hit halts `id-namespace-collision:<id>`: raise it to the decomposer, and the register-id scheme is renamed before this lock, not read around. Several spec files for one feature, cross-file references and splits: `skills/brief/references/spec-set.md`.

## Decision levels

A spec that does not say whose call each decision is sends the build back to ask: on one project, a keyword proxy put 76 of 277 questions inside a gate and 87 referring back to an earlier ruling. So every spec carries `## Decision levels`: each kind of decision its build will meet, and one of three levels, set here and never at runtime (`P-TrustThenRetro`: the level is a dispatch parameter, not a runtime discovery; level 3 is its *advice*, levels 4 and 5 its *autonomous-with-veto*, told at once or at the digest).

- **Level 3 — recommend and wait for the decomposer's approval.** Exactly the three tests in rule 2 of the `puck-resident` rule, and nothing else. An edit to the actor set, floor, bar or known-gaps list goes by the second: accepting a risk, lowering a floor, or moving an actor out of scope or a cell below the bar asks; tightening or correcting does not. Drafting an edit needs no question, and the Frame re-lock still asks for their signatures.
- **Level 4 — act and tell them at once.** Reversible, but they may want to overturn it.
- **Level 5 — act and report at the routine update.** Gate mechanics, reversible choices, anything where building proceeds either way. The routine update is the spec-exit report during a brief, and the grant's reporting point or the landing's report during a build.

"Wait until told" and "ask what to do" are not levels: both hand the whole problem back.

- **The rows.** The Architect drafts them from the Frame and from the dry decompose, one row per kind of decision: the decision, its level, the answer or the default the builder takes. In doubt, and it can be undone: level 4 or 5.
- **A level-3 row is asked once, at the earliest gate that can answer it:** a route at Frame-exit, the rest at spec-exit. The answer goes in the row, and the build acts on it rather than asking again. ⚠ Answering here does not lift a stop that fires later: the first run on real data still stops when it happens, and a change to what they asked for that nobody foresaw is raised when it appears.
- **Hard to undo.** A choice the spec can foresee gets a row marked `durable`, stating the answer it will take: not a fourth level, a decision closed before the build. Puck lists each such row by name in the spec-exit gate report, so their confirm is the raise and not a blanket one. One no row answers is raised before acting (`P-RaiseDontImprovise`).
- **What levels do not touch.** Levels sort the rest. The gate signatures, the closure of a security-tagged finding, the `brief` skill's `<roles>`, `<between-gates>` and the stopping rule's pause triggers stay as they are. A level never closes a finding.
- **An unlisted decision** takes the level the definitions above give it, and is recorded in the report that took it. With no row: a new dependency that passes the `dev-loop` skill's `<dependencies>` is level 5 when permissive and level 4 on LGPL or MPL, and a GPL-family one is not added; a doctest fence or a naming drift is level 5.

## First real run

Every feature spec names its earliest real run in `## First real run`: what it runs on, attended or not, the smallest set of `R-N` it needs, and what stays off behind a toggle until later. The failure is a build that finishes everything before anyone uses it: one project spent 82% of its active hours after its pipeline worked, with no real run yet, and first contact found defects no review round had. The spec names no task; the plan places this run at the earliest task that can bear it. ⚠ Naming it here does not lift the level-3 stop: the run itself still stops, with Bolt walking the runbook. A spec with no real input to run on says `None:` and why.

## Review pass

This section and **Frame-scope closure** below govern every review round over a locked spec, amendment rounds and autonomous lane runs included; an autonomy grant names this file rather than restating it.

**Cerberus + Warden + Glitch dispatched in parallel, plus one Bolt pass**, reviewer selection per the `expert-consultation` skill. **Bolt runs once on any surface that runs:** a review of the whole spec in its first round, unless the Frame's `## Consultations` records a whole-Frame review by Bolt. A focused Mode A question does not count, and a surface that does not run draws none. Iterate per the stopping rule and its 3-round pick: until a round produces zero new blocker/high findings. Security-tagged findings close per the skill's `<roles>`, with the one exception below.

**Every review dispatch, Charon's included, names the locked Frame's path and its `## Threat-model scope` section, pastes the signed actor set from that section verbatim, and requires each security-tagged finding to state every `ACTOR-N` in the Frame's set that can carry it out and its `likelihood/impact` cell** — likelihood low/medium/high for the worst case within the in-scope actors, impact low/medium/high for what the asset loses. Reviewers at this stage do not load the `threat-modeling` skill, so the dispatch is the only route by which the scale reaches them; a finding without both fields cannot qualify for the exception. A reviewer states those fields and never closes a finding.

## Frame-scope closure — security findings against the locked Frame

The one exception at this stage to the `<roles>` rule that a security-tagged finding closes only by a fix or a per-finding sign-off. Puck applies it from Stage 3 on, against the **locked** Frame's `## Threat-model scope` (deployment, `ACTOR-N` actor set, bar) and `## Known gaps`.

- **Precondition — the scope was signed.** The Frame at its `frame-locked` commit carries all three signed lines under `## Threat-model scope` (`Signed actor set:`, `Signed bar:`, `Signed known gaps:`), each their approving answer, written only in the lock commit, so a missing one is unsigned. And its `## Carried review findings (decomposer override)` holds no finding against `## Threat-model scope`, `## Known gaps` or `## Floor check`. Either fails → no finding closes by this rule; every one closes per `<roles>`.
- **A Frame that predates this skill can carry the signature, through the ordinary Frame-exit gate** (`stage-2-frame.md`, its light scan where that applies). It has no signed lines and no `frame-locked` tag, so the precondition fails on it until it does. The gate runs in full: the floor read, each above-bar risk by id, the three signature asks, each quoting any signature they already gave in prose, and the Frame's Accept as its own question. Only an Accept locks, per **Lock (Frame-exit)**, the one route that writes the tag. A declined signature writes nothing, and a Revise or Reframe follows Stage 2; either way the precondition still fails and every finding closes per `<roles>`. ⛔ Only a returned answer fills these lines: no agent transcribes their signature out of prose or the tracker. ⚠ Prose: a line cannot prove an answer was given.
- **Closes by citing the Frame ruling** — no fix, no sign-off, no register entry — when either holds: the finding states every `ACTOR-N` in the Frame's set that can carry it out, and all of them are out of scope; or the finding's `likelihood/impact` cell is one the Frame's bar marks below. Record it under the spec's `## Dismissed review flags` in the template's form — every `ACTOR-N` the finding states, or its cell as the reviewer stated it, verbatim, plus the Frame lock commit cited, `git rev-parse 'refs/tags/brief/<slug>/frame-locked^{commit}'`. It does not count toward the zero-new-blocker/high rule (the `expert-consultation` stopping rule). At the spec-exit gate, report the count and the list of closures; the decomposer signs the list once, by its own AskUserQuestion, as they signed the known-gaps list, and in the turn after the answer returns Puck records that under the same section. An entry they decline re-opens as a live finding.
- **Does not qualify, and closes per `<roles>`:** a finding that names no actor; a finding where Puck or the reviewer holds that an in-scope actor can carry it out, unless its cell is below the bar; a finding with no rating, or a rating Puck and the reviewer do not agree on, which counts as above the bar; a finding against a threat the Frame's threat model rates above the bar, or against a control a Frame control-class ADR requires — it takes the Frame's rating and is not re-rated at Spec; a finding against a floor item (the `threat-modeling` skill's floor check), which no rating and no actor exclusion lowers; a finding concerning a `P-SecurityLayered` layer that the cited out-of-scope entry does not list as retired.
- **A Frame re-lock re-opens older closures.** Every closure whose cited commit is not the current `frame-locked` commit re-opens as a live finding in the next round and is re-judged against the re-locked Frame. Check (1) of the pre-gate pass includes it: every `Frame-scope closure` line in the spec cites the current commit.
- **A new actor, asset, trust boundary or deployment** — one the locked Frame does not name — is a Frame question, not a Spec finding, and `P-RaiseDontImprovise`'s second test decides who takes it. Bringing it in scope with its controls is Puck's. Leaving it out of scope, or accepting a risk it carries, pauses for the decomposer (the skill's `<between-gates>`). Either way the Frame change is a Frame **Revise** and re-lock.
- **A new technique by an in-scope actor**, against an asset and boundary the Frame already names, stays in Spec and is handled like any other finding. Any control it adds names that `ACTOR-N`; a control that names no in-scope actor is not added, unless it is a floor item.

## Dry decompose — Wyrd, one pass, before Charon

When the review rounds reach zero, **Puck dispatches Wyrd** once to decompose the draft spec dry. Nothing else tests buildability before the lock: reviewers read text, and the planner then finds a requirement needing CI on a version before that version can enter the table, an observable that reads what the change cannot alter, a path named three times and never defined. Each surfaced after approval.

- **The dispatch names it a dry decompose.** No lock test applies and no plan file is written.
- **Wyrd reports what cannot be sequenced, and answers three things:** does each requirement hold at each landing, not only at the end; can each acceptance observable actually fire; is every name it uses defined. Wyrd fills nothing by inference.
- **Findings return as requirements or `## Decision levels` rows,** and each holds the gate until closed. The Architect edits; the changed part and what depends on it get their own review, which states the search that found the dependents and its range. A finding that changes what the decomposer asked for is level 3.
- **One pass, not a round:** it is not re-run on its fixes and does not count toward the 3.
- **Skip test:** only a bugfix spec that skips the plan tier skips this, because no plan will be cut. Puck states the skip.

## Canon-conformance check — Charon, once, before the gate

When the review rounds above reach zero and the dry decompose's findings are closed, **Puck dispatches Charon** once to review the spec for canon conformance. Once, because its late Highs on one long series were a duplicate, a record point and a non-defect: iterating it spent rounds without a catch. Charon carries the method in its own definition, so the dispatch names: the path of the spec under gate, and of every sibling in its spec set with each one's status; the intake doc path with its tag `brief/<slug>/intent-locked`; the Frame doc path with its tag `brief/<slug>/frame-locked`; states the Frame is required when the locked intake has `frame_relevant: true` or the `frame-locked` tag exists, and carries the security-finding fields required under **Review pass**. Charon reads each upstream at `<tag>:<path>` and returns `blocked` on a missing tag, a drifted file or a required upstream that is absent; a `blocked` verdict is no verdict, and the gate stays shut until Charon returns one. Findings resolve (spec edits, whose changed part the round's lenses review) or the decomposer dismisses them with rationale — a security-tagged finding only by fix, by the decomposer's signed-off register entry, or by Frame-scope closure. Charon's Critical and High count as blocker/high and hold the gate until closed. Canon ambiguity Charon surfaces goes to the decomposer, never resolved by the author. The Architect's own canon-conformance pass over its spec is preparation for this step, never a substitute.

## Designed-tier vs committed-tier separation

The Stage 3 Spec is the **designed-tier** artifact (locked Frame + locked Spec = `designed`, `skills/brief/references/altitude-product.md`). Tasks, per-task acceptance criteria, test expectations, files/dependencies and release-binding are **committed-tier** and live in a separate plan document, authored by the **Plan-tier author** (Wyrd) when the feature moves `designed` → `committed`. Per `P-CompositionBridge`, what is being built is durable and how it gets built is transient. A bugfix spec that skips the plan tier carries its own `## Acceptance Criteria`, `## Test Expectations` and `## Files` as the task surface; `## Files` is advisory.

**Carried findings flow forward.** Findings carried at Frame-exit under the Frame's `## Carried review findings (decomposer override)` are copied verbatim into the spec's section of the same name, each tagged `(carried from Frame)`, when the spec is opened; they leave that section only when a Stage 3 fix resolves them. The section is always present — `None.` when no finding was carried — so an omitted section and a clean gate are distinguishable.

## Backfill requirements — validate the derivation rule against a broad live sample

When a requirement **backfills or re-derives** a value from an existing source, the spec SHALL require validating the *derivation rule itself* against a **broad live sample** — a throwaway prototype over the real corpus or the full candidate set — **before the rule is locked or built**, not a handful of hand-picked rows. A small spot-check can agree with the rule by coincidence and hide a divergent tail. Two companion obligations:

- **State the post-backfill invariant** the derived value must satisfy against its source (e.g. "the split SHALL sum to the unified total"). Flag invariants the rule satisfies *by construction*: those make the re-run gate tautological, so the prototype is the real verification.
- **Name the unrecoverable outcome** for a row the rule can't derive (NULL / skip / partial), and have the prototype report how large that tail is. Prefer NULL-where-unrecoverable over a fabricated value.

## Spec-exit gate — **human touchpoint 3**

**Immediately before the gate is presented, Puck runs the pre-gate pass; the same pass runs before every re-lock:** (1) upstream freshness, the lock check in the skill's `<pipeline>`, on the intake and on the Frame, which is mandatory whenever the locked intake's frontmatter has `frame_relevant: true` or the `frame-locked` tag exists (a required Frame that is absent halts `lock-anchor-missing:frame`, so a renamed or deleted Frame halts, not skips), including that every Frame-scope closure cites the current `frame-locked` commit; a drift halt names which upstream drifted; (2) **cross-file reference resolution**, when the set has more than one file (`skills/brief/references/spec-set.md`); (3) the **id-uniqueness grep** and (4) the **namespace trip-wire** (**Requirement ids**, above). Any halt stops the gate or the re-lock.

**The gate is per file.** Each spec in a feature's set is gated, stamped, locked and tagged on its own.

Decomposer confirms the locked spec and answers each level-3 row still open. Agents report in summary the batched routine decisions, the Frame's constraint resolutions, every Frame-scope closure (count and list, signed once as a list), the intent self-report, every `durable` row by name, and the spec's size: lines and bytes, and the delta against its prior lock or first reviewed draft, so a spec that only grew is visible at this gate.

**Filename.** `<project>/docs/specs/<intake-date>-<slug>.md`, with the **intake-exit lock date**, so every artifact of one run shares one date stem.

**Stamp.** On confirm, including a decomposer override, stamp the frontmatter **before** the lock commit: `status: locked`, `lock_tag: brief/<slug>/spec-locked` (`brief/<slug>/spec--<part>-locked` for a part spec). The marker is the human-readable attestation and nothing reads it mechanically; the lock tag is the machine anchor. On `gate-not-confirmed`, nothing is stamped and the spec stays `status: draft`.

**Lock (spec-exit).** On confirm, **Puck** locks the spec per the skill's `<pipeline>`, stage `spec`. With closures on the spec, the lock refuses while their list is unsigned: halt `closures-unsigned`. The reviewer set for the lock's three cases (the skill's `<stage-3>` bullet) is **Cerberus + Warden + Glitch, Bolt's one pass, then Charon**. Carried and unresolved findings follow the envelope's **Doc-lock marker** record; at this stage a security-tagged finding is fixed, closed by Frame-scope closure, or signed off by the decomposer per finding with the `RISK-REGISTER.md` entry Puck writes — a reason alone never closes it, and carrying one at lock needs the same sign-off and entry.

## What "locked" means — the test a plan author applies

A spec is locked when **both** hold; a plan author checks them before decomposing and pushes back on a spec that fails either. **A missing, empty or invalid `lock_tag` is unlocked, never exempt** — deleting the field does not take a spec out of this test. A spec written before this skill (no `lock_tag` was ever stamped) is planned only when Puck's dispatch states the decomposer's lock confirmation for that spec, by path; absent that statement, it fails the test like any other.

1. the tag is present: `git rev-parse -q --verify 'refs/tags/<lock_tag>^{commit}'` succeeds (first, because a `diff` against a missing tag exits 128, which is not drift);
2. the file has not drifted from it: `git diff --quiet 'refs/tags/<lock_tag>' -- <path>` exits 0.

`status: draft` is not locked: a re-open's status edit drifts from a tag stamped `status: locked`. ⚠ A tag cut while the spec still read `draft` passes both limbs; only **Stamp**'s order prevents that, and it is prose Puck holds. The frontmatter fields are the author's own claims and prove nothing by themselves; the tag is what makes the lock the gate's, because only the gate writes it. **What a plan pins** is the lock commit **and** the blob: `spec_version: <git rev-parse '<lock_tag>^{commit}'> blob <git rev-parse '<lock_tag>:<path>'>` — the `^{commit}` suffix matters, because a bare `git rev-parse <tag>` on an annotated tag returns the tag object, not the commit; the blob is content-addressed and stays reachable on the trunk after a squash-land even when the lock commit does not.
