---
name: "P-TrustThenRetro"
anchors: ["V-DualAudience", "V-Quality", "V-Composition"]
last-modified: "2026-12-22"
last-reviewed: null
reviewed-by: null
statement: |
  Trust the loop; retro selectively. Review concentrates on outcomes and
  patterns, not per-step approval.
  Routine gates resolve their own findings without per-finding approval.
  Escalate on a pattern across findings, never on a single routine finding.
  Every dispatch declares the scope the agent is reliable for, and its
  reliance level — advice, vetted, or autonomous-with-veto. The level is a
  dispatch parameter, not a runtime discovery.
  A mechanism that removes a human gate names, in the same change, the events
  it will surface back and the mechanism that surfaces them.
  Surface the exceptional, not the routine: a named exception invoked, a
  ratified decision questioned, an artifact durably recording a departure from
  the designed shape. The trigger set is stated in the design.
  Events queue and surface as a digest at the maintainer's next entry point;
  interrupt-shaped delivery is reserved for what should stop the loop.
---

Trust the loop; retro selectively. (Anchors V-DualAudience, V-Quality, V-Composition.)

⚠ **The V-DualAudience anchor is open, and it is open for a reason recorded elsewhere.** That value carries the older *"two readers at once"* framing, which the maintainer sharpened on 2026-08-20 to *"the target audience for these rules is agents not humans."* `P-RaiseDontImprovise` records the same unreconciled anchor. Revisit this one when V-DualAudience is reviewed; do not resolve it here.

**Why.** This is a principle about the architecture of the human–agentic-team composition itself, not about any single system. Direction is set up-front by the maintainer; the team executes within direction; review concentrates on outcomes and patterns rather than per-step approval. Walking every flag returns the maintainer to a per-step approval gate rather than the direction-setter role — and the maintainer is the bottleneck in the composition. Optimizing review time on what matters is what makes the workflow sustainable; trusting the rest until evidence says otherwise is what makes the composition scale.

**How it shows up.** Routine quality gates (automated review, test execution, format passes) run and resolve their findings without per-finding approval, escalating only on patterns that exceed a threshold. Architectural concerns get flagged in deviation reports — not blocked at execution time. The maintainer's review is shifted to load-bearing checkpoints (intent-mismatch, scope drift, design conflicts), not to every diff line.

The composition failure-mode patterns below are anti-cases for this principle: (a) *wrong participant in control* — the orchestrator wrench-executing when the work should have been dispatched, or executing without intent grounding the human's context would have supplied; (b) *insufficient handoff* — a dispatch lacking the context-load that lets the dispatched agent act under the orchestrator's intent (missing skill injection, missing scope envelope, wrong question-shape for the receiving agent); (c) *trust failures in either direction* — under-trust where the orchestrator walks every routine finding with the human and serializes work through human attention, or over-trust where the orchestrator introduces decisions without the reviewer signal that would catch wrong assumptions. Reviewers and orchestrators check for these patterns at handoff boundaries.

The trust-calibration disciplines below operationalize this principle at dispatch boundaries; where the failure-mode catalog above names what to avoid, these name what to do. First, *participant capability declaration*: every dispatched agent's scope envelope declares what the agent is reliable for. Reliance above the declared scope is over-trust; reliance below it is under-trust. Calibration is to the declared scope, not to general agent capability. Second, *reliance-level taxonomy at dispatch time*: each dispatch sits at a declared reliance level. Advice means the agent proposes and the maintainer decides. Vetted means the agent acts, a reviewer gates, and the maintainer samples. Autonomous-with-veto means the agent acts within bounds and the maintainer overrides post-hoc. The level is a dispatch parameter, not a runtime discovery. Third, *cap escalation versus iteration*: when an iterate-to-zero loop nears the round count at which the lead picks how it goes on (P-IterateToZero), the escalation mode is a design conversation, not another fix round. Grinding on a defect that keeps reappearing in different shapes is the failure mode the escalation exists to prevent. Fourth, *the return path* — below.

**A mechanism that removes a human gate owes a return path (maintainer, 2026-07-22).** *"The trust then retro is nearly impossible if I am not notified of changes that need my post review."* The second discipline above defines autonomous-with-veto as "the maintainer overrides post-hoc," and the retro half of this principle's own name is post-hoc by definition — **both are unimplementable unless the maintainer learns which events warrant looking.** A design that removes a checkpoint therefore names, in the same change, the events it will surface back and the mechanism that surfaces them. Relying on the orchestrator to mention it is a convention, and a convention nothing can check is not a guarantee (P-GuaranteeByMechanism). Absent the return path, "trust then retro" silently degrades to "trust," and the degradation produces no signal — the maintainer cannot notice notifications that were never designed.

*The discriminator is exceptional-not-routine, and it is load-bearing in both directions.* Surfacing routine events fails the same way as surfacing nothing: a stream the maintainer stops reading is not a return path, it is alert fatigue wearing one (the same marginal-cost-versus-marginal-risk reasoning P-SecurityLayered applies to layer count). The events that qualify are those where a *named exception was invoked*, a *ratified decision was questioned*, or an artifact *durably records a departure from the designed shape* — not the ordinary operation of the loop, however visible. A trigger set is part of the design and is stated, not left to judgement at firing time.

*Delivery survives absence.* The maintainer may be away while the loop runs, so events **accumulate in a queue and surface as a digest at the maintainer's next entry point** rather than firing at the moment of occurrence into an empty room. Interrupt-shaped delivery is reserved for events the maintainer would want to stop the loop for; retro-shaped events queue. Nothing is lost to a skipped day — an unread queue is still a queue.

**Anti-example (return path).** A workflow design removed the maintainer from every step downstream of spec-lock — correctly, and with the corollary that any step *needing* him there is a defect. But it named no events that would come back, so the layering exception (P-IncrementalSlicing IS2) was specified as a justification recorded in a plan file, with nothing that would ever cause the maintainer to read it. The record existed; the return path did not. Caught by the maintainer at spec review, 2026-07-22.

**Anti-example.** Surfacing every reviewer finding for per-item approval before the dispatched fix can land. Treating routine pre-commit and CI failures as escalations rather than routine. Re-presenting standard practices as menu options on every dispatch instead of applying them silently.

