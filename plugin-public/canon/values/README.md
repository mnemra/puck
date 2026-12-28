# Architecture Values

> Living doc. Source for the principles in `architecture-principles.md`.
> Captures the workspace's standing architecture values, evolved over time.

## How to use this doc

These are the beliefs that shape architecture decisions in this workspace. Two audiences read them:

- **The decomposer** consults before opening a `/brief` Frame stage (Stage 2), framing a `/brief` intake (Stage 1), drafting an Architecture Decision Record (ADR), or weighing in on a design proposal.
- **The agentic team** consults during dispatch — when ranking options for a spec, drafting a finding, choosing an implementation seam, or proposing tradeoffs back.

Both audiences use the doc in-the-moment. It's written to be readable without external context: no specific decision records cited, no working-session shorthand, no memory-doc paths. If a value is invoked, the prose here is what carries the meaning.

When values trade off, name the axis. When a value pulls against a workspace `<guardrails>` rule, guardrails win — they're hard operational rules (credential handling, destructive git ops, force-push-to-main, external publishing approval), not preferences.

## Structure

The values are split into **core** (weighed in every architecture decision, equal weight, no rank order) and **supporting** (apply when work intersects, or describe the method by which decisions get made). Within core, one group describes what the *system* must be — each names a distinct unit goal architecture must satisfy: Security at the trust boundary, Simplicity at the design-time mechanism layer, Quality at the execution standard, Observability at the runtime evidence layer, Maintainability at the change-time isolation layer, and Consistency at the cross-instance learning surface. The rest describe how the *decision-making process and the human-agent composition* must operate.

## Core values

### System-property core — the qualities the system must always exhibit

These are quality attributes (non-functional requirements). They apply to every project regardless of feature scope.

### Meta core — the qualities the decision-making process must always exhibit

These values operate on the integrity of artifacts, the structure of the work, and the composition of the team that does it — not on the system itself. They're the guardrails on how the system gets shaped.

## Supporting values

These shape *how* the work happens — method values — or apply when the work intersects their domain.

## How values compose

Every architecture decision passes through all of the core values. None of them rank above the others by default. When two trade off — security vs. simplicity, observability vs. simplicity, observability vs. security — surface the conflict explicitly. Don't silently pick a winner; name the axis being weighed (security, quality, cost, time, migration burden) and present both options with their tradeoffs visible.

Supporting values shape the *how* of executing on core, or apply when the decision intersects their domain. Migration cost is a method lens on decisions that touch existing systems; reversibility is a method lens on commit-time decisions; dogfooding is a method lens on tools we ship.

### Conflict resolution

| When | Rule |
|------|------|
| Two **core** values trade off | Name the axis. Present both options with tradeoffs visible. Never resolve a tie silently: the statement in `PREAMBLE.md` says when to lock one and when to raise it. |
| **Core** vs **supporting** | Core dominates by default. Supporting shapes *how* core gets executed, or applies when the decision intersects its domain. |
| Two **supporting** values trade off | Contextual. Surface the axis when proposing tradeoffs. |
| A **principle** appears to conflict with a workspace **guardrail** | Guardrails win. They're operational hard rules — credential handling, destructive git ops, force-push-to-main, external publishing approval — not preferences. Principles guide decisions; guardrails forbid actions. |

