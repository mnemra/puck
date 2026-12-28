---
name: security-implications-checklist
description: Load when Warden reviews an Intake (discovery-stage) doc that touches auth, PII, network surface or multi-tenancy — `/brief` Stage 1's security read. A lightweight surface assessment, not a threat model: the actual deployment and a draft in-scope/out-of-scope actor set with reasons; for each surface, what is in scope, which requirements are silent, and the scope-level recommendations (defer-to-v2, add-to-v1 — each naming the in-scope actor it stops — out-of-scope dependencies), ending in the "Items for Architecture Threat Modeling" appendix the Frame stage picks up. No DFDs, no STRIDE, no file:line findings — those are the `threat-modeling` and `security` skills.
---

<security-implications-checklist>

**Loaded by Warden for discovery-stage review.** This is the *lightweight* security lens — surface area assessment, not threat modeling. Threat modeling is the `threat-modeling` skill and triggers in `/brief`'s Frame stage, where components and data flows exist to model against.

Discovery has requirements and acceptance criteria but no architecture. The right question at this stage is "what surfaces does this scope touch, and what does that imply for downstream threat modeling and code-stage security review?" — not "what specific threats apply to which components."

<trigger-criterion>

This skill loads when a discovery doc touches any of:

- **Auth / authorization** — anything that gates access, identifies users, or grants permissions
- **PII / sensitive data** — personal information, credentials, financial, health, location, behavioral data tied to identity
- **Network surface** — anything network-exposed (HTTP endpoints, websockets, RPC, etc.) or that initiates outbound connections to user-controlled destinations
- **Multi-tenancy** — anything where one user's data, actions, or compute share a runtime with another user's

If none of these apply, Warden produces a one-line "no security implications at this scope" output and stops. Don't pad.

</trigger-criterion>

<assessment-checklist>

Start with the deployment and the actors, then, for each trigger surface present in the doc, answer the questions below. Output is structured (see output-format).

**Deployment and actors — always, before any surface**
- What is the **actual** deployment: where does it run, who operates it, who uses it? Answer from the doc, never a hypothetical larger deployment; if the doc is silent, flag it.
- Draft the actor set for that deployment: each actor that could act on the system, marked **in** or **out** of scope, each with a one-line reason grounded in the deployment; an **out** entry also names any `P-SecurityLayered` layer it retires, or `none`. Example: "another local user — out: single-user machine — retires: none". An actor without a reason is a gap, not a draft entry.
- Which assets does the scope hold, and how much does each lose if compromised (low / medium / high impact)? This is the input the Frame's bar is set from.

**Auth / authorization surface**
- What does this scope authenticate (users, services, neither)?
- What does it authorize (read/write on what resources)?
- Is there a session, token, or credential lifecycle implied? When does it expire? When does it rotate?
- Does the requirements doc mention multi-factor, password policy, or session management? If silent, flag as "to-be-decided in /brief's Frame stage."

**PII / sensitive data surface**
- What categories of sensitive data are in scope (enumerate)?
- Is data stored, transient, or both?
- Is there cross-border / regulatory exposure (GDPR, CCPA, HIPAA)? Flag if the requirements don't address residency or retention.
- Are there acceptance criteria around data deletion / export / consent? If silent, flag.

**Network surface**
- What endpoints does this scope expose? What protocols?
- Does the scope initiate outbound requests to user-controlled URLs (SSRF risk)? Flag if yes.
- Are there acceptance criteria around rate limiting, request size, auth on endpoints? If silent, flag.

**Multi-tenancy surface**
- What is the tenant boundary (user, org, project, other)?
- Are there acceptance criteria for tenant isolation (data, compute, audit)? If silent, flag.
- Does the scope include admin / cross-tenant operations? Flag if yes — these need special review.

</assessment-checklist>

<scope-level-recommendations>

Beyond surface assessment, propose scope-level recommendations that affect threat surface:

