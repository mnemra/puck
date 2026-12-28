---
name: "P-MainProtected"
anchors: ["V-Reversibility", "V-Quality"]
last-modified: "2026-09-04"
last-reviewed: null
reviewed-by: null
statement: |
  Main is protected: a pull request plus CI is the gate every change passes.
  Direct push to main is disabled in repo settings, and merge mode is
  constrained to keep main linear and CI-validated.
  A control reporting that its rule was bypassed — a bypassed-rule-violation
  warning — is a hard stop, not a note to surface later. Auto-merge on green
  is allowed only where the diff already passed the human gate before the pull
  request was opened.
  This binds a repo with a remote main branch under protection. A repo with no
  remote yet follows its own workflow rules, and the gate applies the moment a
  remote exists.
---

Main is protected. PR plus CI is the gate every change passes. (Anchors V-Reversibility, V-Quality.)

**Why.** CI must run before code reaches main. Direct pushes — even with server-side bypass — skip the gate the protection rule exists to enforce. Bypass warnings are a hard stop, not a footnote.

**How it shows up.** Repo settings disable direct push to main. Merge mode is constrained to preserve a clean history. The main branch maintains linear, CI-validated state. Auto-merge on green is allowed only when the diff has already passed the human gate before PR creation.

**Scope.** This principle binds repositories with a remote main branch under protection; a repository with no remote yet follows its own workflow rules, and the gate applies the moment a remote exists.

**⚠ Open, not ruled: the scope clause names an event and no mechanism that fires on it.** *"The gate applies the moment a remote exists"* is satisfied by adding a remote — an ordinary local operation that raises no signal, passes no gate, and is not distinguishable after the fact from a repository that always had one. Under `P-Defer` DF1 that leaves three outcomes and this item currently picks none of them: build the detector, establish that the trigger is self-announcing, or relabel the scope clause **parked** and name the cadence that resurfaces it. The same clause decides a second question — whether this principle binds a repository with no remote at all, or binds it with whatever enforcement carrier that topology supports. As written it says the first: such a repository is outside the principle until a remote appears. ⛔ Recorded as open rather than resolved because all three DF1 outcomes and both readings change what the principle governs, and because the failure is silent: a repository whose remote arrives unnoticed is one this principle does not reach, with nothing reporting the gap.

**Anti-example.** Treating "bypassed rule violations" output as a note to surface later. Pushing directly to main "just this once" because the change feels small.
