---
name: verify-work
description: Load after a build's deliveries have landed, to check the work against what was promised — "verify the work", "did this deliver the intent". Lead-only. Traces each intent or brief success claim to a requirement and a test, confirms the real run happened and was seen, and reports which checks actually ran. Not agent-verify, which is the discipline every agent holds against its own unverified claims.
argument-hint: "<locked spec path>"
---

<verify-work>

Checks landed work against what was promised, not only against what the spec required. A requirement can narrow a promise on the way down, and then every test, review and green passes against the narrowed text. `agent-verify` is the other thing: an agent's discipline against its own unverified claims. Load it for the claims in this report; nothing here restates it.

<inputs>

The locked intake at its tag (`git show brief/<slug>/intent-locked:<path>`), any product brief it serves, the spec set, the plan wherever the hand-over says it lives, and the landed trunk. An intake with no tag is read at the trunk, the one the spec's Purpose names, and reported `unpinned`. No intake at all: the claims come from the spec's Purpose, and the report says that source already passed through the spec.

**Staleness, per spec file.** `git hash-object <path>` on the tree under verification against that path's pinned blob in the plan's `specs:` list (with no plan, the blob at its lock tag): unequal or absent is `stale`, equal is `fresh`, and no pin to compare is `unpinned`. A stale member cannot pass: the work was built from other text. An unpinned one can, and the verdict line says `passed (unpinned)`: the trace ran on the current text, and nothing shows the work was built from it.

**`fresh` means the plan read this text, never that earlier work matches it.** Where the pin moved during the build (`git log -p -- <plan>`), each requirement id changed between pins needs a task landed after the change.

**Anything planned and not landed: verdict `pending`,** naming what landed and what is outstanding, and stop. Verifying the landed subset reads as verifying the whole.

</inputs>

<trace>

⚠ **Unenforced prose until a tool computes it.** Review without these steps has missed this class, so a prose judgment does not count: the table is the result.

**Dispatch Cerberus,** never an agent that built the work, with this section pasted and the claims pasted verbatim (its git scope has no `show`, and a claim retyped is a claim paraphrased). The table is the deliverable, not findings, so its confidence filter does not apply and every row is reported. No build or test runs on this dispatch. One row per claim:

| Claim, verbatim | Observable it promises | `R-N` | Test | Observable the test checks | Status |
|---|---|---|---|---|---|

1. **The claims:** every line under the intake's `## Success criteria`, `## Hard constraints` and `## Non-goals`, its Read-back answer on what must stay as it is, and each promise in the product brief, as pasted. A paraphrase is where narrowing hides. Each promise word the Read-back lists is a row too, its stated meaning the claim, and its uses in requirements and tests are checked against that meaning. Zero claims is `upstream`, never a vacuous pass.
2. **Write what each claim promises,** as something an outside observer sees.
3. **Find the requirement that delivers it.** None: `no requirement`.
4. **Find the test, read its assertions, and write what it observes.** None: `no test`.
5. **Compare the two observables, then try to break the route:** write one situation where the test passes and the claim is false. Claim "notes survive a restart", test "a written note reads back as a row": a store emptied at restart passes the test and breaks the claim. Writable: `narrowed`, naming whether the requirement or only the test fell short. Not writable: say why in the row.
6. **Status is `routed` only when** the row has a requirement and a test and step 5 found no such situation. A test that passes while the feature is wired off or behind a toggle at its default is `off`, not `routed`: that test does not show the claim holds for anyone.

**Read the result yourself.** Row count equals claim count; each claim cell appears verbatim in the source; each `R-N` and test path resolves. A missing row is a claim with no route.

**Then the requirements.** Every `R-N` a planned member defines (`grep -ho '^- \*\*R-[0-9]\+' <paths>`, nonzero, or the spec's own notation) is cited by a landed task or a `D<N>` row, or sits under `## Not covered` with its reason, accepted only where the build reported it or the user ruled it. A requirement left off the plan otherwise reads as absent, not incomplete.

**The fix depends on the row.** `no requirement`, or a requirement that narrowed: the spec is wrong and goes to its owner with the text you recommend. `no test`, or only the test narrowed: a unit test goes to the implementer, written from the requirement; an edge test to Glitch, written from the claim's sentence alone, because a test derived from the spec inherits the spec's reading.

</trace>

<real-run>

For each delivery, read its `Real run:` line: `git log --grep='^Real run:' <base>..<head>`, and the task record. Run the grep on a range known to hold one before you trust an empty result.

- **No line, or a green suite or exit code where what was seen belongs: `not seen`.** Never assume it from the landing.
- **The spec's `## First real run`:** a line of kind `real` covering its `R-N` on its input, with Bolt's runbook walk on record and an `approved:` field whose answer you open where it says. No field, or no answer there: `not seen`. Where the spec says `None:`, report that reason.
- **List what is still off behind a toggle,** so "delivered" is not read wider than it is. Each item ties to its `off` row, or is a finding: nothing on this list passes silently.

Do not run real data yourself to fill the gap: the first run is the user's to approve.

</real-run>

<checks>

**Report what ran, not what should have:** check · command · tree · exit code · where you read the output. The rows are the full gate, the narrow tests, Cerberus and Warden per delivery with rounds and open findings, and mutation.

- **No record: `not run`.** A green on another tree does not carry, and a narrow tier never goes under the gate's name.
- **The full gate with no record on the landed tree:** run it once, before the verdict.
- **Mutation:** where no gate is wired, write `none run`. Never report it as in force.
- **Do not re-run reviews;** read their results.

</checks>

<verdict>

Decide it; one of:

- **`passed`** — every row `routed`, every `R-N` accounted for, every member `fresh` or labelled `unpinned`, real runs seen, the gate ran on this tree, no hold in the plan.
- **`pending`** — deliveries outstanding, a hold remains, a row is `off`, or a real run has not happened yet.
- **`failed`** — the fix is in the work. Name the rows; back to `build`.
- **`upstream`** — the route breaks in the spec, Frame or intake. Name the layer and recommend the text to its owner; the user sees it at that layer's gate, or at once where the fix changes what the user asked for.

Report the verdict, the table, the real-run findings and the checks to whoever dispatched you, and put the verdict line on the project's task record. Git and the plan hold the pins, so nothing else is written.

</verdict>

</verify-work>

*Reinforces: `P-CheckCoversTheClaim`, `P-HeterogeneousReviewers`, `P-TrustworthySignal`.*
