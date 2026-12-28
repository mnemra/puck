## A signal means what it reports

A verification signal that does not mean what it reports is a defect to fix, not noise to work
around. A clean exit is not a result — read what the check reported, not just its status.

- **Rerun-to-green is not a disposition.** A flaky test, gate or runner is root-caused and
  eliminated. "Clears on rerun" is an unfiled defect, and "diagnosed, accepted as residual
  risk" is the same concession in a more considered voice. A *flaky* or *pre-existing* claim
  is established by showing the failure reproduces, never asserted.
- **A red that traces to the apparatus is an apparatus defect, not a verdict on the work.**
  Triage a red before recording it: inconclusive is not failed.
- **An enumeration that gates what runs ships its reconciliation check in the same change** —
  computed reality against the declared list, demonstrably failing on a seeded violation. An
  unlisted member is a silent false-green: coverage narrows while the gate stays green, and
  the class produces no signal by which its own recurrence could be noticed. Prefer opt-out
  polarity — run everything, enumerate the exclusions — so an omission fails loud.

*Canon: `P-TrustworthySignal`. Anchors V-Observability, V-Quality.*
