---
name: "P-SecurityLayered"
anchors: ["V-Security"]
last-modified: "2026-09-06"
last-reviewed: null
reviewed-by: null
statement: |
  Security defaults compose by layer — supply chain, design-time, change-time,
  runtime. Each layer is independently load-bearing and none substitutes for
  another.
  Supply chain: SBOM generated per change, and dependencies pass tier review
  (license, maintenance, source).
  A check the actor it constrains can skip is never the boundary: the local
  pre-commit layer is a best-effort velocity aid, the server-side control is
  the structural trust-boundary defence, the downstream verification is the
  deterministic backstop.
  A control is itself software, so it fails closed — a control that errors
  denies rather than passes through, on every control surface regardless of
  implementation language.
  Security review runs on every change that ships, with a security lens. A
  spec or architectural decision crossing a trust boundary carries its threat
  model at design time.
  A layer whose marginal cost — alarm volume, latency, its own failure surface
  — exceeds its marginal risk reduction is not added.
---

Security defaults compose by layer, with each layer independently load-bearing. (Anchors V-Security.)

The layers:

- **Supply chain.** SBOM generated per change. Dependencies pass tier review (license, maintenance, source).
- **Design-time.** A threat model is generated for every spec covering new components or integrations crossing a trust boundary, AND every architectural decision touching authentication, authorization, data egress, secret handling, or external dependencies. Copy-edit-scope changes do not trigger a threat model.
- **Change-time.** Security review on every change that ships. The reviewer's lens is security, not just code-correctness.
- **Runtime.** Layered detection — pre-commit checks plus native repo controls plus downstream verification. Defense in depth, not single-gate. The sub-layers play distinct roles ordered by remediation cost: the local pre-commit layer is a best-effort velocity aid that catches easy mistakes early but is locally bypassable, so it is not the security boundary; the server-side native-repo control is the structural trust-boundary defense that a local flag cannot skip; the downstream verification layer is the deterministic backstop that runs regardless of local state. Earlier layers are cheaper to remediate; the structural layer is the one the posture must not lose.

**How it shows up.** The same best-effort / structural / backstop gradient recurs across independent control families — credential detection and protected-branch enforcement both place a bypassable local check ahead of a non-bypassable server-side control ahead of a deterministic build-time backstop. Because the controls that enforce these layers are themselves software, they are in scope as a security surface: a control that errors must deny rather than pass through, or the layer it implements has silently failed open. The control-integrity discipline for the workspace's own guards, gates, and sandbox policy lives in the change-time security review lens, and it applies to **every control surface regardless of implementation language** — a control that fails open (does not deny on guard error, or does not enumerate the permitted) is a defect whether it is written in Rust, Python, or shell. The language-agnostic control-integrity rules are enforced by the **control-integrity skill**, loaded on any control-surface dispatch; scoping them to a single stack skill (as the Rust-only `SF1`–`SF4` were) is how a control surface outside that stack shipped fail-open (the #790 scar). This clause is a **P-GuaranteeByMechanism** specialization on the Security surface: the fail-closed guarantee is carried by a mechanism (the skill loaded on any control-surface dispatch) that reaches every control surface, not by a convention scoped to one stack. Layers compose, but they are not free-to-add: each layer carries alarm-volume, latency, and its own failure surface (a control is software that can fail open). A layer whose marginal cost — including the attention it consumes and the false signals it emits — exceeds its marginal risk reduction is defense-in-*breadth*, not depth, and is not added. "Each layer independently load-bearing" is the floor on quality; this is the ceiling on count.

**Why.** Losing any layer weakens the whole; the layers are not substitutable. Supply-chain hygiene without design-time threat modeling lets architectural risks ship clean. Threat modeling without runtime detection lets known risks land unmonitored. Single-gate enforcement creates a bypass that owns the whole posture.

The two mechanism rules below are in force, not pending. Their trigger is a standing autonomous capability beyond the unattended-credential decision (G-0016): a new credential, a new agent class or a new unattended loop.

| # | Rule | Anti-example |
|---|------|--------------|
| SL1 | **Separation of privilege — require more than one condition or actor to authorize a consequential action.** The "two-key" principle (Saltzer & Schroeder 1975): a single actor should not perform a consequential action end-to-end without a second condition or participant. P-HeterogeneousReviewers H3 (author ≠ reviewer) is the *review-quality* form of separation-of-duty; SL1 states it as a *security/authority* rule. SL1 is re-examined on each posture change: external PRs enter, an autonomous capability gains an irreversible action, a repo handles secrets or PII, or untrusted input reaches the merge decision. | One actor performs a consequential action end to end, with no second condition or participant. |
| SL2 | **Least common mechanism — minimize shared trust surfaces.** Fewer components shared across trust boundaries means fewer surfaces whose compromise reaches multiple consumers (Saltzer & Schroeder 1975). The security framing of a caution the canon already carries on the maintainability side — P-PerRepoFirst's "standing workspace artifact every reader must reason about." | A single shared credential, agent, or mechanism trusted by several independent autonomous surfaces, so one compromise reaches all of them. |

**Anti-example.** A "we'll add security review when there's something risky to review" posture — security review is the mechanism that determines what's risky. A pre-commit check that's the only check, with no downstream verification if it's bypassed. A spec that touches authentication or secret handling and doesn't carry a threat model.