- **Defer-to-v2 candidates.** Identify scope items whose deferral would meaningfully shrink the threat surface for v1. Example: "deferring multi-tenancy to v2 lets v1 ship without tenant isolation work."
- **Add-to-scope candidates.** Identify security primitives that should be in v1 even if not in the current scope. Example: "rate limiting on the auth endpoint isn't in scope but should be — without it the discovery doc implies a brute-force-vulnerable login." **Ceiling:** each candidate names the in-scope actor from the draft actor set that it stops ("remote unauthenticated party" in the example); a candidate that names none is not recommended. A floor item is exempt (the `threat-modeling` skill's floor check).
- **Out-of-scope flags.** Identify security concerns that the doc handles by exclusion. Example: "password reset is out of scope — the requirements assume an external IdP, which should be a stated dependency."

These are recommendations, not findings. The user decides scope.

</scope-level-recommendations>

<handoff-to-architect>

Generate the "Items for Architecture Threat Modeling" appendix that flows into `/brief`'s Frame-stage `threat-modeling` skill:

- The deployment and the draft actor set, with reasons, which the Frame fixes and the decomposer signs at Frame exit
- The assets with their impact levels, the input to the Frame's bar
- Surfaces in scope (from the assessment checklist) that need detailed threat enumeration when components exist
- Trust boundaries that will need to be drawn in the architecture diagrams
- Quality attributes that feed the Frame stage's ATAM-style analysis (confidentiality, integrity, availability, with priority)

This appendix is the bridge — Intake hands the Frame stage a structured starting point so the threat model isn't built from scratch. The deployment, draft actor set and asset impacts are copied into the intake doc's `## Security implications (draft scope)` before intake-exit, so they survive the lock.

</handoff-to-architect>

<output-format>

```markdown
## Security Implications (Warden, discovery stage)

**Trigger surfaces detected:** <list, or "none — no security implications at this scope">

### Deployment and draft actor set

- **Deployment:** <where it runs, who operates it, who uses it — or "silent in the doc" as a gap>
- **Actors:** one line each — <actor> — <in | out> — <reason grounded in the deployment> — <out only: layers retired, or none>
- **Assets:** one line each — <asset> — <low | medium | high impact>

### Surface assessments

For each surface present:

#### <Surface name>
- **What's in scope:** <one or two sentences>
- **Silent gaps in requirements:** <list of items the doc doesn't address that need decisions in /brief's Frame or Spec stage>
- **Severity:** <blocker / high / medium / low — for the gaps, not the scope itself>

### Scope-level recommendations

- **Defer to v2:** <items + rationale>
- **Add to v1:** <items + the in-scope actor each stops + rationale>
- **Out-of-scope dependencies:** <items the doc assumes external systems handle + flag them as stated dependencies>

### Items for Architecture Threat Modeling

Bullet list of the deployment and draft actor set, the asset impacts, and the surfaces, trust boundaries and quality attributes that `/brief`'s Frame-stage `threat-modeling` skill should pick up.

### Findings

(Only items that apply at the requirements stage. Most code-stage checklist items will not apply.)

| Severity | Statement | Location in doc | Proposed clarification |
|----------|-----------|-----------------|------------------------|

### Domain Questions

(Per the Findings vs Questions guardrail in the `expert-consultation` skill.)

| Domain area | Question | What I can't see from the doc |
|-------------|----------|-------------------------------|

Maximum 5 questions. If 0, output "no high-relevance questions for this discovery." Don't pad with generic security-best-practice prompts.
```

</output-format>

<what-this-skill-is-not>

- **Not threat modeling.** No data flow diagrams. No STRIDE enumeration. No attack trees. No likelihood rating, no bar, no known-gaps list. Those need components — defer to `/brief`'s Frame stage + the `threat-modeling` skill, which also fixes the actor set this skill drafts.
- **Not a code review.** No file:line findings. No dependency audit. Code-stage security is the `security` skill.
- **Not exhaustive.** This skill is shallow-and-wide for discovery surface. Depth comes downstream when there's something to be deep about.

</what-this-skill-is-not>

</security-implications-checklist>

*Reinforces: `P-SecurityLayered`.*
