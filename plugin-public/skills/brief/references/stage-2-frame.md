# /brief — Stage 2: Frame (cold-start: 2a elicitation + 2b synthesis + Frame-exit gate)

Read at Stage 2 entry, with the `expert-consultation` skill loaded. **Cold-start is the default**; brownfield-extension collapses 2a and lightens the Frame-exit gate.

## Modulation detection (at Stage 2 entry)

1. Did the Project alignment audit (Stage 1a) find a Frame doc for this project?
2. Does the validated intent propose changes to architectural surfaces (boundaries, transport, plugin model, storage shape, multi-tenancy, auth)?

If (1) yes AND (2) no → **brownfield-extension** → skip Stage 2a; run 2b synthesis directly; Frame-exit gate collapses to a light "no surprises" scan (decomposer ack, not blocking review).

If (1) no OR (2) yes → **cold-start (or surface-altering brownfield)** → run full Stage 2a then 2b then Frame-exit gate.

Record the decision in the Frame doc's frontmatter (`modulation: cold-start | brownfield-extension`).

## Stage 2a — Frame elicitation (decomposer input loop, cold-start only)

1. **Agent proposes the architectural shape.** From validated intent + Stage 0 baseline + any predecessor substrate. Surface: system boundary, component map at architectural altitude, trust boundaries, cross-cutting decision proposals (auth, multi-tenancy, plugin runtime, storage, transport, observability), open ADR slots named with `{{P-XXX}}` placeholders.
2. **Decomposer inputs architectural direction.** Confirms, redirects, or supplies additional constraint not yet in inputs.
3. **Iterate until they have confirmed or locked every open slot.** Each round narrows the proposal and names what is still open.
4. **Output: an architectural-direction input record**, in a `## Stage 2a — Elicitation` section at the top of the Frame doc; it feeds 2b.

**The Architect** (DaVinci) authors the 2b synthesis, anchored to this record + the validated intent + baseline. The Architect **consumes the Researcher's** (Sage's) bounded investigation output as *input*, then decides and locks against canon — it does not survey. Author vs. researcher is THE boundary most likely to drift; hold it by the roster.

## Stage 2b — Frame synthesis (the Architect authors)

From validated intent + Stage 0 baseline + Stage 2a input record (when present):

