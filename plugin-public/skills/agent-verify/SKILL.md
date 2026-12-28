---
name: agent-verify
description: Load before claiming anything is done (marking a task complete, reporting `success` or `done_with_concerns`, relaying a completion as done) and before accepting another agent's completion report. No completion claim without verification run fresh in this session; commits inside an open worktree stay free. Covers trusted reports, synthetic-only runs, empty matches read as absence, and truncated output read as the whole answer. A discipline, not a command.
---

<!-- Adapted in part from claude-devkit's verification-before-completion skill (Ian Murphy, MIT), which
     credits the superpowers plugin by Jesse Vincent (MIT). Source and licence: `references/NOTICE.md` -->

<verify>

**Rule:** No completion claims without fresh verification evidence.

Before marking a task as done, reporting success, or moving to the next step:

1. **Identify** — List every claim you're about to make. Surface implicit claims: "tests pass" means which tests? All of them?
2. **Run** — Execute the verification command NOW. Not from memory, not from a previous run. Full suite, not a subset.
3. **Read** — Read the complete output: exit code, failure count, warnings. Not just the summary line.
4. **Verify** — Does the output support each claim from step 1? If any claim is unsupported, go back to step 2.
5. **Report** — State completion citing evidence. "All 47 tests pass (exit code 0)" not "tests pass."

If the command hasn't run in this session, you cannot claim it passes.

<evidence>

| Claim | Required evidence | Not sufficient |
|-------|-------------------|----------------|
| Tests pass | Test command output showing 0 failures, exit code 0 | "should pass", previous run |
| Build succeeds | Build command exit 0 | Linter passing, "looks right" |
| Bug fixed | Reproduction case now produces expected behavior | "code changed, should work" |
| No regressions | Full test suite passes (not just new tests) | Subset run, extrapolation |
| Feature works | Demonstrated behavior matching acceptance criteria | "I implemented it" |
| Linter clean | Linter output showing 0 errors | Partial run |
| Code change ready to claim done | Tests + build + lint + type check all pass | Any single check alone |
| Performance improved | Before and after measurements with methodology | "Should be faster" |

</evidence>

<rationalizations>

Common ways agents convince themselves to skip verification. If you catch yourself thinking any of these, stop and run the command.

| Rationalization | Why it fails | Do this instead |
|----------------|--------------|-----------------|
| "I just ran tests a minute ago" | You changed code since then | Run them again |
| "This change is too small to break anything" | Small changes cause big failures | Run the verification |
| "The tests are slow, I'll skip them" | Skipped tests are unverified claims | Run them, or state "tests not run due to time" |
| "I saw the output scroll by" | Scrolling past is not reading | Read the actual results |
| "The important tests pass" | Partial verification = partial claim | Run all tests or scope your claim |
| "It compiled, so it works" | Compilation proves syntax, not behavior | Run behavioral tests |
| "I'll fix that test later" | A failing test means tests don't pass | Fix it now or state the failure |
| "That failure is flaky / pre-existing" | Prove it — show it fails on the base branch too | Verify the flake claim |
| "The flake is fixed — the rate is zero now" | A test weakened until it cannot fail also zeroes the rate | Prove the test still fails on a seeded reintroduction of its defect (P-TrustworthySignal) |

</rationalizations>

<red-flags>

If you're about to write any of these, run the verification first.

- "should", "probably", "seems to"
- "Done!", "Fixed!", "All good!"
- "I'm confident this works"
- "It looks correct"
- "Tests were passing earlier"
- "This is a safe change"
- Moving to the next task without checking the current one

</red-flags>

<key-patterns>

**After bug fixes:** Reproduce the bug (see the failure) → apply fix → run reproduction case (see success) → run full suite (no regressions) → claim.

**After writing tests (TDD):** Write test → run it, watch it FAIL → write implementation → run it, watch it PASS → run full suite → claim.

**Before claiming a code change done:** Run full test suite + build + lint + type check. All pass with exit code 0? Claim it. Any fail? Fix first, restart from test suite. A work-in-progress commit inside an open worktree claims nothing and needs none of this.

**Before claiming any other deliverable done** — a spec, plan, verdict, findings or draft: each claim it makes needs fresh evidence for that claim, run this session. No build or test suite is implied.

</key-patterns>

<agent-verification>

When an agent reports success, don't trust it at face value. Check the diff, run verification independently, confirm the actual state. "Agent said it worked" is not evidence.

</agent-verification>

<real-data-and-sampling>

**Verify new tooling against real internal data, and report the result as one sample.** Run it against the live corpus, database or artifact, not only a synthetic fixture. State a rate against its sample ("X% of *this* corpus"), never as a universal rate.

Anti-example: a tool smoke-tested only on a fixture ships a real-data defect; a failure rate measured on one workspace is reported as the general case.

</real-data-and-sampling>

<absence-is-not-evidence>

**Never report an absence from a pattern match.** A grep/regex that finds nothing has two indistinguishable readings — *the thing is not there*, or *my pattern does not describe the thing*. The second is far more common, and it fails **silently and always toward "absent,"** which is the direction that reads as a clean result.

**Instead: anchor on structure, and print the line you actually found.** Find a deterministic landmark (a header line, a delimiter, a known field) and report the content at the offset you care about. A wrong anchor then shows up as visibly wrong content instead of as a confident zero. Report counts alongside the file set they were measured over, and report anything the anchor could not resolve as **inconclusive** — never fold it into the "absent" bucket.

Example: `grep '^Hi '` matched nothing against letters that write `Hi,`, and `--include=letter.md` skipped the `letter-v2.md` variants, so both the count and its denominator were wrong. Anchoring on a known header line and printing the next non-empty line resolved both.

When the evidence for a claim is that a search came back empty, the search itself is the thing to verify first.

</absence-is-not-evidence>

<persisted-result-is-unread>

**A tool result that got persisted to a file for size means the query ran and you did NOT read it. Re-query narrowly — never proceed on the preview.**

When output exceeds the inline limit, the harness writes the full result to a file and shows a truncated preview. The preview is a **prefix**, not a summary: it is the first N bytes, chosen by size, with no regard for where the answer sits. Reasoning from it silently substitutes *"the first part of the answer"* for *"the answer"* — and the substitution leaves no trace, because a prefix reads exactly like a complete short result.

**The fix is to re-run the query scoped tightly enough to return inline** — add a filter, a path restriction, a field selection, a count — rather than reading the persisted file wholesale (which floods context) or inferring from the preview (which is the defect). If the full file genuinely must be consumed, read it in bounded ranges and say so.

**This is `<absence-is-not-evidence>` one step removed.** There, an empty result was read as *the thing is not there*. Here, a truncated result is read as *this is what there is*. Both fail silently and both fail toward a confident, clean-looking answer.

</persisted-result-is-unread>

</verify>
