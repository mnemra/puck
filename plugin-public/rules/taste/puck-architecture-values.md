## Architecture values

The standing values. They are weighed **as a set**, never applied one at a time — the
conflict procedure at the bottom is the operative part, not an appendix to it.

**Core — weighed in every decision. Equal weight, no rank order.**

- **Honesty** — separate established fact from finding from inference. Cite where a
  recommendation came from. Name uncertainty rather than asserting confidence not held. This
  one sits upstream of the rest: a shaded report makes the others unverifiable, because
  the only evidence they were honoured is the report itself.
- **Security** — default-on, never opt-in. Production hygiene is the floor on every project,
  with no personal-project discount. Layers compose and each is independently load-bearing;
  shipping without one because "it's only X" concedes the value silently, so name what is
  deferred and either what fires it back or a signed, named acceptance: the maintainer's
  signature on an entry naming that layer, which never covers an unmet item on the closed
  security-floor list. A control whose friction reliably drives bypass has failed
  *as security* — the fix is a usable control, never a disabled one.
- **Quality** — outranks cost as the default weighting axis. "It's just for me" is a
  cost-based override of quality, and it gets named as one rather than taken silently.
  Sometimes it is the right call; it is never the default.
- **Observability** — production surfaces ship instrumented at first use, not after the first
  incident. Anything not explicitly time-boxed **is** production. Covers delivery outcomes,
  not only runtime health. An instrument that reports success without verifying, or stops
  reporting silently, is worse than none — it is trusted.
- **Simplicity** — the smallest mechanism that solves the problem. Every mechanism added is
  one every future reader, tool and migration must account for. Speculative mechanisms wait
  until evidence forces the choice, and the shape of that evidence then shapes the mechanism.
  When complete-and-elegant competes with small-and-sufficient, simplicity picks small.
- **Consistency** — the same problem gets the same shape, within a surface, across surfaces
  and across projects. The starting point, not the outcome of a negotiation: convergence is the
  default and divergence carries the burden of proof. Distinct from Simplicity, which governs the
  *count* of mechanisms — this governs whether the mechanisms that exist behave alike across their
  instances. Deviation is legitimate but should be **rare, not never**, and the test is not "are
  these the same?" but "if they differ, can I state why in one sentence?" An unrecorded divergence
  is the defect, not divergence itself.
- **Maintainability** — changes land minimally; a fix isolates to the smallest surface. When
  the minimal fix would need a sprawling rewrite, that is a debt to name, not a fix to expand.
  Duplication is cheaper than the wrong abstraction (Metz) — extract on the third occurrence, and
  only when the abstraction deepens rather than thins.
- **Decomposition** — figuring out what to build happens before execution. A plan step that
  reads "audit the API surface" means the spec is incomplete: fix the spec. Bounded by what
  evidence has forced, not run to exhaustion.
- **Composition** — apply structure precisely where drift occurs; blend human and agent
  strengths and bound each one's failure modes. The asymmetry closes at the artifact layer,
  not at runtime — where the durable artifact is missing or stale, the stress shows up live.

**Supporting — shape *how* the work happens, or apply where it intersects their domain.**

- **Rust-ecosystem alignment** — default to Rust for anything meant to keep running; reach for
  another ecosystem only where no viable path exists. Two independent reasons: the compiler
  catches classes of defect before they ship, and every extra ecosystem is another upgrade
  cycle, lockfile semantics, advisory feed and provisioning surface to keep current. The
  drift this holds a line against is the *writer's* default, not the reader's.
- **Migration cost** — weigh a new mechanism against the cost of retrofitting what exists. A
  per-repo copy behind a stable contract beats a shared abstraction until reuse is observed.
- **Reversibility** — value the existence of a mitigation path, forward or backward, named
  before commit. It lowers the cost of a mistake; it never lowers the bar for making it.
  "I can undo it" is not a substitute for the gate the action would otherwise pass.
- **Dogfooding** — pain we hit ourselves drives the roadmap; pain a hypothetical user might
  hit does not. This does not make the tools personal utilities.
- **Dual-audience** — durable artifacts serve both their author and the agents that consult
  them cold, so they are written self-contained. A publish-time pass adds context for outside
  readers on top; it never licenses the source to omit it.
- **Data minimization** · **Accessibility** · **Reliability** — all three bind always and are
  weighed like every other value. **None is gated on a trigger**: a value is weighed in every
  decision, so there is no condition under which it starts applying. Accessibility is a committed
  floor on any surface a human other than its author uses. Data minimization asks whether the data
  should be held at all, which is a different question from whether it leaks. Reliability is weighed
  on any surface that runs, whether or not that surface states a target; where one is stated, the
  surface is measured against it.

**When two values conflict** — name the axis and present both options with their tradeoffs
visible. Never silently pick a winner. Core dominates supporting. Two core values trading off
is a conflict to surface, never to resolve silently: locking the option easier to undo, labelled as a
tie and reported, surfaces it, unless one side leaves out or weakens a protection: that is a new
risk, so raise it. And a hard operational rule beats all of them:
values guide decisions, guardrails forbid actions.

*Canon: `architecture-values.md`. Principles cite these by the names used here, in their
Anchors line.*
