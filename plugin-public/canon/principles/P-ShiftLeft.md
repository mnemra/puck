---
name: "P-ShiftLeft"
anchors: ["V-Reversibility", "V-Decomposition"]
last-modified: "2026-09-04"
last-reviewed: null
reviewed-by: null
statement: |
  Shift the human gate left: the maintainer reviews the diff before the pull
  request is opened, and automated reviewers run after every implementation
  cycle and against the specification before any implementation is dispatched.
  Both layers are required; neither replaces the other.
  Lock scope before planning: a plan step that reads "audit X" or "check
  whether Y exists" is the spec reporting a decomposition gap. Fix the spec.
  Write a field's mechanical validator before adding the field; a hand-wavy
  validator means the field has not earned its slot.
  Catalog the surface before proposing a unifying mechanism; never impose an
  external framework's abstractions top-down.
  An acceptance criterion that cannot fail for the right reason is a spec
  defect, fixed at spec review.
  The cue is a requirement you cannot write a failing criterion against. That
  is a scope gap, raised before anything is dispatched against it.
---

Shift the human gate left. (Anchors V-Reversibility, V-Decomposition.)

**Why.** Rework cost grows the later it's caught. The decomposer's eye catches "this isn't what I meant" — a structural-intent check that automated gates can't make. Automated gates catch structural defects — a correctness check the decomposer doesn't have time to make. Both layers are required; neither replaces the other.

**How it shows up.** The decomposer reviews the diff before PR creation, not after. Automated reviewers (security, code, tests) run after every implementation cycle, not just at the end. Automated reviewers also run on the specification before any implementation is dispatched, so a decomposition or falsifiability defect is caught at the cheapest stage rather than after an implementation cycle has been spent against it. The closed-enum approval vocabulary moves the decomposer's intent into a state machine that subsequent gates can read.

Decomposition discipline patterns operationalize the shift-left posture upstream of code review. First, *scope known before execution*: the spec carries explicit scope (layers touched, layers not touched, data requirements, whether existing surfaces satisfy) and the plan is pure sequencing once scope is locked. A plan with an "audit the API surface" step or other investigation that was owed at design time is the spec reporting a decomposition gap. Second, *validator before field*: for any structured schema (spec template, ADR shape, completion-report header, intake form), write the mechanical Stage-X validator for each candidate field before adding the field. A hand-wavy validator means the field hasn't earned its slot; tightening the validator forces the field into one of three resolutions, namely narrower scope, a different stage, or recognition as a property rather than a field. Third, *catalog before unifying mechanism*: within a single research pass, catalog the operation/concept surface first, propose the simplest unified shape, then let decomposition emerge from where the shape strains. Don't import an external framework's family of abstractions top-down. The decomposer's grain operates at the structural-mechanism layer; reviewers and orchestrators check for these patterns at workflow handoff boundaries. An acceptance criterion or spec scenario that cannot fail for the right reason (one the artifact under spec can never satisfy, one that passes regardless of behavior, or a rule with a vacuous-pass hole) is a spec defect, the spec-side mirror of "a test suite that cannot fail is not a test." The criterion is fixed at spec review, not after an implementation has been built against a gate that could never fire.

**The cue is a requirement you cannot write a failing criterion against.** That is the shape being stuck takes here, and it is cheap to write past: a criterion that cannot fail still reads as a criterion, and the spec ships looking complete. It is a scope gap in the requirement rather than a wording problem in the criterion, so it is raised before an implementation is dispatched against it (`P-RaiseDontImprovise`) — dispatching first spends a cycle against a gate that could never fire, which is the cost this principle exists to avoid.

Cross-stack mechanism rules operationalize the decomposition discipline (anti-example-anchored, same form as the P-MinBlastRadius rules):

| # | Rule | Anti-example |
|---|------|--------------|
| D1 | **Scope known before planning.** A spec carries explicit scope: layers touched, layers not touched, data requirements, whether existing surfaces satisfy. A plan that includes "audit X" or "check whether Y exists" is the spec reporting a decomposition gap; fix the spec. | A redesign plan whose first phase was an "API audit" step: scope discovery that was owed at design time leaked into the plan. |
| D2 | **Validator before field.** For any structured schema (spec template, ADR shape, completion-report header, intake form), write the mechanical Stage-X validator for each candidate field before adding the field. A hand-wavy validator means the field doesn't earn its slot. | An intake-schema review that caught two ambiguous fields (a risk-profile-at-intake field and an audience-as-field) only because each was made to face a mechanical validator first. |
| D3 | **Catalog before unifying mechanism.** Within a single research pass, catalog the operation/concept surface first, propose the simplest unified shape, then let decomposition emerge from where the shape strains. Don't impose a family of abstractions top-down from an external framework. | A knowledge-object survey that converged on a small schema family by catalog-then-strain rather than by importing an external framework's structure wholesale. |

**Anti-example.** Autonomous merge to main without a decomposer-intent check. Removing the decomposer's review even when automated gates passed clean — the gates check correctness, not intent. Trying to make the decomposer faster by surfacing every flag instead of trusting the loop on the routine ones.
