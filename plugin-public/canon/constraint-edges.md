# Constraint Edges

> Living doc. Declares relationships between architecture values (`architecture-values.md`), principles (`architecture-principles.md`), and workspace ADRs (`G-*`) in the workspace constraint graph.

## How to use this doc

Three audiences read these edges:

- **The decomposer** consults during `/brief` Stage 2 (Frame) — the graph walk traverses these edges to surface constraints that bear on a proposed decision.
- **The agentic team** consults at every review pass — finding identity often resolves to "X conflicts with Y per this edge"; recommendations cite the edge that grounds them.
- **Future maintainers** consult when extending a principle, adding an ADR, or adopting a new value — the existing edges show where the new artifact fits structurally.

Nodes remain primary in their existing locations (values doc, principles doc, ADR records). This file is the **edges view** over those primaries, following the source-of-truth pattern of the agent-first workflow ADR (G-0013; was G-0028 pre-2026-06-22 reset). Markdown table is the format for now; promotion to a more structured representation (graphdb, query language) defers to friction-driven need.

## Edge types

Per G-0013 (agent-first workflow; was G-0028):

| Type | Meaning |
|------|---------|
| **specializes** | Source is a specific case of target. (e.g., a principle specializes a value; an ADR specializes a principle.) Most common edge. |
| **depends-on** | Source presupposes target. Removing the target breaks the source's mechanism. |
| **conflicts-with** | Source and target can't both hold without negotiation. Surfaces at review-pass intersection points. Resolution: name the axis, present both, decomposer decides. |
| **refines** | Source tightens target. Same domain, narrower scope. Often appears when an ADR refines a principle's "How it shows up" with concrete mechanism. |

Traversal rule (per G-0013): most-specific applies when no conflict (per-task > project ADR > workspace ADR > principle). Conflicts escalate at intersection points.

## Specializes

### Principle → Value (from each principle's "Anchors" header)

