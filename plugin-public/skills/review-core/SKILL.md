---
name: review-core
description: Load on every code review or implementation self-review. Shared review lens — silent-failure patterns in error handling, assertion-strength and anti-gaming audits of tests, composition-bridge checks, comment accuracy, and sibling conformance. Pair it with the stack lens where one exists (rust-review, python-review, typescript-review, svelte-review), which carries only its per-stack deltas. For a stack with no lens (shell, SQL and the rest), load it alone and say in the report that no stack lens covered the diff.
---

<review-core>

Where no stack lens exists for the diff's language, this file runs alone — say in the report that no stack
lens covered the diff.

<!-- <silent-failure> and <comment-accuracy> are adapted from the `pr-review-toolkit` plugin's
     `silent-failure-hunter` and `comment-analyzer` agents (Apache-2.0); modified: condensed, reworded,
     fixed severities and confidence bands removed. Source: `references/NOTICE.md`;
     licence text: `../../LICENSE-Apache-2.0.txt` -->

<silent-failure>

**Silent failure** — where the diff adds or changes an error path, flag the patterns that hide a failure
(the stack lens lists its forms):

- **Empty handler:** an error caught and dropped. Allowed only where a comment at the site says why
  discarding it is correct.
- **Log-and-continue:** the error is logged, then execution proceeds as if the operation succeeded.
- **Default on error:** a null, empty or default value returned on failure, so the caller cannot tell
  "not found" from "failed".
- **Optional chaining or null-coalescing that skips an operation** whose absence means something failed.
- **Fallback chains** (try A, then B, then C) with no stated reason.
- **Retry exhaustion:** the loop gives up after N attempts and nothing reports that the operation failed.
- **A mock, stub or fake reached outside test code:** that is a missing dependency, not graceful degradation.

For each handler, ask:

- Which *other* errors can this catch suppress? Name them. A broad catch over a block that can fail in
  several ways hides the ones nobody expected.
- Does the spec ask for this fallback, or did the implementer invent it?
- Does propagating from here still run cleanup and rollback (resource release, transaction rollback)?

</silent-failure>

<assertion-strength>

**Assertion strength** — audit white-box tests as their independent reviewer, not their author:

- Flag a test that passes whether or not the spec'd behaviour is correct — a vacuous test.
- If no test can fail on regression (an internal contract with no external surface a black-box layer can reach), verify the claim by reading the code, not by a green suite.
- Pin specifics — exact value, error variant or rendered output, ordering or state — never a bare existence or truthy check where the spec names a value.
- A test name traces to a spec requirement; an orphan test is noise.
- **Grade the implementer's red commit** — the failing tests committed before the code — against the spec, and diff it against green: an assertion that changed between them is the one to read first. Where the implementer could not commit and reported the red run with "no red commit", grade that report instead. No red commit and no such report on a non-trivial surface is a finding, and so is a spec-stated invariant tested only by example; a parser, validator or security boundary tested only by example is a finding whether or not the spec states an invariant. Where the implementer's report shape declares a "Lens loaded" line, read it: a missing line, a lens wrong for the diff's language, or "none resolved" where a stack lens exists is a finding.
- Where a wired gate's run covers the diff, a surviving mutant with neither a fix nor an equivalence justification is a finding (`dev-loop`'s `<mutation>`). On a surface in the starting reach, report "no run reported" when the implementer's report carries none; a coverage figure is not a substitute.
- A parallel test-only constructor (`#[cfg(test)]`, `#[doc(hidden)]`, `from_x_test_support`) or a per-test infrastructure boot is a **design** finding, not a test finding: the dependency should be injected and the type reachable through its production path.

</assertion-strength>

<anti-gaming>

**Anti-gaming audit** — diff the tests against the parent commit, not the final state (the stack lens lists its idioms):

- **Deletion / suppression:** tests removed, or neutered by the stack's skip/ignore idiom, an early `return` or a commented-out body. A shrinking test surface beside a feature change is a red flag.
- **Assertion relaxation:** a matcher weakened to turn red green — exact equality → contains/approx, a tight bound → a loosened one.
- **Tautology insertion:** an assert that cannot fail — a value against itself, or a mock returning exactly what it was told to return.
- **Red → green:** confirm the *implementation* turned it green, not a change to the test. If both changed in the green-phase commit, scrutinize the test delta.

</anti-gaming>

<composition>

- Failure modes are named in an inline comment where they live; a bare `TODO` is not a composition artifact.
- A new config file, schema, public interface or exported type names its contract in a doc comment, doc page or ADR.

</composition>

<comment-accuracy>

A comment's presence is checked by `<composition>`. Here, check that every comment the diff adds or
touches is **true to the code**:

- Documented parameters, return values and error conditions match the signature and what the code does.
- Every name a comment references still exists. A rename leaves the old name behind in comments that
  nothing compiles.
- A `TODO` or `FIXME` whose work the diff already did is stale: flag it for removal.
- A comment that restates the code adds nothing: flag it for removal, saying so. One that states intent,
  a constraint or a failure mode stays, and so does a doc comment the stack lens requires on a public item.

</comment-accuracy>

<sibling-conformance>

When a change adds a command, flag, file layout, schema field or error shape, **check what its
siblings already do**. A divergence is a finding unless the diff states why in one sentence.

- **Name the sibling you compared against.** "This is inconsistent" without a named comparator is
  not a finding — it is an impression. Cite the specific existing member whose shape this one
  departs from.
- Divergence carries the burden of proof; matching carries none. The author does not have to argue
  for consistency, only against it.
- ⚠ **The failure is cumulative and every step of it looks reasonable.** Nobody adds an exception
  table on purpose; it is what ten locally-defensible calls produce. So flag the *first* divergence,
  where the cost is one sentence, not the tenth, where no reader holds the rule any more.
- **Legitimate reasons exist and are short to state**: the two cases are genuinely unlike; a
  *measured* performance requirement earns the hot path a different shape; converging costs more
  than the confusion it removes. ⛔ An *unmeasured* performance claim is the usual way this
  exception gets taken without being earned — ask for the number.
- ⚠ Uniform *form* over divergent *content* is its own defect, not a fix: two artifacts that look
  alike but mean different things remove the signal that would have made the difference visible.

</sibling-conformance>

</review-core>
