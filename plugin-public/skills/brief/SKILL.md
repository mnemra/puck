---
name: brief
description: Load when work needs a spec — "brief this", "we need a spec", "frame this feature", or any intent that will be built, small changes included. The single entry for spec-producing work: Intake, Frame and Spec, each closed by a human gate.
argument-hint: "<intent | path | task id> [--project=<name>] [--altitude=feature|product]"
---

<brief>

Take the decomposer's intent plus the locked constraint framework and produce a spec a build can run from: their decisions front-loaded, each decision the build will meet assigned its level, the earliest real run named. Human touchpoints at the three gates in `<pipeline>`, and nothing else between them unless a pause-and-escalate trigger fires.

`/brief` is the **single canonical entry** for any work that produces a spec. Small intent that principles cover cleanly collapses Stage 1 and Stage 2 fast (**Lightweight path**, `references/stage-1-intake.md`).

<roles>

Role names map once, here:

| Role | Who | Holds |
|---|---|---|
| **Decomposer** | The user | Intent-source and final acceptor. Writes the intake; confirms every human gate; decides every escalated conflict; signs the actor set, bar and known-gaps list at Frame exit, and one by one every above-bar accepted or deferred risk and every security finding neither fixed nor closed by an exception below. |
| **Puck** | Puck | Drives the Intake and 2a elicitation directly; dispatches consultations and reviews; reconciles findings — **a security finding is never dismissed with a reason: it closes only as the security-tagged rule below allows**; writes every lock tag, after the decomposer's confirm returns. Never authors the Frame synthesis or the Spec. |
| **The Architect** (designed-tier author) | DaVinci | Authors the 2b Frame synthesis and the Stage 3 Spec; holds the spec-exit canon-conformance gate before the decomposer's touchpoint. Locks against canon; never surveys, never decomposes into tasks, **never writes a lock tag**. |
| **The Researcher** | Sage | Input to the Architect. |
| **Plan-tier author** | Wyrd | Decomposes the locked spec at the designed → committed transition, and does one dry decompose before the spec-exit gate. Never the Architect. |
| **Reviewers** | Cerberus (default), Warden (security mode), Glitch, Bolt, Pixel, Forge, Rune, Sage, a prose editor | Mode A and Mode B per the `expert-consultation` skill; Warden proposes a risk's disposition, never records one. |
| **Canon-conformance reviewer** | Charon | Reviews the spec against canon once, before the spec-exit gate, dispatched by Puck. The one distinct canon lens on the Architect's spec. |

**Security-tagged — decided by these rules, never by the finder's choice.** A finding is security-tagged when any one holds: Warden raised it in security mode; it cites `V-Security` or a principle anchored to it (`P-SecurityLayered`, `P-LeastAuthority`); it names a threat category, a CWE or a trust boundary; or its classification is in doubt. A security-tagged finding closes only by a fix or by the decomposer's per-finding sign-off with a register entry Puck writes — never by a reason alone, from anyone. Two exceptions: at Frame, a below-bar threat's known-gaps line, signed with the list; from Stage 3, **Frame-scope closure** (`references/stage-3-spec.md`). An unrated finding counts as above the bar.

</roles>

<arguments>

Arguments as typed: $ARGUMENTS

- The arguments — free-text intent, a path, or a task ID. Optional flags:
  - `--project=<name>` — the target project; fires the **project trigger** (Stage 0). Default: the repository the session is rooted in (`D-ProjectIsARepo`).
  - `--altitude=<feature|product>` — default `feature`; `product` authors the product brief (`references/altitude-product.md`).

</arguments>

<pipeline>

Intent (incl. `/research` output) → `/brief` [ Stage 0 | Intake | Frame | Spec ] → the plan tier → Implement.

Cold-start (default): three human touchpoints — intake-exit, Frame-exit, spec-exit — plus the 2a elicitation loop; brownfield-extension collapses 2a and lightens Frame-exit to a "no surprises" scan.

**One feature per brief, spec and plan; the product brief stays the map of features.** One feature is what goes live together, the words canon's toggle rule uses. A brief or spec covering more is split first, or it grows past what a lane can read cold. A change that really spans features, such as a schema, is carved out as its own feature first.

**First move.** Read `references/elicitation-envelope.md` now. Then **load the `expert-consultation` skill with the Skill tool** — every review round, consultation and stopping rule runs under it.

**Project-repo outputs need a worktree.** The intake doc (`<project>/docs/intent/`), the Frame doc and the spec (`<project>/docs/specs/`) are written in a harness-managed worktree (`P-Worktrees`), committed on the branch while the work is open, and landed with the `merge` skill.

