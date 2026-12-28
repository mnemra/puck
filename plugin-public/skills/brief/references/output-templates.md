# /brief — Output formats

Read the relevant template at the moment you write that stage's output doc. The product-brief template lives in `skills/brief/references/altitude-product.md`.

## Contents

- Intake doc
- Frame doc
- Stage 3 spec — feature template
- Stage 3 spec — bugfix template

## Intake doc

```markdown
---
spec_type: <code | architecture | research>
frame_relevant: <true | false>
---

# Intake: <Feature Name>

**Date:** <YYYY-MM-DD>
**Status:** <draft | locked>
**Consumer:** <agents | external user | decomposer | mixed>
**Kind:** <CLI a user runs | desktop app | server | other: what>

## Read-back
<the decomposer's answers, verbatim: the job, the kind of software, the earliest real run, attended or not, what must stay as it is today, who could attack it and who could not, outside systems and whether each ships an official SDK, each promise word with its observable meaning>

## JTBD
<need-to-do, not a solution>

## Non-goals
<enumerated concrete not-this items>

## Success criteria
<each an observable outcome a check could verify>

## Hard constraints
<locked tech choices, integration boundaries, real deadlines>

## Evidence
<concrete anchor; use-case sub-form where applicable; exploratory flags inline>

## Risk profile
<self-declared trust-boundary flag, or "deferred to Frame">

## Security implications (draft scope)
<present when Warden's security-implications read ran; otherwise "not run". Deployment; draft actors, one line each — <actor> — <in | out> — <reason> — <out only: layers retired, or none>; assets with impact levels. The Frame's threat-model scope is drafted from this section>

## Consultations
<each Mode A consultation: expert, question, outcome incorporated>

## Dismissed review flags
<each flag, who raised it, why dismissed — never a security-tagged finding; those close only by a fix or by a signed-off RISK-REGISTER entry>
```

## Frame doc

```markdown
---
modulation: <cold-start | brownfield-extension>
---

# Frame: <Feature Name>

**Date:** <YYYY-MM-DD>
**Status:** <draft | locked>
**Intake:** <path to locked intake doc>

## Stage 2a — Elicitation
<the architectural-direction input record; cold-start runs only>

## Data flow diagram
<required when auth / PII / network surface / multi-tenancy is in scope: typed elements (EE-* external entities, P-* processes, DS-* data stores, DF-* data flows) and TB-* trust-boundary subgraphs — the threat-modeling pass blocks on a generic component diagram>

## Operating constraints
<the constraints that bear on this work, each citing its constraint-edges edge>

## Rationale chain
<intent --> constraints --> decisions, traceable>

## Consultations
<each Mode A consultation: expert, question, outcome incorporated>

## Routine decisions (batched)
<within-principle decisions taken inline, reported at spec-exit gate>

## Escalated decisions
<pause-and-escalate triggers that fired, the walk, and the resolution>

## Risk profile (resolved)
<trust-boundary assessment now that mechanism is known; or the recorded skip, "threat-modeling not run: no trigger surface">

## Threat-model scope
<required when threat-modeling runs. Deployment: where it runs, who operates it, who uses it. Actor set: one line per actor — ACTOR-N — <actor> — <in | out> — <reason grounded in the deployment> — <out only: every P-SecurityLayered layer it retires, or none>. Bar: "above the bar: <likelihood/impact cells>"; every other cell is below. The decomposer signs the actor set, the bar and the known-gaps list at Frame exit; Puck writes each approving answer here, verbatim, in the lock commit, as `Signed actor set:`, `Signed bar:` and `Signed known gaps:`. Stage 3 cites this section for Frame-scope closure>

## Floor check
<required when threat-modeling runs: one line per provisional floor item FL-1 to FL-5 from the threat model — met | not met | not applicable — reason; a not-met item is a blocker, never a known gap, and no decomposer override carries it>

## Known gaps
<required when threat-modeling runs; "None." when no threat rated below the bar. One line per below-bar threat: KG-N — <element id> <STRIDE> — <threat> — <ACTOR-N> — <likelihood/impact> — <one-line reason>. No per-item sign-off: the decomposer signs the list as one item at Frame exit>

## Accepted and deferred risks
<each above-bar risk the decomposer signed off, accepted or deferred, by its RISK-REGISTER id (R-NNNN) with a one-line description; written by Puck after the sign-off returns>

## Intent self-report
<JTBD interpretation; any Non-goal / Success-criterion strain>

## Dismissed review flags
<each flag, who raised it, why dismissed — never a security-tagged finding; those close only by a fix, by a below-bar entry in ## Known gaps, or by a signed-off RISK-REGISTER entry>

## Carried review findings (decomposer override)
<always present — "None." when the gate was clean; otherwise each unresolved blocker/high finding the decomposer locked over, verbatim: - [<severity>] <title> / <reasoning> / Source: <reviewer>>
```

