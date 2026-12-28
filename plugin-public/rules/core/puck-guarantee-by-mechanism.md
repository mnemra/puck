## Guarantee by mechanism

Enforce a guarantee with something that fails loudly when violated — test, schema constraint,
lint, hook, type. Never with a convention a future reader must recall.

- Silent-failure class (no error, no warning, no signal): structuralize on FIRST sighting.
  "Has this happened enough to be worth fixing?" is unanswerable for that class by construction.
- Mechanism over convention, not over judgment. Where a violation can be computed, enforce it;
  a taste or intent call stays a reviewed judgment.
- **A deferral names what mechanically fires it, or it is parked — not deferred.** Three
  outcomes, and only the middle one is free: no mechanism at all (invalid — do the work now or
  build the detector), self-announcing (the need cannot arise unasked, so no detector is
  needed), or human-noticed on a stated cadence (valid only when relabelled *parked*, with the
  cadence named). The failure is a trip-wire that is named but unfireable — "revisit when
  the first `unsafe` block appears" with nothing scanning for `unsafe`. It reads as handled and
  silently no-ops, so the rule is absent at the exact moment it was meant to arrive.

*Canon: `P-GuaranteeByMechanism`, rule DF1 from `P-Defer`. Anchors V-Quality, V-Observability.*
