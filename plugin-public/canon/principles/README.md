# Architecture Principles

> Living doc. Operationalizes the values in `architecture-values.md`.
> Captures the workspace's standing architecture principles, evolved over time.

## How to use this doc

Values describe what we believe matters; principles describe how we act on it. Two audiences read this doc:

- **The decomposer** consults during ADR drafting (every Decision section traces to one or more principles), `/brief` Stage 2 (Frame) option-generation (principles are the tiebreakers under the locked quality-attribute anchor), and `/brief` Stage 1 (Intake) requirement-shaping (principles surface as RFC 2119 SHALL/SHOULD form when they cross into observable behavior).
- **The agentic team** consults during dispatch — reviewers cite principles when grounding findings; implementers check proposed mechanisms against them; researchers shape recommendations to align.

Principles are named, not numbered. Insert order is not load-bearing; reorders and additions don't renumber surrounding rules. Each principle below carries a short label (`P-Defer`, `P-PerRepoFirst`, etc.) that other documents can reference.

When a principle conflicts with a workspace `<guardrails>` rule, guardrails win. Principles guide decisions; guardrails forbid actions.

## Principles

