---
name: "V-Security"
tier: "core-system-property"
title: "Security"
last-modified: "2026-11-02"
last-reviewed: "2026-11-02"
reviewed-by: "Peter Manahan"
statement: |
  Security is default-on, never opt-in. Security hygiene is the floor on every
  project, with no personal-project discount.
  Where a change ships without one of the layers P-SecurityLayered sets out,
  name what is deferred and either the trip-wire that adds it back or a signed,
  named acceptance: the maintainer's signature on an entry naming that layer.
  It never covers an unmet item on the closed security-floor list.
  "It's only X" is a silent concession, not a reason.
  A control whose friction reliably drives bypass has failed as security, not
  merely as usability. Fix it with a usable control, never a disabled one.
---

Default-on, never opt-in. Production-grade hygiene is the floor on every project — no personal-project discount.

Security defaults compose by layer, with each layer independently load-bearing: supply-chain (dependency review, SBOM per change), design-time (threat modeling on changes that touch trust boundaries), change-time (a security-lensed reviewer on every change that ships), runtime (layered detection — pre-commit + native repo controls + downstream verification, defense in depth). Losing any layer weakens the whole.

⛔ **REJECTED: the statement enumerating the four layers.** It read "cover four layers, each independently load-bearing: supply chain, design-time, change-time, and runtime." An enumeration of layers to cover is a directive — what to do — and the directive tier is the principle, so it belongs to P-SecurityLayered, whose statement already opens with the same four layers and did before this cut. The value keeps the axis: security is default-on, the floor is production-grade on every project, and a control whose friction drives bypass has failed as security. Nothing left the shipped corpus, because the ruling survives in P-SecurityLayered's own statement rather than only in a body. Recorded because the enumeration reads like the substance of the value rather than as a directive borrowed from beneath it, so re-adding it to the statement is the move a reader makes unprompted.

When a change ships without one of these layers because "it's only X," the value is being conceded silently. Surface it instead — name what's deferred and either the trip-wire to add it back or a signed, named acceptance. An acceptance names the layer it gives up, in an entry the maintainer signs, such as a threat model's out-of-scope entry; an entry silent on the layer accepts nothing. It never covers an unmet item on the closed security-floor list, at present the provisional list in the threat-modeling skill: that item is fixed, or the maintainer amends the floor.

**The floor limit binds a signed acceptance** (maintainer, 2026-11-02, `#4527` activity 10124). On 2026-10-22 the maintainer ruled that an unmet floor item is never carried through the Frame-exit override, and this extends that to an acceptance. This clause lands ahead of the floor's decision record, which cites it when drafted.

**The named hosting gap needs the maintainer's signature** (maintainer, 2026-11-02, `#4527` activity 10124). The 2026-10-22 question recorded it as a second exception, a hosting gap in secret detection accepted by naming it. Naming alone does not accept it; this is settled when he signs the floor's wording.

⛔ **REJECTED: the trip-wire as the only way to ship without a layer** (maintainer, 2026-10-22). A signed scope exclusion that retires a layer has no later event to fire on, and requiring a trip-wire for each retired layer would reverse the ruling that such an exclusion stands without a re-opener.

⛔ **REJECTED: leaving this value's wording alone and holding the exception in a decision record and the threat-modelling skills** (maintainer, 2026-10-22). A record below a value cannot override the value's wording, so canon would contradict the skills and conformance review would keep flagging it.

"Default-on, never opt-in" deliberately accepts a friction cost as the price of the floor. That acceptance has a limit: a control whose friction reliably drives users or agents to bypass it has failed *as security*, not merely as usability — the posture's job is the tightest control the workflow will actually keep, not the tightest control imaginable. When friction forces a bypass, the fix is a *usable* control, never a disabled one.