**The lock, stated once. Puck performs it, after the decomposer's confirm returns; no other agent writes a tag.** Two moves: a commit on the branch; an annotated tag on that commit, `brief/<slug>/<stage>-locked` (stage ∈ `intent`, `frame`, `spec`) with message `brief lock: <stage> <path>`; a part spec's tag **name** is `brief/<slug>/spec--<part>-locked` and its message is still `brief lock: spec <path>` — the path carries the part. The **first** lock of a doc is `git tag -a` with no `-f`: if the tag already exists and its message names a different path, halt `lock-anchor-exists:<stage>` and pick a distinct slug. `-f` is only for a re-lock of the same path after a Reframe, an explicit unlock or a reviewed split. An amend or squash cannot move the tag. A tag cut on a file still reading `status: draft` passes every later check, so the stamp goes in that commit. The **upstream-freshness check** runs once, in the spec-exit pre-gate pass (`references/stage-3-spec.md`), and compares `git rev-parse brief/<slug>/<stage>-locked:<repo-root-relative path>` with `git hash-object <path>` now — match → proceed; drift → halt `freshness-violation:<stage>`; tag absent → halt `lock-anchor-missing:<stage>`.

</pipeline>

<stage-0>

**Mandatory baseline load.** Every `/brief` run, the lightweight path included, begins by loading the constraint baseline into working context **before** any intake question:

| Artifact | Path |
|---|---|
| Canon preamble (the conflict procedure) | `${CLAUDE_PLUGIN_ROOT}/canon/PREAMBLE.md` |
| Architecture values | `${CLAUDE_PLUGIN_ROOT}/canon/values/` (`V-*`) |
| Architecture principles | `${CLAUDE_PLUGIN_ROOT}/canon/principles/` (`P-*`) |
| Shipped decision records | `${CLAUDE_PLUGIN_ROOT}/canon/decisions/` (`D-*`) |
| Constraint graph + edges (walked in Stage 2) | `${CLAUDE_PLUGIN_ROOT}/canon/constraint-edges.md` |
| Project ADRs — whenever the **project trigger** fires | `<project>/docs/src/adrs/P-*.md` |

**Project trigger:** fires when `--project=<name>` is set, OR a project path is detected — which, for a session rooted in a repository, is the repository itself. When it fires, Stage 0 loads that project's ADRs *and* Stage 1a runs the Project Alignment Audit; the audit never runs without the project's ADRs in context.

**Read `references/altitude-product.md` now on `--altitude=product` runs**, or when the lifecycle tiers (**idea → committed → designed → live**) are needed.

</stage-0>

<stage-1>

**Intake — the decomposer writes; Cerberus reviews.** Read `references/stage-1-intake.md` at Stage 1 entry; it carries the full mechanics of every item below.

- **1a. Project Alignment Audit** — when the project trigger fires, read what the project holds before intent capture. A missing older artifact blocks nothing.
- **Read-back** — before any field: the job, the kind of software, the earliest real run, attended or not, what must stay as it is, who could attack it, outside systems and their SDKs, each promise word with its observable meaning.
- **1b. Intake capture** — the decomposer writes the seven locked fields. The intake-exit gate requires **all-firm**; exploratory items become firm or are deferred out. Stage 2 sees only firm intent.
- **1c. Review pass + iteration** — Cerberus reviews each draft against the Stage 0 baseline; findings resolve (edits) or dismiss (decomposer records why; never a security-tagged one); re-dispatch it. **Iterate until a round produces zero new blocker/high flags** and the all-firm gate is satisfiable.
- **Consultation-during (Mode A)** — orthogonal to 1b–1c. A question Puck should not decide alone goes to the `expert-consultation` skill's **Mode A**. Warden's security read at this stage loads the `security-implications-checklist` skill.
- **1d. Intake-exit gate — human touchpoint 1.** The decomposer confirms validated intent, all firm. On confirm, write the intake doc to `<project>/docs/intent/<feature-slug>.md` and Puck locks it. Puck states the inferred `spec_type` and `frame_relevant` in one line at this gate. `frame_relevant=false` skips Stage 2 (intent → spec direct). Not confirmed → halt `gate-not-confirmed`; no lock.

</stage-1>

<stage-2>

**Frame — cold-start: 2a elicitation + 2b synthesis + Frame-exit gate.** Read `references/stage-2-frame.md` at Stage 2 entry; it carries the full mechanics of every item below.

- **Modulation** — **cold-start** (full 2a → 2b → Frame-exit) or **brownfield-extension** (skip 2a; light Frame-exit scan). Record `modulation:` in the Frame doc frontmatter.
- **2a. Frame elicitation (cold-start only)** — the agent proposes the architectural shape; the decomposer inputs direction; iterate until they have confirmed or locked every open slot.
- **2b. Frame synthesis — the Architect (DaVinci) authors.** Walk the constraint graph; propose operating constraints; batch routine decisions; escalate only what meets a trigger. A `conflicts-with` finding names the axis and presents both sides with a recommendation, and **the decomposer decides it at the Frame-exit gate**, never silently resolved. Risk profile becomes required here; with auth, PII, network surface or multi-tenancy in scope, Warden's security-mode pass loads the `threat-modeling` skill; when no surface applies, the Frame records "threat-modeling not run: no trigger surface". The Stage 2 review pass is **Cerberus**, iterated to zero new blocker/high findings.
- **Intent self-report** — the synthesising agent declares its JTBD reading and any Non-goal / Success-criterion strain, in the Frame and again at the spec.
- **Frame-exit gate — human touchpoint 2** (light scan in brownfield-extension). The decomposer reviews the synthesised Frame before Spec begins and signs the actor set, bar, known-gaps list and each above-bar accepted or deferred risk by id. **Accept** → Puck locks, then Stage 3 · **Revise** → 2b (or 2a if direction shifted) · **Reframe** → Stage 1. Not confirmed → halt `gate-not-confirmed`; no lock.

