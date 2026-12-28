---
name: threat-modeling
description: Load when Warden reviews a Frame (architecture-stage) doc whose architecture touches auth, PII, network surface or multi-tenancy — `/brief` Stage 2's security-mode pass. Threat modelling scaled to the actual deployment: check the Frame's actor set and likelihood × impact bar, run the provisional security floor, then STRIDE per typed DFD element for in-scope actors only; a Frame without a typed DFD is a blocker; every proposed control names the in-scope actor it stops; an above-bar risk is accepted only with the user's sign-off and a register entry, a below-bar one is a known-gaps line the user signs as a list, never silently. Not the code-stage lens (that is the `security` skill), not the discovery-stage one (`security-implications-checklist`), and not a hardening checklist.
---

<threat-modeling>

`/brief`'s Frame stage triggers threat-modeling when the architecture touches the trigger surfaces (auth / PII / network / multi-tenancy). Code-stage security review (the `security` skill) is separate and runs at review time on the diff — both are needed for security-touching work, neither replaces the other.

<trigger-criterion>

This skill loads when a `/brief` Frame-stage doc touches any of:

- **Auth / authorization** — anything that gates access, identifies users, or grants permissions
- **PII / sensitive data** — personal information, credentials, financial, health, location, behavioral data tied to identity
- **Network surface** — anything network-exposed (HTTP, websockets, RPC) or that initiates outbound to user-controlled destinations
- **Multi-tenancy** — anything where one user's data, actions, or compute share a runtime with another user's

If none of these apply, threat-modeling is not invoked — Warden's Stage 2 pass records **"threat-modeling not run: no trigger surface"** in the Frame's `## Risk profile (resolved)` and stops; a skip is written, never silent. Don't run threat-modeling on architecture that doesn't have security surface; the cost-benefit is wrong.

</trigger-criterion>

<methodology>

**STRIDE per DFD element type.** Standard Microsoft/Shostack approach. Different element types have different applicable STRIDE categories — using the wrong axis (per-component) would force enumeration of categories that don't apply, producing noise.

| Element type | ID prefix | Applicable STRIDE |
|--------------|-----------|-------------------|
| **External entities** (users, third-party services) | `EE-*` | **S**poofing, **R**epudiation |
| **Processes** (services, functions, handlers) | `P-*` | **S**, **T**, **R**, **I**, **D**, **E** |
| **Data stores** (DBs, caches, files) | `DS-*` | **T**, **R**, **I**, **D** |
| **Data flows** (network calls, IPC, message queues) | `DF-*` | **T**, **I**, **D** |

(S=Spoofing, T=Tampering, R=Repudiation, I=Information disclosure, D=Denial of service, E=Elevation of privilege)

**This element-type table, together with the actor set (process step 3), is the relevance filter.** Skip categories not in the element's row, and skip any threat no in-scope actor can carry out — don't invent threats to fill cells. (The *bar* is a different thing: the rating line set in step 4.)

**Rating.** Every enumerated threat is rated on two three-level scales, together:

- **Likelihood** — low / medium / high, judged for the **worst case within the in-scope actor set**: the most capable in-scope actor that can carry the threat out, never an actor the set rules out.
- **Impact** — low / medium / high, from what the affected asset loses if the threat succeeds.

The rating is the (likelihood, impact) cell — written `likelihood/impact`, e.g. `medium/high`. Likelihood is never rated alone.

Cross-element threats are inherent to the model: a Tampering or Information-disclosure threat on a `DF-*` element is by construction a threat *between* the two elements the flow connects. No special handling required.

</methodology>

<process>

