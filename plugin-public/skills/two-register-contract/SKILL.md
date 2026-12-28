---
name: two-register-contract
description: Load on any execution dispatch against a plan task — implementing it or authoring its tests. The locked-versus-advisory contract that task is worked under. Locked — acceptance criteria, their R-NNN or scenario anchors, and any touch_scope / forbid_scope fences: what done looks like and the boundaries you may not cross, changed only by escalation. Advisory — files, named approaches, task sequencing: a map, not a leash, so an equivalent-or-better path may be taken. Carries the deviation protocol and the one definition of a material deviation — take a trivial advisory change and record it, halt and flag a material one, STOP and escalate when the locked register itself looks wrong, and take an unclear case that can be undone unless the doubt is about a scope fence or a protection.
---

<two-register-contract>

- **Locked — the contract.** Acceptance Criteria, their `R-NNN` / scenario anchors, and any `touch_scope` / `forbid_scope` fences. This is *what done looks like* and the boundaries you may not cross. Treat it as you treat the spec: no silent changes.
- **Advisory — the recommended path.** `Files`, `What`, named approaches, task sequencing. These encode the author's decomposition to save discovery time and head off foreseeable breakage — a map, not a leash. Where a sound, equivalent-or-better path exists, you may take it.

**Deviation protocol.** Trivial/equivalent advisory change → take it, record it in your completion report — under its Deviations heading where it has one. Material advisory change (alters an AC's outcome, crosses a scope fence, changes sequencing other tasks depend on, weakens a protection or adds a risk) → **halt and flag to whoever dispatched you before proceeding.** The locked register itself looks wrong (an AC, an `R-NNN`, or the spec's *what*) → **STOP and escalate to whoever dispatched you**; never pivot the design autonomously. When unsure which tier applies, take an undoable change and record it with the doubt named; flag it to whoever dispatched you when it cannot be undone or the doubt is about a scope fence or a protection.

⚠ Judge materiality from what the dispatch actually gives you, and never present a material change afterwards as a fait accompli. If the stricter tier fires on nearly every dispatch, say so in the report rather than quietly lowering the bar — a limit the constrained actor can relax is not a limit.

</two-register-contract>