Output: a **Frame doc** at `<project>/docs/intent/<feature-slug>-frame.md`.

</stage-2>

<stage-3>

**Spec — the Architect (DaVinci) authors; holds the spec-exit gate.** Read `references/stage-3-spec.md` at Stage 3 entry; it carries the full mechanics of every item below, the spec shape, **Decision levels**, the lock test and the pointer to the spec set.

- **Produce a testable spec from the Frame doc** that stops at behaviour, keeps trust-boundary text, names the earliest real run and assigns every decision the build will meet a level. **No `## Tasks` section** — the task surface is the committed-tier plan, Wyrd's. A backfill requirement SHALL require validating the derivation rule against a broad live sample before it is locked or built.
- **Review pass: Cerberus + Warden + Glitch, Bolt once**, selection per the `expert-consultation` skill; Stage 3 narrows nothing else. Iterate to zero new blocker/high findings.
- **Dry decompose — Wyrd, one pass.** When the review rounds reach zero, Puck dispatches Wyrd to report what cannot be sequenced and which observable cannot fire; no plan is kept.
- **Canon-conformance check — Charon, once, before the gate.** Then Puck dispatches Charon, naming the spec under gate, its sibling specs with their statuses, the lock tags and the locked intake and Frame paths. Charon checks lock-tag freshness itself. Charon's Critical and High resolve like any finding or the decomposer dismisses with rationale — a security-tagged one only per `<roles>`.
- **Spec-exit gate — human touchpoint 3.** **Immediately before presenting the gate, Puck runs the lock check on the intake, and on the Frame whenever the locked intake has `frame_relevant: true` or the `frame-locked` tag exists**; a drift, or a required Frame that is missing, halts the gate. The decomposer confirms the locked spec and answers each open level-3 row; agents report the batched routine decisions, the Frame's constraint resolutions and the intent self-report here. Confirmed, zero unresolved blocker/high → Puck locks. Confirmed over unresolved blocker/high (decomposer override) → Puck locks, each carried finding recorded verbatim under `## Carried review findings (decomposer override)`. Not confirmed → halt `gate-not-confirmed`; the spec stays `status: draft`. On confirm, stamp the frontmatter (`status: locked`, `lock_tag`) **before** the lock commit, so the tagged blob carries the stamp. The Frame-exit gate has the same three cases.
- **Several specs per feature — one file, one status.** Part specs and splits are in `references/spec-set.md`, read before a part spec is opened or a sub-area is split.

</stage-3>

<between-gates>

Between the gates agents operate autonomously. The three tests in rule 2 of the `puck-resident` rule are the **only** legitimate human re-entry during a brief; in a build, the spec's `## Decision levels` sorts what lies below them. The table is where they usually fire here.

| Trigger | Action |
|---|---|
| Spec finds a new actor, asset, trust boundary or deployment, and it would be left out of scope or its risk accepted | Pause, escalate: a Frame question |
| Intent ambiguity unresolvable from current inputs | Pause, escalate, re-elicit |
| Substrate pivot that would invalidate locked artifacts in the session | Hard stop, capture as gap note, stash, retro |
| Frame re-lock while any spec in the feature's spec set is locked | Pause, escalate: the decomposer names each locked spec unaffected or re-opened to `draft` |
| Work scoped against an intended-but-undesigned product (project-scoped **feature-altitude** run, no product-intent artifact in the Stage-0 baseline) | Pause, escalate; the resolution is `/brief --altitude=product` first. Never assume what-exists; never synthesize intent. |

Routine decisions (within principles, no rework of done work) execute inline and are batched for report at the spec-exit gate — they are not triggers (`P-TrustThenRetro`). Nor is a principle conflict or a precedent for other projects: take the recommended side, write the axis and both sides in the stage's doc, and they decide it at that stage's gate. The recording discipline for every AskUserQuestion walk is the envelope's.

</between-gates>

<lock-and-handoff>

Read `references/elicitation-envelope.md` now; the carried-finding record is its.

1. Puck locks the spec: commit, tag (`<pipeline>`).
2. **Handoff:** each locked spec goes to the plan-tier author (Wyrd) when the feature moves designed → committed; no conformance pass runs after spec-exit. Surface the triggers that fired, the review rounds run, the intake and Frame paths, and every spec in the set with its status.

**Output formats.** Each stage writes its output doc at its exit gate — **read its template in `references/output-templates.md` at that moment.**

</lock-and-handoff>

<what-not-to-do>

- **No inline code or implementation decisions in any stage output.** Intake is "what," Frame is "which constraints," Spec is "done looks like."

</what-not-to-do>

</brief>

*Reinforces: `P-HeterogeneousReviewers`, `P-TrustThenRetro`.*
