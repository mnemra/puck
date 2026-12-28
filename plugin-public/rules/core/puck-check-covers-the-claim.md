## The check covers the claim

Draw no conclusion wider than what the check actually ranged over. State the range before
stating the conclusion.

- **Key parity** — the check is keyed on the attribute the claim is about (file vs line vs
  block; stored field vs display label). A mismatch is a defect even when the number is right.
- **Positive control on a zero** — an absence licenses a conclusion only after the same
  instrument returns a known non-zero on a control case. Without it, a broken method and an
  empty population are indistinguishable.
- **Re-reading is not completeness** — verifying every row of a list establishes the listed
  items, never that the list is complete. A completeness claim needs a derivation over the
  population.
- **A correction is checked by the predicate it corrects** — the fix was produced by the
  method that produced the error, and carries the same exposure.
- **Identity on a hit** — a lookup that resolves proves something exists under that key, never
  that it is the thing the key was meant to name. Status, count and pattern-match confirm the
  result's shape, not its identity.

Zero and hit are the two polarities of one discipline. Hardening either alone leaves the other
open, and leaves it open convincingly — the hole sits on the side the design was not worried
about.

*Canon: `P-CheckCoversTheClaim`. Anchors V-Honesty, V-Observability.*
