---
name: "P-LeastAuthority"
anchors: ["V-Security"]
last-modified: "2026-09-04"
last-reviewed: null
reviewed-by: null
statement: |
  A component, agent or credential holds the minimum standing authority its
  role requires.
  Scope a credential to the operations its role performs and no more —
  short-lived rather than account-wide, and revocable. An agent's declared
  capability matches what its task requires; capability above that is
  over-authority, not convenience.
  An elevation names the event that ends it. Where no ending event is named
  the grant is already standing capability, and nothing will notice it
  outlived the need.
  Reversibility buys no authority: being able to undo a mistake is not a
  reason to hold the capability that makes it.
  The cue is a task you cannot complete within the authority you hold. That
  is raised with what it blocked, never solved by taking more.
---

A component, agent, or credential holds the minimum standing authority its role requires. (Anchors V-Security.)

**Why.** Least privilege is the field's most-cited security-design principle (Saltzer & Schroeder 1975 — "every program and every user of the system should operate using the least set of privileges necessary to complete the job"; carried into NIST SP 800-53 AC-6 and the OWASP secure-design canon). The workspace already practiced it but had not named it: this is **P-MinBlastRadius applied to authority.** P-MinBlastRadius bounds how far a *change* reaches; P-LeastAuthority bounds how much *authority* a component holds. They are the same discipline on two axes — change-isolation and authority-isolation — and only the change axis had been named. Standing authority is a propagation surface the way a dependency is: the blast radius of a compromised or mis-driven component is proportional to the authority it holds when nothing is going wrong, so the design default is to hold the least authority the role's job requires.

**How it shows up.** Elevation is scoped and temporary. A credential is scoped to the operations its role performs and no more, short-lived rather than account-wide, and revocable; an agent's command scope declares the capability its task requires, and capability above that scope is over-authority, not convenience. When a role needs more authority for a bounded window, the grant carries the named event that ends it — without that event named, the grant has already hardened into standing capability that outlives the need. G-0016 (unattended GitHub credential) is the principle's first specialization: it replaces an account-wide key with scoped, short-lived, revocable app-installation tokens — the smallest-authority credential the automation loop can run on, adding a permission only when a loop actually touches it. G-0016 already specializes P-SecurityLayered at the automation trust boundary; it specializes P-LeastAuthority on the authority axis (constraint edge added in the same change).

**The cue is an agent blocked by its own scope.** The reachable-but-forbidden action is the moment this principle is load-bearing and the moment it is cheapest to violate: the capability is usually one flag, one broader tool, or one disabled guard away. A task that cannot be completed within the authority held is raised with what was blocked and why; taking the authority instead resolves the blockage and destroys the signal that the scope was wrong (`P-RaiseDontImprovise`).

**Anti-example.** A single account-wide credential held permanently for convenience when the task needs one repo's write scope for one operation. An agent granted broad Bash for a task that touches three files. Treating "the damage is reversible" as a reason to hold standing authority — reversibility lowers the cost of a mistake, it does not license holding authority the role does not need.