1. **Walk the constraint graph.** Traverse `${CLAUDE_PLUGIN_ROOT}/canon/constraint-edges.md` from the intent and 2a input record. Surface every edge (`specializes`, `depends-on`, `conflicts-with`, `refines`) that bears on a proposed decision. Traversal rule: most-specific applies when no conflict (per-task > project ADR > shipped decision record > principle).
2. **Propose operating constraints.** The review pass flags conflicts; each `conflicts-with` finding names the axis and presents both sides with a recommendation. The Frame is drafted on the recommended side, says so, and the decomposer decides it at Frame-exit.
3. **Batch routine decisions; escalate only what meets a trigger.** Routine decisions (within principles, no rework of done work) execute inline and are batched for report at the spec-exit gate. A decision matching a pause-and-escalate trigger (the skill's `<between-gates>`) stops and escalates.
4. **Risk profile becomes required here** (field 7) — mechanism is now known; the security-mode review pass runs here, on the now-known mechanism. When auth, PII, network surface or multi-tenancy is in scope, Warden loads the `threat-modeling` skill (Skill tool) for this pass; when none applies, Warden's Stage 2 pass records **"threat-modeling not run: no trigger surface"** in the Frame's `## Risk profile (resolved)` — a skip is written, never silent. Six rules bind the Frame:
   - a Frame without a typed DFD (`EE-*` / `P-*` / `DS-*` / `DF-*` element ids and `TB-*` trust-boundary subgraphs, in the Frame's `## Data flow diagram`) is a **blocker** returned to 2b — the reviewer does not invent the typing;
   - the Frame's `## Threat-model scope`, which the Architect drafts in 2b from the intake's `## Security implications (draft scope)` — or, when that section is absent or reads "not run", from the Frame alone, saying so in the scope section — names the actual deployment, the `ACTOR-N` actor set with each actor in or out of scope and a reason, each out-of-scope entry naming every `P-SecurityLayered` layer it retires or `none`, and the bar as an explicit list of above-bar `likelihood/impact` cells, per the `threat-modeling` skill; a missing deployment, an actor without a reason, an out-of-scope entry silent on layers or a bar not stated as cells is a **blocker**;
   - the Frame's `## Floor check` carries one line per provisional floor item from the threat model (`met`, `not met`, or `not applicable` with a reason); a `not met` item is a **blocker** that no rating, actor exclusion or decomposer override lowers;
   - every proposed control names the in-scope `ACTOR-N` it stops (floor items exempt); a control that names none is not proposed;
   - **Warden proposes each threat's disposition (mitigated / accepted / deferred / known gap) and never records an acceptance or a deferral.** A below-bar threat is a one-line `KG-N` entry in the Frame's `## Known gaps`, with no per-risk sign-off. For every proposed above-bar acceptance or deferral, **Puck** obtains the decomposer's sign-off (an AskUserQuestion per risk, recorded in the turn after the answer returns) and writes the entry in `<project>/docs/src/adrs/RISK-REGISTER.md`; a deferral's entry names what fires the mitigation (`P-Defer`) or is labelled parked with its cadence. The Frame's `## Accepted and deferred risks` lists each by register id;
   - an Accepted or Deferred row in the threat model whose register id does not resolve in `RISK-REGISTER.md` is a **blocker** — Warden checks this on its own output and on every re-review.

The Stage 2 review pass is **Cerberus** (correctness + principle/value-conflict lens per the `expert-consultation` skill); Warden's security-mode pass adds at the field-7 risk trigger, in parallel on cold-start runs.

## Intent self-report (preventive)

The synthesizing agent declares two items in the Frame, and again at the Stage 3 spec, so its *reading* of intent is visible where the human gate can catch a misread:

1. **JTBD interpretation** — "I read the JTBD as X."
2. **Intent strain** — any decision that strains or diverges from an enumerated **Non-goal** or **Success criterion**.

This is self-report, not independence; independence is Charon's review of the spec before the spec-exit gate.

## Consultation-during (Mode A)

When a question touches a domain Puck shouldn't decide alone, invoke the `expert-consultation` skill's **Mode A**. The trigger mix is feasibility-heavy here:

- "Can we even do this? / implementation cost?" → Forge (backend) / Rune (frontend)
- "Established pattern for this architecture?" → Sage (research)
- "How will users experience this architecture decision?" → Pixel (only when architecture affects UX)
- "Security implications of this architecture?" → Warden (security mode), with the `threat-modeling` skill — criterion: auth / PII / network / multi-tenancy in scope
- "How does this deploy / build / run in production?" → Bolt (operational). A focused question is not Bolt's one pass; a whole-Frame review by Bolt is, and **Consultations** records it as one

Record each in the Frame doc's **Consultations** section.

Output: a **Frame doc** written alongside the intake doc: `<project>/docs/intent/<feature-slug>-frame.md`. Template: `skills/brief/references/output-templates.md`.

## Frame-exit gate — **human touchpoint 2** (cold-start; collapsed to light scan in brownfield-extension)

Decomposer reviews the synthesized Frame before Spec begins. **The Frame is the architecture**; reviewing it is the load-bearing checkpoint that distinguishes "correct shape" from "passes agent review of its own work."

What the decomposer reviews:
- System boundary + component map at architectural altitude
- Cross-cutting decisions (auth, multi-tenancy, plugin model, storage, transport, observability), and any route choice already visible: a level-3 decision answered here is one the build does not stop for (`skills/brief/references/stage-3-spec.md`, **Decision levels**)
- Intent self-report — does the agent's declared JTBD reading match the intake, and is any flagged Non-goal / Success-criterion strain acceptable?
- Floor check — every provisional floor item's line, read before the scope is signed
- Threat-model scope and known gaps — the actor set, the bar and the known-gaps list, signed as three items, each by its own AskUserQuestion; Puck holds each answer in-turn, and writes the lines under the Frame's `## Threat-model scope` only in the lock commit, in the turn the Accept answer returns: `Signed actor set:`, `Signed bar:` and `Signed known gaps:`, each followed by their answer verbatim, and only for an approving answer; a decline writes nothing. A signature binds that presentation only: a Revise or Reframe leaves nothing written, and lost context re-asks, which fails safe. An out-of-scope entry's signature, with its retired layers named, is the acceptance of that retirement; no separate trip-wire is recorded
- Above-bar accepted and deferred risks — each register id signed off individually
- A blanket Accept of the Frame signs none of these; each signature is asked for and recorded on its own

Outcomes:
- **Accept** → flow to Stage 3
- **Revise** → Frame doc returns to Stage 2b (or back to 2a if architectural direction shifted); re-run review pass; re-present at Frame-exit
- **Reframe** → if the Frame surfaces an intent mismatch, return to Stage 1 (intake)

**Brownfield-extension collapse:** the gate runs as a light "no surprises" scan — the decomposer acks the Frame against the existing project Frame doc, blocks only if the extension contradicts established architectural surfaces. When threat-modeling ran, the three threat-scope signatures and the floor-check read are still asked in full; the light scan never stands in for them.

**Lock (Frame-exit).** On Accept, **Puck** locks the Frame doc per the skill's `<pipeline>`, stage `frame` — and a re-lock while any spec in the feature's spec set is already locked first fires the skill's `<between-gates>` trigger for it, since no spec is re-checked against a moved Frame mechanically. **When threat-modeling ran, the lock refuses unless all three signed lines are present in the Frame being committed** — a missing one is unsigned; halt `threat-scope-unsigned`, brownfield-extension included, and decomposer override does not waive it. **Nor does override carry a `not met` floor item**: it is fixed, or the decomposer amends the floor; until then the gate cannot lock. The reviewer set for the lock's three cases (the skill's `<stage-3>` bullet) is **Cerberus, plus Warden when the security-mode pass ran**.

Carried and unresolved findings follow the envelope's **Doc-lock marker** record. At this stage a security-tagged finding is fixed, or it is a below-bar threat entered in `## Known gaps` and signed with that list, or the decomposer signs it off per finding and Puck writes the `RISK-REGISTER.md` entry — a reason alone never closes it, and carrying one at lock is an acceptance that needs the same sign-off and entry. Frame-scope closure does not apply here: the actor set and the bar it cites are not signed until this gate. Findings carried here flow forward into the spec's carried section (Stage 3).
