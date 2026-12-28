# Threat-model output template

Read when Warden is writing the threat-model output doc — not on every threat-modeling load.

```markdown
## Threat Model (Warden, architecture stage)

**Trigger surfaces detected:** <list>
**Architecture session:** <path to the Frame doc>
**DFD reviewed:** <yes / no — if no, blocker, request DFD>

### Deployment and actor set

**Deployment:** <where it runs, who operates it, who uses it — the actual deployment>

| Actor ID | Actor | In / out of scope | Reason (grounded in the deployment) | Layers retired (out of scope only: P-SecurityLayered layers, or none) |
|----------|-------|-------------------|-------------------------------------|-----------------------------------------------------------------------|

### Bar

**Above the bar:** <explicit list of likelihood/impact cells, e.g. high/high, high/medium, medium/high>. Every other cell is below.

### Floor check (provisional floor — membership ruled, wording unsigned)

One line per item, never a blanket pass; `not met` is a blocker:

- FL-1 Secrets at rest: <met | not met | not applicable — reason>
- FL-2 Once read: <…>
- FL-3 Redaction and failure: <…>
- FL-4 Secret detection: <…>
- FL-5 Store isolation: <…>

### Trust Boundaries

| Boundary | Elements (Side A) | Elements (Side B) | Trust direction | Crossing flows |
|----------|-------------------|-------------------|-----------------|----------------|

### Threats by DFD Element

| Element ID | Element type | STRIDE | Threat | Actor (in scope) | Likelihood/impact | Above bar? | Status | Control class (if mitigated) | Register id (above-bar accepted or deferred) or KG id (below bar) — must resolve, else blocker |
|------------|--------------|--------|--------|------------------|-------------------|------------|--------|------------------------------|---------------------------------------------------------------------------------------------|

### Proposed Control-Class ADRs

For each control class with one or more mitigations:

#### <Control class name>

- **Threats addressed:** <list of element-ID + STRIDE pairs>
- **In-scope actors stopped:** <ACTOR-N list — a control naming none is not proposed>
- **Proposed control:** <description of the control(s)>
- **Type:** Project ADR
- **Suggested title:** <ADR title>

### Known gaps (below the bar)

One line per below-bar threat; the decomposer signs the list as one item at Frame exit:

- `KG-N — <element id> <STRIDE> — <threat> — <ACTOR-N> — <likelihood/impact> — <one-line reason>`

### Proposed acceptances and deferrals (above the bar, this session)

For each above-bar risk Warden proposes to accept or defer — the decomposer signs off, Puck writes the register entry, and only then does the row above carry its id:

- **<proposed: accepted | deferred>:** <threat description>. Actor: <ACTOR-N>. Rating: <likelihood/impact>. Rationale: <one line>. Trigger (deferred): <event or parked cadence>. Register id once written: R-NNNN.

### Findings

(The Findings contract of the `expert-consultation` skill — review-mode-style flags on the architecture doc itself: missing context, ambiguous trust assumptions, undefined components, contradictions, etc.)

| Severity | Statement | Location in doc | Proposed clarification |
|----------|-----------|-----------------|------------------------|

### Domain Questions

(Per the Findings vs Questions guardrail in the `expert-consultation` skill.)

| Domain area | Question | What I can't see from the architecture |
|-------------|----------|------------------------------------------|

Maximum 5 questions. If 0, output "no high-relevance questions for this threat model." Don't pad with generic security-best-practice prompts.
```