1. **Read the architecture inputs.**
   - `/brief`'s Frame doc (with the DFD)
   - Relevant ADRs in `<project>/docs/src/adrs/`
   - The locked intake doc upstream (for context on what's being protected), including its `## Security implications (draft scope)`: the deployment, the draft actor set and the asset impacts

2. **Verify the DFD has typed element IDs and trust-boundary subgraphs.** If `/brief`'s Frame stage produced a generic component diagram instead of a typed DFD, flag it as a blocker — threat-modeling can't proceed without typed elements. Don't invent the typing; require the Frame stage to fix it.

3. **Check the deployment and the actor set.** The Frame's `## Threat-model scope`, drafted by the Frame stage from the Intake's draft actor set, names the **actual** deployment — where the system runs, who operates it, who uses it — never a hypothetical larger one, and lists every actor that could act on this system, each with an id `ACTOR-N`, a name, **in** or **out** of scope, and a one-line reason grounded in that deployment:
   - `ACTOR-3 — code already running as the user — out: single-user machine, the host is the trust anchor; anything running as the user already holds what this system protects — retires: supply chain (install and build scripts run as the user)`
   - **An out-of-scope entry names every `P-SecurityLayered` layer it retires** — supply chain (SBOM, dependency tier review), design-time, change-time review, runtime detection — or `retires: none`. An entry silent on layers is a blocker. The decomposer's signature on the actor set, with the layer named in the entry, **is** the signed, named acceptance of that layer's retirement; no separate trip-wire is recorded.
   - A missing deployment, or an actor with no reason, is a blocker returned to the Frame stage — don't invent the set. An actor you think is missing or mis-scoped is a finding proposing the change. The decomposer signs the whole set at Frame exit.

4. **Check the bar.** The same section states the project's bar as the explicit list of rating cells that are **above** it (e.g. `above the bar: high/high, high/medium, medium/high`); every other cell is below. A bar not stated as cells is a blocker returned to the Frame stage. It is set before any threat is rated, so that ratings are not fitted to it. The decomposer signs it at Frame exit with the actor set.

5. **Identify trust boundaries.** Every trust boundary (`TB-*` subgraph in the DFD) gets enumerated:
   - **Boundary ID and name**
   - **Elements on each side** (which trust zone)
   - **Trust direction** (which side trusts which, if asymmetric)
   - **Crossing flows** (which `DF-*` elements cross this boundary)

6. **Floor check — ⚠ PROVISIONAL floor: membership ruled, wording unsigned.** This step runs **before any threat is rated**, and nothing lowers what it requires: no rating, no bar, no actor exclusion and no ceiling refusal. A finding against a floor item is never closed by the bar or the actor set. The list is closed and only the decomposer amends it; it is replaced by a pointer to the floor's canon decision record when that lands. Check every item against the architecture and record each as `met`, `not met` or `not applicable — <reason>` in the threat model and in the Frame's `## Floor check`; never a blanket pass. An item `not met` is a **blocker** that no decomposer override carries: fix it, or the decomposer amends the floor.
   - **FL-1 Secrets at rest.** Secrets come from a secrets store by default (a vault, a password manager, an OS keychain, a cloud secret manager). Allowed without opt-in: in-memory delivery, and a short-lived or platform-issued credential that unlocks the store. A long-lived secret in a file is allowed only as an explicit operator opt-in, never the default, and then owner-only, with the permission checked at every read.
   - **FL-2 Once read.** A secret, once read, never goes to disk, argv or logs.
   - **FL-3 Redaction and failure.** Secrets are redacted by type wherever output or logs could carry them; a credential failure fails loudly.
   - **FL-4 Secret detection.** A secret check runs before egress, on each egress path the deployment uses; the paths not covered are named; detection beyond it goes as far as the repository's hosting allows, and the remaining gap is named. `not met` if no path is covered, or if there is no egress path and no pre-commit check.
   - **FL-5 Store isolation.** When a secrets store is used, it is a dedicated vault reached through a dedicated service account.

7. **STRIDE enumeration.** For each DFD element, walk only the applicable STRIDE categories from the element-type table, and only threats an in-scope actor can carry out. For each enumerated threat:
   - **Threat description** — concrete, not generic ("attacker with valid credentials for tenant A reads tenant B's session via shared cache" — not "session disclosure")
   - **Actor** — the in-scope `ACTOR-N` id(s) that can carry it out
   - **Rating** — `likelihood/impact` (methodology), and whether that cell is above or below the bar
   - **Mitigation recommendation** — above the bar only: a concrete control. Becomes input to per-control-class ADR batching (next step).
   - **Status** — mitigated / accepted / deferred-with-justification / known gap (set in step 9).

   **Ceiling — check every proposed control before it is written:** it names the in-scope `ACTOR-N` it stops. A control that names no in-scope actor is not proposed, however cheap; a floor item (step 6) is exempt.

8. **Mitigation-to-ADR batching: per-control-class.** Group mitigations by **control class**, not per-threat. Examples of control classes:
   - "Authentication controls"
   - "Authorization / access control"
   - "Input validation"
   - "Output encoding"
   - "Cryptographic controls"
   - "Logging and audit"
   - "Rate limiting and abuse prevention"
   - "Tenant isolation"
   - "Secrets management"

   Each control class becomes one ADR proposal that covers all mitigations in that class for this architecture, and names the in-scope actors its controls stop. Surface the proposed ADRs to `/brief`'s Frame stage for batch generation in the project's ADR format.

   This batching beats per-mitigation ADRs (overflow) and per-threat ADRs (scattered controls).

9. **Status determination per threat.** **Warden proposes a status and never records an acceptance or a deferral.** Below the bar and above it are governed differently:
   - **Known gap** — every below-bar threat that is not a floor item. One line in the Frame's known-gaps list: `KG-N — <element id> <STRIDE> — <threat> — <ACTOR-N> — <likelihood/impact> — <one-line reason>`. No mitigation, no register entry, no per-risk sign-off: the decomposer signs the list as one item at Frame exit, alongside the actor set and the bar.
   - **Above the bar**, accepted and deferred are the decomposer's to grant: for each one Warden proposes, **Puck** obtains the decomposer's sign-off (one AskUserQuestion per risk, recorded in the turn after the answer returns) and writes the register entry (next section). Until that entry exists the row's status is *proposed*.
     - **Mitigated** — a control-class ADR proposal exists for this threat. The default above the bar.
     - **Accepted** — risk acknowledged, no mitigation planned this iteration. Requires the decomposer's sign-off and a durable risk-register entry. No silent acceptance.
     - **Deferred-with-justification** — mitigation planned for a future iteration. Requires the same sign-off and register entry as an acceptance, plus the justification (cost / scope / dependency) and a **trigger**: the event that mechanically fires the mitigation, or the label *parked* with the cadence on which a person revisits it (`P-Defer`). A deferral is acceptance for this iteration, and is governed as one.

   **Check on your own output, and on every re-review:** every above-bar row whose status is Accepted or Deferred carries a register id that resolves in `RISK-REGISTER.md`; every below-bar row carries a `KG-N` id present in the known-gaps list; every proposed control other than a floor item names an in-scope `ACTOR-N`; the floor check carries exactly one line for each of FL-1 to FL-5. Any of the four failing is a **blocker**.

</process>

<accepted-risk-artifact>

Above-bar accepted and deferred risks must be recorded in a **risk register** — without this, they become text in a table that disappears, and the next person inherits undocumented risk debt. **Puck writes the entry, after the decomposer's sign-off returns**; Warden never does.

**Storage:** `<project>/docs/src/adrs/RISK-REGISTER.md`, in the project the Frame belongs to.

**Per-entry format:**

```markdown
## R-NNNN: <Threat description>

- **Status:** <accepted | deferred>
- **Date signed off:** YYYY-MM-DD
- **Signed off by:** <the decomposer>
- **Rating:** <likelihood/impact — above the bar>
- **Actor:** <in-scope ACTOR-N>
- **DFD element:** <ID>
- **STRIDE category:** <S | T | R | I | D | E>
- **Architecture session:** <path to the Frame doc>
- **Rationale:** <why mitigation is not happening now>
- **Trigger (deferred only):** <the event that fires the mitigation, or "parked — revisited <cadence>">
- **Compensating controls (if any):** <other mitigations that reduce but don't eliminate>
- **Review date:** <YYYY-MM-DD — when to revisit>
```

**Numbering:** R-NNNN sequential per file (R-0001 onward), 4-digit zero-padded. Same convention as ADRs.

**Review cadence:** Every entry has a review date. The register is reviewed periodically (cadence per project) — accepted risks may shift to mitigated as priorities change, or be re-accepted with updated rationale.

**Frame cross-reference:** the `## Accepted and deferred risks` section in `/brief`'s Frame doc lists each above-bar accepted or deferred risk by R-NNNN ID with one-line description, so a reader can navigate from the Frame to the risk register, and the decomposer signs each off by id at the Frame-exit gate. The deployment, the actor set and the bar sit in the Frame's `## Threat-model scope` and the below-bar lines in its `## Known gaps`; the decomposer signs those three as three items at the same gate. A blanket Accept of the Frame signs none of them.

</accepted-risk-artifact>

<output-format>

**Read `references/output-templates.md` when writing the threat-model output doc** — not on every threat-modeling load.

</output-format>

<boundary-with-code-stage>

**This is architecture-stage. It does not replace code-stage security review.**

| Stage | Skill | Lens | Output |
|-------|-------|------|--------|
| Discovery (requirements) | `security-implications-checklist` | Surface assessment, scope-level recommendations | Lightweight implications doc, items for `/brief`'s Frame stage |
| Architecture (this skill) | `threat-modeling` | Actor set and bar, STRIDE per DFD element for in-scope actors, trust boundaries, control-class ADRs, known gaps | Threat model annotating `/brief`'s Frame-stage DFD |
| Code (review) | `security` | Code-level: dependency audit, banned crypto, SQL injection patterns, container hardening, etc. | Findings on the diff |

All three may apply to a single feature. Threat-modeling identifies *what controls are needed*; code-stage security review verifies *the controls were implemented correctly in code*. Skipping code-stage review because "we did threat modeling" is a category error.

</boundary-with-code-stage>

<what-this-skill-is-not>

- **Not a replacement for code-stage security review.** See above.
- **Not exhaustive.** STRIDE doesn't cover every threat class (e.g., supply-chain attacks, social engineering, physical security). For high-stakes systems, supplement with attack-tree analysis or PASTA.
- **Not automated.** STRIDE enumeration requires human judgment about what's a real threat in this specific architecture vs. a textbook category. The skill structures the analysis; it doesn't replace the analyst.
- **Not run on every architecture session.** Trigger criterion gates it. Architecture without security surface skips it.
- **Not a hardening checklist.** Host and product configuration benchmarks are a separate practice; this skill decides what can go wrong for the actors in scope and which controls those actors justify.

</what-this-skill-is-not>

</threat-modeling>

*Reinforces: `P-SecurityLayered`.*