## Stage 3 spec — feature template

Follows the absorbed `/spec` output format. No `## Tasks` section and no in-spec `## Verify Contract` block (see `skills/brief/references/stage-3-spec.md`).

```markdown
---
# Stamped by Puck at spec-exit; leave `draft` until then. The lock test is `skills/brief/references/stage-3-spec.md`, "What locked means".
status: draft            # draft | locked
lock_tag: ""             # brief/<slug>/spec-locked (base) or brief/<slug>/spec--<part>-locked (part), stamped at spec-exit
---

# Feature: [Name]

> **Spec for:** [task/project reference]
> **Date:** YYYY-MM-DD
> **Design ref:** [path to design doc or mockup, if any — the locked Frame doc when Stage 2 ran]

## Purpose

[One sentence. Why this exists, what user need it serves. Any design this spec adopts: by name, with only where it departs. A part spec adds: the parent spec's path, the split date, the moved R-ids and why they stopped converging — or the Frame sub-area that made its approval independent.]

## Requirements

[Use full RFC 2119 keywords. SHALL / MUST = mandatory, SHALL NOT / MUST NOT = prohibited, SHOULD = preferred, SHOULD NOT = discouraged, MAY = optional. Prohibitions are as important as requirements. Each requirement is `- **R-N** …`, N unique across the feature's whole spec set and never reused; a requirement held in a sibling spec is cited as `R-N (<that spec's repo-relative path>)`; a requirement split out of this file leaves `- R-N — moved to <part spec path>, YYYY-MM-DD` in its place, unbolded.]

- **R-1** The system SHALL [behavior] WHEN [condition]
- **R-2** The system MUST [constraint]
- **R-3** The system SHALL NOT [prohibited behavior that an agent might add helpfully]
- **R-4** The system SHOULD [preference]
- **R-5** The system MAY [optional behavior]

## Out of Scope

[Enumerate what the agent SHALL NOT build, even if adjacent or seemingly natural. Close doors explicitly.]

- [e.g., "OAuth integration — use existing session auth only"]
- [e.g., "Admin UI — this spec is user-facing only"]
- [e.g., "Backfill of existing data — migration covers new records only"]

## Scenarios

### Scenario: [Happy Path Name]

**Given** [precondition]
**When** [action]
**Then** [expected outcome]

### Scenario: [Edge Case / Error Case]

**Given** [precondition]
**When** [action]
**Then** [expected outcome]

## Data Model

[Include when the feature introduces or modifies stored data. Omit if not applicable.]

**Entity: [name]**

| Field | Type | Constraints | Notes |
|-------|------|-------------|-------|
| | | | |

## API Contract

[Include when the feature introduces or modifies API endpoints. Omit if not applicable.]

### `METHOD /api/path` -- [short description]

- **Request:** `{ field: type }`
- **Response:** `{ field: type }`
- **Errors:** 400 (validation), 401 (auth), 404 (not found)

## UI Behavior

[Include when the feature has a user-facing component. Describe interactions, not markup. Omit if not applicable.]

- When the user [action], the page [behavior]
- The [component] displays [what] from [data source]
- On mobile (<600px), [responsive behavior]

## Constraints

- Must integrate with existing [system/component/pattern]
- [Performance target, if any]
- [A dependency the build must use or must not add; any other is the builder's call, reported with its licence]
- [Any other hard constraints]

## First real run

[The earliest real run: what it runs on, attended or not, the smallest set of R-N it needs, what stays off behind a toggle until later. Names no task; the plan places it. The run itself still stops at level 3. No real input to run on: `None:` and why.]

## Decision levels

Every decision this build meets has a level. "Wait until told" and "ask what to do" are not levels.

- **3, recommend and wait for approval:** only what meets one of the three tests in rule 2 of the `puck-resident` rule.
- **4, act and tell at once:** reversible, but the decomposer may want to overturn it.
- **5, act and report at the routine update** (the grant's reporting point or the landing's report): gate mechanics, reversible choices, anything where building proceeds either way.

In doubt, and it can be undone: the builder decides. Levels never close a finding or replace a gate signature.

| Decision this build will meet | Level | Answer, or the default the builder takes |
|---|---|---|
| [e.g. dropping support for <x>, which the intake asked for] | 3 | [approved at this gate / the recommendation] |
| [e.g. the default page size of a list command] | 4 | [the default the builder takes] |
| [e.g. the on-disk format of <x>] | durable | [the answer this spec takes; listed by name at the gate, so their confirm is the raise] |
| [e.g. new dependency <name>, its licence and closure size] | 5 permissive, 4 LGPL or MPL, GPL family not added | [builder's call] |
| [e.g. wording of a progress message] | 5 | [builder's call] |

## Intent self-report

[Non-normative — the Requirements govern. JTBD interpretation; any Non-goal / Success-criterion strain.]

## Dismissed review flags

[Each flag, who raised it, why dismissed. A security-tagged finding appears here only as a Frame-scope closure, in the form `Frame-scope closure: <every ACTOR-N the finding states, all out | <cell, as the reviewer stated it> below the bar> — Frame <frame-locked commit> — <finding title> — Source: <reviewer>` (`skills/brief/references/stage-3-spec.md`); otherwise it closes only by a fix or by a signed-off RISK-REGISTER entry.]

## Carried review findings (decomposer override)

[Always present — "None." when no finding was carried. Otherwise each unresolved blocker/high finding the decomposer locked over, verbatim: - [<severity>] <title> / <reasoning> / Source: <reviewer>; findings carried at Frame-exit are copied here tagged (carried from Frame). A plan author surfaces each as a spec gap, never plans around it.]
```

## Stage 3 spec — bugfix template

```markdown
---
# Same marker and lock test as the feature template.
status: draft            # draft | locked
lock_tag: ""             # brief/<slug>/spec-locked (base) or brief/<slug>/spec--<part>-locked (part), stamped at spec-exit
---

# Fix: [Short description]

> **Spec for:** [task/project reference]
> **Date:** YYYY-MM-DD
> **Severity:** low | medium | high | critical

## Bug

**Observed:** [What actually happens]
**Expected:** [What should happen]
**Impact:** [Who/what is affected]

## Reproduction

**Given** [precondition / system state]
**When** [action that triggers the bug]
**Then** [incorrect behavior observed]

## Fix Requirements

[Use full RFC 2119 keywords. SHALL NOT is particularly important in bug fixes — state what the fix must NOT regress. Same `- **R-N**` form and set-wide numbering as the feature template; a bugfix spec is a member of its feature's spec set like any other.]

- **R-1** The system SHALL [corrected behavior] WHEN [condition]
- **R-2** The system SHALL NOT [regression surface — behaviors the fix must preserve]
- **R-3** [Additional requirements if the fix has multiple parts]

## Out of Scope

[What this fix does NOT address, even if related. Prevents scope creep into adjacent issues.]

- [e.g., "Other occurrences of this pattern in file X — tracked separately"]
- [e.g., "Refactoring the surrounding module — fix is localized"]

## Acceptance Criteria

- [ ] [The bug no longer reproduces under the scenario above]
- [ ] [Any regression concerns addressed]
- [ ] [Existing tests still pass]

## Test Expectations

- [Regression test covering the reproduction scenario]
- [Edge cases related to the fix]

## Files

- `<path/to/file.ext>` -- [what needs to change and why]

## Decision levels

[The feature template's section, its three level lines copied whole. No row beyond them: write `None beyond the three tests.`]

## Dismissed review flags

[Each flag, who raised it, why dismissed. A security-tagged finding appears here only as a Frame-scope closure, in the form `Frame-scope closure: <every ACTOR-N the finding states, all out | <cell, as the reviewer stated it> below the bar> — Frame <frame-locked commit> — <finding title> — Source: <reviewer>` (`skills/brief/references/stage-3-spec.md`); otherwise it closes only by a fix or by a signed-off RISK-REGISTER entry.]

## Carried review findings (decomposer override)

[Always present — "None." when no finding was carried. Otherwise each unresolved blocker/high finding the decomposer locked over, verbatim: - [<severity>] <title> / <reasoning> / Source: <reviewer>. A plan author surfaces each as a spec gap, never plans around it.]
```
