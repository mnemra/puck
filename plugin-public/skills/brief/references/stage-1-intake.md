# /brief — Stage 1: Intake (the decomposer writes; Cerberus reviews)

Read at Stage 1 entry, with the `expert-consultation` skill loaded. Roles are mapped in the skill's `<roles>` block; the Stage 0 baseline is already loaded.

## 1a. Project Alignment Audit (existing projects only)

When the **project trigger** fires (Stage 0), Stage 1 first reads what the project already holds: an intent doc in the schema below, a Frame doc, ADRs, a spec. State the result in one line at intake-exit; Stage 2's modulation reads the Frame half. Retrofit only what this work touches. ⛔ A missing older artifact blocks nothing: forcing a migration before the work spends a run on something nobody asked for (`P-AgentPrimarySource`: migrate opportunistically).

## Read-back — before any intake text

Before a field is written, Puck puts these to the decomposer and plays the answers back in their words:

1. What job does this do?
2. What kind of software is it: a CLI a user runs, a desktop app, a server, or something else?
3. What is the earliest real run: on what real input, and what can stay off for it?
4. Attended or not?
5. What must stay as it is today?
6. Who could attack it, and who could not?
7. What outside systems does it need, and does each ship an official SDK in the project's language?
8. Which words here carry a promise, such as "persistent", "usable" or "secure", and what does someone observe when each holds? Puck proposes the meanings; they correct each once. A promise word left undefined narrows silently: durable to them, row shape to the spec, and every check passes.

Record the answers verbatim under the doc's `## Read-back`; they feed JTBD, Hard constraints, Risk profile and the draft actor set. ⚠ The answers carry what an option list cannot: a requirement nobody stated surfaces at question 5 or as free text outside the options, and later it costs rework of every text built on the premise. On the Lightweight path, with the decomposer's agreement, questions 1 to 3 and 8 suffice. A new actor found later still returns to the Frame.

- **Question 2.** Actors and boundaries follow the kind of surface, never who owns the project: a CLI and a server have different actors and different issues, and a review that treats them alike chases threats the kind does not have. A page per kind will supply them; none is written yet, so state the kind and draft the actor set as the Frame stage does today.
- **Question 7.** Where no official SDK exists, name the cost and the alternatives here. The failure is a route sized only after it is chosen: one such route took over half of a project's recent tokens.

## 1b. Intake capture

The decomposer writes; Cerberus runs the review pass. Capture the seven locked fields:

| # | Field | Review-pass validator |
|---|-------|-----------------------|
| 1 | **JTBD** | Phrased as a need-to-do, not a solution. ("Users can't find X" ✓ / "Add a search bar" ✗) |
| 2 | **Non-goals** | Enumerated, not implied. Each a concrete *not-this*. |
| 3 | **Success criteria** | Each has an observable outcome a downstream test or check could verify. |
| 4 | **Hard constraints** | Listed, not implied. Locked tech choices, integration boundaries, real deadlines. |
| 5 | **Evidence** | Cites a concrete anchor (observation / incident / friction-log / upstream artifact / triage outcome), or a concrete user or agent walking the workflow end-to-end. A hunch may be flagged `exploratory: hunch-stage`; it then falls under the firmness rule. |
| 6 | **Consumer of resulting work** | Names the downstream consumer: other agents (`P-AgentPrimarySource` default), external user, decomposer alone, or mixed. Affects Stage 2 framing. |
| 7 | **Risk profile** | Optional at intake, **required at Frame**. If "may touch trust boundary" is checked here, Stage 1c records it as a required Stage-2 constraint; the Warden security-mode review fires at **Frame**, where the mechanism is known. |

**Firmness.** No `firmness` field: the author's prose declares it inline. The intake-exit gate requires **all-firm**; exploratory items become firm or are deferred to a separate task or out of scope. The lock is not partial.

**Frontmatter.** `spec_type` (required; `{code, architecture, research}`) names what the run produces. `frame_relevant` gates Stage 2: forced `true` for `code` and `architecture`, default `false` for `research`.

## 1c. Review pass + iteration

Cerberus reviews each draft: schema completeness + principle/value-conflict detection against the Stage 0 baseline. Findings resolve (intake edits) or dismiss (decomposer records why) — except a security-tagged finding, which closes only by a fix or by the decomposer's per-finding sign-off with a `RISK-REGISTER.md` entry that Puck obtains and writes. Re-dispatch Cerberus. Iterate until a round produces zero new blocker/high flags and the all-firm gate is satisfiable; the stopping rule, its pause triggers and its 3-round pick are the `expert-consultation` skill's.

## Consultation-during (Mode A)

Orthogonal to 1b–1c, not a gate step. When a question touches a domain Puck shouldn't decide alone, invoke the `expert-consultation` skill's **Mode A**:

- "How should this feel to use?" → Pixel (UX)
- "Can we even do this?" → Forge (backend) / Rune (frontend) feasibility
- "What's the established pattern for this?" → Sage (research)
- "Is this criterion observable / testable from outside?" → Glitch (testability)
- Auth / PII / network surface / multi-tenancy in scope → Warden (security mode), discovery-stage lens: Warden loads the `security-implications-checklist` skill; its "Items for Architecture Threat Modeling" appendix feeds Stage 2, and Puck copies its deployment, draft actor set and asset impacts into the intake doc's `## Security implications (draft scope)` before intake-exit, so the reasons survive the lock

Record each in the intake doc's **Consultations** section.

## 1d. Intake-exit gate — **human touchpoint 1**

Decomposer confirms validated intent, all firm. On confirm, write the intake doc to `<project>/docs/intent/<feature-slug>.md`, so intent travels with the code it scopes; the task record points to it.

**The slug is minted here, and its grammar is checked before the file is written.** `<feature-slug>` is kebab-case — `printf '%s' '<slug>' | grep -Eqx '[a-z0-9]+(-[a-z0-9]+)*'` exits 0; anything else is re-minted before the doc, the Frame doc, every spec and every `brief/<slug>/…` tag inherit it. The grammar is what lets a part spec's `--<part>` suffix split from the slug unambiguously.

**Puck infers `spec_type` from the consumer and the success-criteria shape, and `frame_relevant` from `spec_type`, and states both in one line at this gate;** they correct a wrong one in a word. Ambiguous between `code` and anything else → `code`, the stricter route. `spec_type` is never `research` when the read-back names an attacker, auth, PII, a network surface or an outside system: that inference would skip the Frame and its threat model. These are not questions: `frame_relevant` is forced for most runs, and asking them to confirm a forced value spends their attention on nothing.

**Lock (intake-exit).** On confirm, Puck locks the intake doc per the skill's `<pipeline>`, stage `intent`. Not confirmed → no lock, halt `gate-not-confirmed`. `frame_relevant=false` skips Stage 2.

## Lightweight path

When intent is small and principles cover it cleanly, the seven fields are answerable in a short conversational loop and Stage 2's walk surfaces no novel or escalation-triggering edge. Collapse is a judgment call Puck states to the decomposer. The all-firm gate, the Stage 0 baseline load and the walk itself still run: a skipped walk would make the single entry lossy, not light.