| Source | Target | Rationale |
|--------|--------|-----------|
| P-Defer | V-Simplicity | "Defer mechanism until evidence forces the choice" is a specific case of "smallest mechanism that solves the problem." |
| P-Defer | V-Reversibility | Deferred mechanisms preserve optionality — the mitigation path includes "don't adopt yet." |
| P-PerRepoFirst | V-Simplicity | Per-repo-first avoids the workspace artifact every reader has to reason about. |
| P-PerRepoFirst | V-MigrationCost | Premature extraction inflates migration cost; per-repo-first defers extraction until reuse is observed. |
| P-LockContract | V-Simplicity | Contract locking lets implementations vary without rippling through callers — the smallest stable interface. |
| P-LockContract | V-MigrationCost | Stable contracts let implementations migrate without coordinating consumers. |
| P-LockContract | V-Consistency | Trait-based contract locking is idiomatic Rust; the same shape across implementations is what makes it recognisable. ⚠ Re-pointed 2026-09-04 — this edge named V-RustEcosystem, reclassified that day to the principle `P-RustDefault`. |
| P-StackDiscipline | V-Simplicity | Each additional ecosystem is another advisory feed, lockfile semantics and upgrade cadence to track — fewer moving parts. ⛔ REPLACES an edge to V-RustEcosystem annotated "direct operationalization", removed 2026-09-04. That annotation was the tell: a principle whose anchor restates it in imperative form is circular, and V-RustEcosystem was reclassified to the principle `P-RustDefault` on that basis. |
| P-SecurityLayered | V-Security | Direct operationalization — security composes by layer. |
| P-InstrumentBefore | V-Observability | Direct operationalization — instrumentation ships before first user-touch. |
| P-Worktrees | V-Reversibility | Worktrees keep main stable; failed work is discardable. |
| P-Worktrees | V-Decomposition | Worktrees enable parallel dispatch; the dispatch model decomposes work across agents. |
| P-MainProtected | V-Reversibility | PR + CI gate preserves the mitigation surface. |
| P-MainProtected | V-Quality | The gate exists to enforce quality before main. |
| P-ShiftLeft | V-Reversibility | Catching at intent-time is cheaper than catching at merge-time. |
| P-ShiftLeft | V-Decomposition | The decomposer's eye is the structural-intent check that automated gates can't make. |
| P-TDDPairs | V-Quality | Assertions reviewed against the spec, and edge tests written from a test plan against the built artifact, catch impl-vs-spec drift that tests graded only by their own author miss. |
| P-TDDPairs | V-Decomposition | Testing decomposes into implementer red/green unit tests, an independent review of their assertions, and edge tests a separate author writes from a test plan after the build. |
| P-TDDPairs | V-Consistency | One edge-test language across every repository — Python for a binary or a server, TypeScript for a browser UI — is one harness to learn and run, whatever the product is written in. |
| P-IterateToZero | V-Quality | Convergent fix loops with stable identity drive defect counts to zero. |
| P-IterateToZero | V-Reversibility | The lead's pick at 3 rounds is itself a reversal trigger — cut or redesign rather than grind. |
| P-HeterogeneousReviewers | V-Honesty | Multiple distinct lenses surface different findings — single-lens reviews launder blind spots. |
| P-HeterogeneousReviewers | V-Quality | Distinct lenses catch defects each lens alone would miss. |
| P-PreserveDecisionSpace | V-Honesty | Erasing rejected alternatives makes future decisions blind — a form of dishonesty about the decision space. |
| P-PreserveDecisionSpace | V-Decomposition | Decomposition relies on the option space being visible at framing time. |
| P-WriteTimeAudience | V-Honesty | Genericizing repo artifacts at write-time prevents publish-leak; preserving attribution on workspace-private prevents pattern-signal loss. |
| P-WriteTimeAudience | V-Consistency | "A single standard policy is best" (maintainer, 2026-07-20). Its stated reason — a two-standard regime accumulates debt payable all at once at the visibility flip — is "divergence carries the burden of proof." |
| P-WriteTimeAudience | V-Dogfooding | The dual durability profile is what makes workspace artifacts useful as forcing function. |
| P-TrustThenRetro | V-DualAudience | The principle is *about* the composition — direction set up-front, team executes within direction. |
| P-TrustThenRetro | V-Quality | Concentrating review on outcomes (not per-flag) is what makes the workflow sustainable. |
| P-TrustThenRetro | V-Composition | Direct operationalization — protocol mechanism for the Composition value (paired with P-CompositionBridge's substrate mechanism). |
| P-CompositionBridge | V-Composition | Direct operationalization — substrate mechanism for the Composition value (paired with P-TrustThenRetro's protocol mechanism). Artifact-as-bridge: the asymmetry closes at the artifact layer, not at runtime. |
| P-CompositionBridge | V-Dogfooding | The two-durability-profile discipline (workspace-private vs publish-ready artifacts) is what makes the substrate work as forcing function. |
| P-MinBlastRadius | V-Maintainability | Direct operationalization — minimum-blast-radius fix is the value's stated unit goal. |
| P-MinBlastRadius | V-Consistency | MB3's own anti-example argues a READER cost ("every reader must now check whether the two verbs hide a semantic difference"), which is this value's unit goal rather than Maintainability's ripple goal. Second anchor — MB3 buys both. |
| P-MinBlastRadius | V-Reversibility | Bounded change cost preserves the mitigation surface — small changes are easier to revert. |
| P-IncrementalSlicing | V-Decomposition | Operationalizes the value's own scope-bound clause — "let greenfield scope emerge as vertical slices rather than a single exhaustive upfront layering" (`architecture-values.md:101`). |
| P-IncrementalSlicing | V-Maintainability | Small continuously-landing slices make refactoring routine; change-time isolation is maintained by cadence, not by events. |
| P-IncrementalSlicing | V-Quality | Each increment is working and validated when it lands; progress is demonstrated behavior, not per-layer green. |
| P-AgentPrimarySource | V-Consistency | A stable ID plus a human name, and the namespace-collision check, are consistency-of-addressing rules. |
| P-StackDiscipline | V-Consistency | One ecosystem across projects is one thing to learn: knowing the stack gets you into any repo. ⚠ Second anchor — kept. (The former first anchor, V-RustEcosystem, became the principle `P-RustDefault` on 2026-09-04; this edge is unaffected.) The principle's written rationale emphasises toolchain and provisioning cost, not learning surface; the maintainer ruled the learning-surface reading sound anyway (2026-08-16), on the grounds that an edge claims the principle SERVES the value, not that its text names it. |
| V-Consistency | V-Simplicity | ⚠ A FLAG FOR WEIGHING, NOT A CLAIM OF INCOMPATIBILITY — something can be both simple and consistent, and the goal is both as good as they can be. The tension is real in the means: making something more complicated to be consistent, or making something inconsistent to be simpler. Flag where that trade will cause issues; do not resolve it by rule. (Maintainer, 2026-08-16.) |
| P-AgentPrimarySource | V-Decomposition | Source artifacts are for agents; human views derivative — preserves decomposer's role as direction-setter. (Dissolved from G-0027 in the 2026-06-11 fold; the prior G-0027 → Decomposition specializes edge re-expresses here.) |
| P-AgentPrimarySource | V-DualAudience | Explicit dual-audience model with agents as primary consumer. (Dissolved from G-0027 in the 2026-06-11 fold; the prior G-0027 → Dual-audience specializes edge re-expresses here.) |
| P-LeadOrchestration | V-Composition | The lead owns work direction (control converges) while teammates exchange information peer-to-peer — the team-topology operationalization of Composition. (Elevated from G-0032 in the 2026-06-22 reset.) |
| P-TrustworthySignal | V-Observability | Operationalizes the Observability value's faithful-instrument clause (`architecture-values.md:59`) for the verification signal specifically (CI gate, test suite, coverage/lint, runner) — the fidelity-axis sibling to P-InstrumentBefore's timing/backfillable axis. |
| P-TrustworthySignal | V-Quality | A flaky gate is a quality defect in the verification apparatus — a nondeterministic signal on the gated merge line undermines the quality the gate exists to enforce. |
| P-TestableByDesign | V-Quality | Design-time injection seams let the test drive the real path cheaply and deterministically — the design-side complement to P-TDDPairs' test-authorship discipline and P-TrustworthySignal's no-flaky-infrastructure discipline. |
| P-TestableByDesign | V-Maintainability | The injection seam is usually the same structural lever as P-MinBlastRadius' change-isolation seam — a dependency injected behind a stable contract bounds change reach and enables the swap. |
| P-GuaranteeByMechanism | V-Quality | Enforcing a guarantee with a loud-failing mechanism (test, schema, type-token, hash, lint, hook) rather than a convention is what makes the quality guarantee actually hold — a violation fails visibly instead of silently no-opping. |
| P-GuaranteeByMechanism | V-Observability | The mechanism *fails loudly* — a guarantee's breach is observable rather than a silent no-op. The parent of DF1 (deferral firing), TS2 (coverage-scope reconciliation), and MB1's consolidation clause; see the parent walk-note below. |
| P-VerifyInheritedState | V-Honesty | Re-verifying an inherited claim against its source before acting preserves the known-vs-asserted distinction; a producer's assertion is not evidence, regardless of who produced it. |
| P-VerifyInheritedState | V-Reversibility | Verifying before acting on an inherited claim keeps a mitigation path open where acting on a false claim would foreclose one. |
| P-LeastAuthority | V-Security | Direct operationalization — a component/agent/credential holds the minimum standing authority its role requires; the authority-axis analogue of P-MinBlastRadius' change-isolation. |
| P-CheckCoversTheClaim | V-Honesty | Drawing a conclusion no wider than the check covered keeps the measured separated from the inferred (`architecture-values.md:81`); an over-read is an inference wearing the clothes of a measurement. |
| P-CheckCoversTheClaim | V-Observability | The faithful-instrument clause (`architecture-values.md:61`) on the **scope** axis rather than the fidelity axis — an instrument reporting truthfully about a narrower domain than the reader has in mind yields a result that cannot be produced, delivered as pass or fail rather than as inconclusive. |

### ADR → Principle or Value (workspace ADRs, obvious specializes)

| Source | Target | Rationale |
|--------|--------|-----------|
| G-0001 (ADR two-tier system) | P-PreserveDecisionSpace | Two-tier (G-workspace / P-project) ADRs preserve decision lineage across scope levels. (Was G-0003 pre-2026-06-22 reset.) |
| G-0002 (Justfile as CI contract) | P-LockContract | Justfile is the single contract; runner (hosted/self-hosted/local) is swappable. (Was G-0006.) |
| G-0003 (merge governance) | P-ShiftLeft | The governing artifact carries the maintainer's review; the merge verifies the marker, not the PR — review shifted left. (Consolidates the former G-0013 label vocabulary + G-0024 authorization, both of which specialized P-ShiftLeft.) |
| G-0004 (review-finding identity and persistence) | P-IterateToZero | Content-anchored finding identity is what makes iterate-to-zero converge across rounds. (Was G-0014.) |
| G-0005 (devcontainer per-repo upstream base) | P-PerRepoFirst | Per-repo devcontainer with shared upstream — extraction only at the base layer. (Was G-0015.) |
| G-0006 (layered secret detection) | P-SecurityLayered | Direct operationalization of the runtime layer. (Was G-0016.) |
| G-0007 (feature flags FlagProvider trait) | P-LockContract | Trait in front of feature-flag backend lets backend swap without touching call sites. (Was G-0017.) |
| G-0008 (PR-merge apparatus) | P-Worktrees | Concrete worktree merge lifecycle incl. failure recovery (the former G-0018 layer). Multi-anchor node — see also the Reversibility and P-MainProtected edges below. |
| G-0008 (PR-merge apparatus) | V-Reversibility | Tag-race serialization — no lost work under concurrent tag operations (the former G-0019 layer). |
| G-0008 (PR-merge apparatus) | P-MainProtected | Single-merge-at-a-time merge queue is the merge gate (the former G-0023 layer). |
| G-0009 (Rust release apparatus) | P-StackDiscipline | Stack-aligned release tooling — release-plz (the former G-0020 layer). |
| G-0009 (Rust release apparatus) | V-Honesty | Monotonic non-decreasing version policy — versions don't lie about progression (the former G-0021 layer). |
| G-0010 (embargo flow architecture) | V-Security | Embargo flow protects pre-disclosure work. (Was G-0022; kept standalone in the reset — a security flow, not Rust-specific.) |
| G-0011 (internal IPC typed binary encoding) | P-LockContract | Typed schema is the locked contract. (Was G-0025.) |
| G-0012 (project dev-docs tooling) | V-DualAudience | Dev docs serve both decomposer and agents reading docs cold. (Was G-0026.) |
| G-0013 (agent-first workflow shape) | V-Composition | Workflow shape blends human and agent strengths; applies structure where drift occurs. (Was G-0028.) |
| G-0013 (agent-first workflow shape) | V-Decomposition | `/brief` Stage 1 + Stage 3 (intake-exit + spec-exit gates) preserve decomposer's structural role. |
| G-0014 (publish-time human render) | V-DualAudience | The publish-time render pass is the mechanism serving the value's third audience (outside humans on a rendered docs site) while source self-containment stays with the in-workspace audience — the value's publish-boundary clause names it directly. |
| G-0015 (relational substrate default) | P-LockContract | The engine-agnostic `Storage` seam is the locked intrinsic contract; the engine (Postgres/SQLite) varies behind it. (Was G-0030; also specializes P-Defer for the deferred second adapter.) |
| G-0016 (unattended GitHub credential) | P-SecurityLayered | Scoped, short-lived, revocable app-installation tokens replace an account-wide key — the smallest-blast-radius credential discipline applied at the automation trust boundary. |
| G-0016 (unattended GitHub credential) | P-LeastAuthority | Scoped, short-lived, revocable app-installation tokens are the smallest-authority credential the automation loop can run on — least authority applied at the automation trust boundary. G-0016's first specialization on the authority axis (a multi-anchor node; it also specializes P-SecurityLayered on the layer axis). |
| Knowledge-extraction capture loop (project-23 P-0001..P-0004) | P-CompositionBridge | Encodes session-level pattern signal into durable artifacts loadable in future sessions. (Was the G-0007..G-0012 workspace series — relocated to project-23 P-ADRs and demoted into the skill in the 2026-06-11 fold; Composition reachable transitively via P-CompositionBridge.) |

> **Elevated / dissolved in the 2026-06-22 reset (no longer ADR→node edges):** the former *G-0001 (testing philosophy)* folded into **P-TDDPairs** (its coverage standard + pyramid is now a section of that principle, where 90% coverage is a diagnostic rather than a floor — see the Principle→Value table); the former *G-0033 (artifact durability tiers)* folded into **P-CompositionBridge** (durability-tier rule); the former *G-0032 (orchestration model)* became **P-LeadOrchestration**; the former *G-0004 (XML agent profiles)* dissolved into a skill (skills are not nodes, scope-rule 2).

## Depends-on

| Source | Target | Rationale |
|--------|--------|-----------|
| P-IterateToZero | P-HeterogeneousReviewers | Stable finding identity requires distinct reviewer lenses; same model on same prompt produces identity collapse. |
| P-TDDPairs | P-HeterogeneousReviewers | The pairing *is* a heterogeneous pair (implementer + independent assertion reviewer, and a separate edge-test author); one agent authoring and grading produces contamination. |
| P-Worktrees | P-MainProtected | Worktrees solve the main-stability problem that main protection enforces. The dependency runs one way: main protection needs worktrees, but worktrees earn their place without it — on a repo with no remote they are what makes concurrent sessions and harness-enforced isolation possible at all. |
| P-ShiftLeft | P-PreserveDecisionSpace | The decomposer's intent check operates on the full option space; erased alternatives produce a blind gate. |
| G-0013 (agent-first workflow) | P-AgentPrimarySource (the dissolved G-0027) | G-0013 names this dependency in its prose — workflow that produces agent-primary artifacts presupposes the artifacts-are-agent-primary stance. (Was G-0028 → G-0027, re-expressed to P-AgentPrimarySource in the 2026-06-11 fold, renumbered in the 2026-06-22 reset.) |
| G-0008 (PR-merge apparatus) | G-0002 (Justfile as CI contract) | The merge queue runs the Justfile recipe; without the contract, the queue has no canonical gate. (Was G-0023 → G-0006.) |
| G-0003 (merge governance) | G-0016 (unattended GitHub credential) | G-0003's unattended push→PR→merge loop presupposes a sleep-surviving, no-human-present credential; G-0016's own prose names itself the missing piece that lets the loop actually run. |
| G-0004 (review-finding identity) | P-TDDPairs | Finding identity assumes the test gates fire on changes; without the gates, the identity has nothing to anchor against. (Was G-0014 → G-0001; the testing standard elevated into P-TDDPairs in the 2026-06-22 reset, so this cross-ADR dependency is now an ADR→principle dependency.) |
| G-0007 (feature flags FlagProvider trait) | P-LockContract | The trait is the lock; the principle is the rationale. (Was G-0017.) |
| Knowledge-extraction capture loop (project-23 P-0001/P-0003/P-0004) | project-23 P-0002 (capture schema) | The loop builds on a shared schema; the capture schema is the load-bearing root. (Was G-0007..G-0012 → G-0008; both re-expressed to their project-23 P-ADR homes in the 2026-06-11 fold.) |
| Composition (value) | Decomposition (value) | Per `architecture-values.md:87`: "Decomposition tells you what to build; Composition is how the team that builds it stays coherent." Composition presupposes decomposition has happened. |

## Refines

| Source | Target | Rationale |
|--------|--------|-----------|
| G-0013 (agent-first workflow) | V-Decomposition | The mandatory Stage 0 baseline-load tightens the value's "scope known before the first dispatch" claim into a concrete workflow step. Same domain, narrower mechanism. (Was G-0028.) |
| G-0004 (review-finding identity) | P-IterateToZero | Concrete identity tuple definition narrows what counts as "same finding across rounds." (Was G-0014.) |
| G-0013 (agent-first workflow) | P-TrustThenRetro | The workflow shape *is* the structural implementation of trust-then-retro — same principle, narrower mechanism. |
| G-0010 (embargo flow) | P-SecurityLayered | Embargo flow refines the design-time layer with disclosure-window mechanics. (Was G-0022.) |
| G-0002 (Justfile as CI contract) | P-StackDiscipline | Justfile choice over alternatives like Make or scripts — refines stack-discipline at the build-tooling layer. (Was G-0006.) |
| G-0013 (agent-first workflow) | P-LockContract | The designed-tier/committed-tier amendment is the workflow mechanism that implements "the spec is a locked contract; the plan varies behind it." The principle owns the *why*; G-0013 owns the workflow stage that produces the locked spec. |

> The former *G-0024 → G-0013* refine (Stage-6 label authorization tightening the label vocabulary) is gone as an edge: both layers now live inside the consolidated **G-0003 (merge governance)**, so that refinement is internal to one ADR, not a cross-node edge.

## Conflicts-with

Per `architecture-values.md` conflict-resolution table, two-core trade-offs surface the axis and are never resolved silently. The pairs below are *known tension points* — not blockers, but escalation surfaces for the review pass.

| A | B | Tension axis | Resolution posture |
|---|---|--------------|---------------------|
| Security | V-Simplicity | "Each layer is load-bearing" vs "smallest mechanism" | Name the axis; default-to-Security per "default-on, never opt-in." |
| Observability | V-Simplicity | Instrumentation cost vs minimum mechanism | Name the axis; default-to-Observability for production surfaces. |
| Observability | V-Security | Logs leak secrets if untreated | P-SecurityLayered's runtime layer handles via redaction discipline. |
| Quality | Cost (situational, not a core value but a weighting axis) | Quality outranks cost as default | Surface the cost override explicitly — "doing this at quality cost X because Y." |
| Simplicity | V-MigrationCost | A clever simpler abstraction may be harder to migrate to/away from | Per-repo first per P-PerRepoFirst; defer the migration cost by deferring the abstraction. |
| Honesty | V-Dogfooding | Workspace-private attribution preserves pattern signal; repo artifacts get genericized | P-WriteTimeAudience resolves — two durability profiles, two disciplines. |
| P-Defer | P-InstrumentBefore | "Don't add until evidence forces" tension with "ship instrumented before launch" | P-InstrumentBefore wins for production surfaces — observability is the evidence-gathering mechanism that makes deferral safe elsewhere. |
| P-LockContract | P-PreserveDecisionSpace | *When to lock.* "Lock the contract early" pulls toward early commitment; "preserve the decision space / keep options open" pulls toward deferring it. | Surface the axis; never resolve it silently (scope-rule 3). The discriminator: lock what is *intrinsic to the artifact's identity* — an intrinsic invariant locks at the stage it is defined, even if not exposed until later — and preserve the space on what is a *separable future option*. A lock is scoped to the assumptions it was made against; when a later change falsifies that world, the contract is re-derived against the new world, not honored as if the world had not moved. |
| P-AgentPrimarySource | P-ShiftLeft | *Form optimized for the primary (agent) consumer* vs *the form the accountable human gates most reliably*. Deterministic view-generation guarantees the human's view matches the source byte-wise; it does not guarantee the human catches in catalog form what they would catch in narrative. | Surface; never resolve it silently. The workspace reads the agent-primary form directly at the Frame/spec gates; G-0014's publish-render is the analogous mitigation at the publish boundary. (Added 2026-07-04, canon governance review — the D2 calibration's AC-AP-1.) |
| P-TDDPairs | P-StackDiscipline | *One test language across every repository* vs *no foreign ecosystem in a repository unless no in-stack path exists*: Python edge tests bring a runtime into a repository that may have none, and both sides cite V-Consistency. | Ruled for the edge layer (maintainer, 2026-11-18, *"consistent across all repos python for black box testing"*; confirmed for P-StackDiscipline at P-TDDPairs' approval, `#4831` activity 12324): the test language wins, so Python edge tests run through uv are an adoption already granted and S1's in-stack statement is not owed per change. Any other Python stays under S1. |

> **Performance — a situational weighting axis alongside cost, not a core value.** Like cost (the `Quality | Cost` row above, `:147`), performance is a situational weighting axis rather than a core system-property value: latency, throughput, and resource efficiency weight design choices where a surface bears them, surfaced explicitly when they override a core value rather than carried as a default lean. A performance-*budget* principle is deferred with a fireable trip-wire — it fires when the first latency-bearing surface adopts a stated budget (mnemra retrieval latency, a web app's page load, a desktop editor's responsiveness), at which point the budget and its measurement land in that project's P-ADR. Naming the axis now closes the reads-as-omission gap: the canon named cost as a deliberate non-value weighting axis but left performance unnamed, and that absence was an omission, not a deliberate scoping-out (OQ-6, axis-2 walk).

## Notes on this initial walk

- **Coverage:** 9 core values + 8 supporting values + 26 named principles + 16 live G-ADRs (⚠ **the principle and value figures are DERIVED, not maintained — re-run `grep -c "^### P-" architecture-principles.md` and `grep -c "^#### " architecture-values.md` rather than trusting this sentence**; both were re-derived at the 2026-07-29 landing and agreed with it. A count restated in prose is a hand-maintained figure, which is P-CheckCoversTheClaim's own subject, so this note carries the command instead of asking to be remembered.) (post-2026-06-22 reset; principles 18→19 with P-LeadOrchestration, then 19→20 with P-TrustworthySignal, then 20→21 with P-TestableByDesign, then 21→24 with the axis-2 landing's P-GuaranteeByMechanism / P-VerifyInheritedState / P-LeastAuthority, then 24→25 with P-IncrementalSlicing, then 25→26 with P-CheckCoversTheClaim; supporting values 5→8 with the axis-2 landing's Data minimization, Accessibility, and Reliability; live G-ADRs renumbered G-0001..G-0015 at the reset, then +G-0016 unattended-GitHub-credential, accepted 2026-06-27). Edges below are *obvious* per task #940's framing — not exhaustive. Add edges as work surfaces them. (Counts updated in the 2026-06-11 G-ADR fold: principles 17→18 with P-AgentPrimarySource; live G-ADR decisions 29→21 — G-0027 dissolved into a principle, G-0007/0008/0009/0011 relocated to project-23 P-ADRs, G-0002/0005/0010/0012 demoted to skills, G-0030 added. The tombstoned G-files remain on disk as redirects, not counted as live decisions.)
- **Composition value is recent (2026-05-13).** G-0013's specializes-Composition edge (the agent-first workflow; was G-0028) is load-bearing; expect that node to gain edges as the workflow lands.
- **Maintainability value adopted 2026-05-13.** P-MinBlastRadius lands as the operationalizing principle.
- **ADR-to-ADR depends-on edges are sparse.** Most ADRs anchor on a principle/value rather than another ADR. The G-0008 → G-0002 edge (PR-merge apparatus → Justfile CI contract; was G-0023 → G-0006) is the load-bearing cross-ADR dependency; the former G-0014 → G-0001 cross-ADR dependency is now G-0004 → P-TDDPairs (the testing standard elevated into the principle in the 2026-06-22 reset). Others may surface during graph walks.
- **Refines vs specializes** is a continuum — "narrower scope" can read as either. Used `refines` when the source narrows the *mechanism* the target named (vs adding a new case to a class).
- **P-PerRepoFirst ⇄ P-MinBlastRadius — rule-of-three at two scopes.** Both principles invoke a rule-of-three, and they do not collide: P-PerRepoFirst's governs *workspace-crate birth* (cross-repo — create the shared crate when a third repo adopts the shape; rule PR1), P-MinBlastRadius's governs *function/abstraction extraction within a single codebase*. Disambiguation note, not a conflict edge.
- **P-Worktrees ⇄ P-MinBlastRadius — compose at change-isolation.** The two operationalize change isolation at different layers: P-Worktrees at the workflow layer (isolate the work in progress), P-MinBlastRadius at the code layer (bound how far the change reaches). Recorded here for graph-walk visibility (a compose relationship, with no formal edge type for it).
- **P-IncrementalSlicing ⇄ P-MinBlastRadius — per-task blast-radius discipline composes underneath per-increment slice discipline.** The two operationalize change containment at different grains: P-MinBlastRadius bounds how far *one change* reaches; P-IncrementalSlicing bounds what *one increment* delivers. A slice is the unit of shipped capability, and the tasks composing it each observe minimum blast radius — so the disciplines stack rather than compete. Recorded for graph-walk visibility (a compose relationship, with no formal edge type for it), mirroring the P-Worktrees ⇄ P-MinBlastRadius note above. (Added 2026-07-22.)
- **P-TestableByDesign ⇄ P-MinBlastRadius ⇄ P-LockContract — one lever, three ends.** A dependency injected behind a stable contract is usually the *same structural seam* serving three principles at once: the change lands behind it (P-MinBlastRadius), the implementation swaps behind it (P-LockContract), and the test drives through it (P-TestableByDesign). Named in P-TestableByDesign's Why; recorded here for graph-walk visibility (a compose relationship, with no formal edge type for it) so a review finding on any of the three can cite the shared lever.
- **P-GuaranteeByMechanism is the cross-family parent of three existing X-rules.** DF1 (P-Defer), TS2 (P-TrustworthySignal), and MB1's consolidation clause (P-MinBlastRadius) each specialize P-GuaranteeByMechanism — the general "enforce a guarantee with a loud-failing mechanism, not a convention" discipline — on their respective surfaces (deferral firing, coverage-scope reconciliation, deduplication). X-rules are not constraint-graph nodes (they live inside their parent principles, scope-rule 2), so this cross-family parent relationship is recorded here as a walk-note rather than as edge rows, with each rule back-linked to P-GuaranteeByMechanism at its site in `architecture-principles.md`. R4's language-agnostic control-integrity clause on P-SecurityLayered is a fourth specialization, on the Security surface. (Added 2026-07-04, axis-2 walk.)
- **Observability ⇄ Honesty — a faithful instrument is where they coincide.** A signal that reports success without verifying, reports a failure that did not occur, or stops reporting silently is simultaneously an Observability fidelity defect and an Honesty defect (it asserts confidence it has not earned). Recorded so review findings can cite "the instrument lied" against both values; no formal edge type fits a value↔value mutual-reinforcement, so it sits here rather than in a typed table. (Carried forward from the Tier-2 C Observability scan's Q4 candidate.) **P-TrustworthySignal** (added 2026-06-26) operationalizes this coincidence for the verification signal specifically; its anchors are Observability + Quality, and it names the Honesty coincidence in its Why as a cross-reinforcement rather than a third anchor — so this value↔value note and the principle stay linked rather than asserting the faithful-instrument idea unlinked in two places.
- **P-GuaranteeByMechanism ⇄ P-TrustworthySignal ⇄ P-VerifyInheritedState ⇄ P-CheckCoversTheClaim — four objects, four times, no merge.** The four act on distinct objects at distinct moments and are deliberately not folded into one another: a **guarantee the author ships** (enforced by mechanism at authoring time), a **signal a gate emits** (kept faithful at verification time), a **claim a consumer inherits** (re-verified at consumption time), and a **conclusion the author draws from their own check** (bounded to what the check covered, at the moment of concluding). P-CheckCoversTheClaim is the 2026-07-29 addition and sits nearest P-VerifyInheritedState, which is why the boundary is stated at both sites: the inherited-claim failure is *trusting someone else's assertion*, the covers-the-claim failure is *over-reading your own sound check*. A finding can cite the family when the same instance shows more than one. (A compose relationship, with no formal edge type for it — same treatment as the P-Worktrees ⇄ P-MinBlastRadius and seam-family walk-notes.)

- **P-LockContract ⇄ P-PreserveDecisionSpace — a worked instance of the when-to-lock edge (in the Conflicts-with table).** A storage layer was locked as an *engine-agnostic trait* (an interface every storage call site depends on) with exactly one implementation built behind it (Postgres) and no second adapter. The two principles do not collide; they govern different objects. **P-LockContract** justifies locking the trait *now* — the storage seam is intrinsic to the layer's identity, so the contract locks at definition even though no second engine yet exercises it. **P-PreserveDecisionSpace** justifies *not* building the second adapter — that is a separable future option, deferred behind a named trip-wire (a candidate engine relicenses permissively, or the single-engine path strains under the real workload), not foreclosed. The same instance illustrates the cell's *re-derive-on-reshape* half: this lock **reversed** an earlier project-local "this engine is natural here, no swap needed" lock, because that earlier lock was scoped to "no realistic swap pressure" — an assumption a later on-merits storage re-evaluation falsified. When the world the lock assumed moved, the contract was re-derived against the new world rather than honored as if the world had stood still. (Project ADR pointer: mnemra-core P-0010 carries the full reasoning; cited as a pointer, not a dependency — the edge decides the general case without it.)

## Scope rules (resolved 2026-05-13)

1. **Project P-ADR edges live in per-project files.** Each project bootstraps `<project>/docs/src/adrs/constraint-edges.md` once it accumulates ~5 P-ADRs. The per-project file extends this one via `specializes` edges to G-ADRs. Workspace file stays clean.

2. **Skills are not nodes in the constraint graph.** `skills/*.md` files operationalize principles — they're the mechanism layer, not the constraint layer. When a skill rule conflicts with a principle or another constraint, surface the conflict edge back into this file at discovery time (skill files referenced by name in the rationale, but no per-skill nodes).

3. **Principle-pair conflict walks are surfacing-driven.** No systematic walk of principle pairs for tensions; conflict edges are added when a review pass or graph walk forces them. Aligned with P-Defer.

4. **The knowledge-extraction capture loop → P-CompositionBridge holds at loop level for now.** A per-ADR second pass for more-specific principle anchors is deferred — task #945. The anchoring edge stays; finer anchors land when a graph walk needs them. (Was the G-0007..G-0012 series; relocated to project-23 P-0001..P-0004 + demoted tuning in the 2026-06-11 fold. Task #945's per-ADR pass now operates over the project-23 P-ADRs, and per the per-project P-ADR-edge scope rule above it may move to a project-23 `constraint-edges.md` when project 23 accumulates ~5 P-ADRs.)
