# /brief — Altitude (feature vs product)

Read this file on `--altitude=product` runs, or whenever a feature-altitude run's Stage 0 baseline needs the feature-register lifecycle-tier definitions this section owns.

## Contents

- Altitude — feature vs product
- The product brief has two layers
- Feature-register lifecycle — required structural field
- Evolution — proportional to the change
- Product brief (altitude=product output)

## Altitude — feature vs product

`/brief` is recursive across two altitudes. Both run the same Stage 0 → Intake → Frame → Spec machinery and the same touchpoint structure (cold-start 3 / brownfield-extension 2); the **subject** and the **Stage-1 schema** differ.

| Altitude | Subject | Stage-1 schema | Output | Stage-0 product brief |
|----------|---------|----------------|--------|-----------------------|
| `feature` (default) | a feature | 7-field intake schema | per-feature intake/frame/spec | **loaded as baseline** (or the product-intent pause-and-escalate trigger fires if absent) |
| `product` | the product | 7-field schema + feature register | living product brief at `<project>/docs/intent/<project>.md` | n/a — this run *authors* it |

The product-altitude run's Stage 0 loads canon + the project's own ADRs only; the product brief is the *output* of its Stage 1. Once it exists, every later feature-altitude run loads it as Stage-0 baseline. The product-intent pause-and-escalate trigger is scoped to feature-altitude runs so that this run cannot recurse on it.

## The product brief has two layers

1. **Product-level intent** — the 7 fields at product scope (what the product is *for*, non-goals, success criteria). Stable; changes rarely.
2. **Feature register** — capabilities at mixed lifecycle states. Grows continuously. A new thought defaults to a register entry; it only escalates to a *product-level intent revision* if it shifts the product's fundamental JTBD/scope (that escalation is a pause-and-escalate trigger — product-redefinition is a novel cross-cutting decision).

## Feature-register lifecycle — required structural field

Every register entry carries exactly one tier. Required structural field, not prose convention — it is what the fence operates on. Each tier has a mechanical validator (validatability lens — uncheckable = not a real slot):

| Tier | Means | Validator | Bar |
|------|-------|-----------|-----|
| `idea` | a thought worth not forgetting; unvalidated | a summary line exists (≥1 sentence). Nothing else required. | deliberately near-zero |
| `committed` | idea fleshed out, decided worth pursuing | + provenance pointer to a locked decision / ADR / commit | validated |
| `designed` | ready to implement | + a design artifact (frame / ADR / spec) that exists | implementable |
| `live` | complete | verifiable in current code/canon (file, symbol, ADR) | done |

**`idea` is the scope-anchor trip-wire's resolution surface.** Research/discovery at any altitude reads `idea`-and-up, so "silently anchor only to what-exists-live" stops being structurally possible — this is the product-intent pause-and-escalate trigger's structural complement (the failure mode it exists for: intended-but-unvalidated direction left uncaptured).

**Structural fence (mandatory — do not soften to prose):** *no register tier is a build trigger — not even `designed`.* A tier is a readiness signal; the *only* build authorization is an explicit feature-altitude `/brief` run on that entry. `designed` means "ready," not "approved to implement." This enforces *evaluate-against ≠ act-on-now* and keeps the recursion from knocking over `P-Defer`. Widen the *evaluation* frame, never the *build* trigger.

## Evolution — proportional to the change

The product brief is a living document. How it evolves mirrors `/brief`'s own lightweight-vs-full proportionality:

| Change | Mechanism |
|--------|-----------|
| Add an idea · promote a tier · remove/retire a feature · adjust a feature's scope | **Edit the living brief** by hand |
| Fundamental JTBD / product-scope shift | **`/brief --altitude=product` re-run** — pause-and-escalate territory |

## Product brief (altitude=product output)

```markdown
# Product Brief: <Project>

**Date:** <YYYY-MM-DD>  ·  **Status:** <draft | locked>  ·  **Altitude:** product
> Format note: this is a living document, changed by hand or by re-running `/brief --altitude=product`. Do not restructure ad hoc.

## Product-level intent  (layer 1 — stable)
### JTBD / Non-goals / Success criteria / Hard constraints / Evidence / Consumer / Risk
<the 7 fields, product-scoped>

## Feature register  (layer 2 — grows; each entry has a lifecycle tier)

### Idea
<one summary line per entry — the near-zero-bar capture tier; what research must not forget>

### Committed
<each entry + provenance pointer (locked decision / ADR / commit)>

### Designed
<each entry + design-artifact reference — ready, NOT a build trigger>

### Live
<each entry verifiable in current code/canon>
```
