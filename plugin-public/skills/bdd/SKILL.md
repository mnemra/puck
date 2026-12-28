---
name: bdd
description: Load when writing, planning or reviewing tests in Rust, Python or TypeScript — an implementer's red/green unit tests and property tests, a test engineer's black-box edge tests against a built CLI, server or browser UI, or a review of either's assertions. Given/When/Then as a discipline, not a framework — scenario naming and spec trace, what belongs in a unit test versus an edge test, each way in covered once, the edge test's form per repository (Python stdlib through uv for a binary or a server, Playwright TypeScript for a browser page), failing when the binary is missing, the bar for test code, and generated expectations. Per-language patterns in references/rust.md, python.md and typescript.md.
---

<scope>
Given/When/Then is a discipline — spec-first, behaviour named in the domain's terms — not a framework. It
covers two kinds of test with two authors:

| | Unit test | Edge test |
|---|---|---|
| Author | the implementer (Forge), red then green | the test engineer (Glitch), from a test plan |
| When | before the code it tests, in the same task | after the build |
| Drives | the code's own API, in-process | the built executable or running server, from outside |
| Covers | edge cases and error conditions, in depth | each way in, once |

The per-language patterns live in `references/`, named at the step that needs them below.
</scope>

<scenarios>
**Every test is one scenario, traced to the spec requirement or acceptance criterion it checks.**

- **Name the test for the behaviour, in the domain's terms**: `rejects_record_without_name`, not
  `test_parse_3`. Put the requirement id in the name or a comment; an orphan test asserts something
  nobody agreed to.
- **Carry Given/When/Then as comments in the body** where the repository has no scenario syntax. That is
  the default, and it costs no dependency:

  ```text
  # Given a store with no records
  # When `myapp record list --json` runs
  # Then it exits 0 and prints []
  ```

- **One scenario per test function, no ordering dependencies.** Any test runs alone and in any order; a
  suite that passes only in file order asserts on the runner.
- **A Gherkin runner (pytest-bdd, playwright-bdd, cucumber) only where the repository already uses one.**
  Adding one is a dependency decision wearing a methodology's clothes. ⚠ A `.feature` file earns its runner
  only when the people reading the test plan read `.feature` files. Where the repository uses pytest-bdd,
  read `references/python.md`, *pytest-bdd*.
</scenarios>

<unit-tests>
**The implementer writes the unit tests, red then green.** Write the failing test first, run it and see it
fail on the behavioural assertion the spec names, then write the code that turns it green. A test that
errors before its assertion runs is a wrong-reason red, not a red. The code reviewer (Cerberus) then
reviews the assertions — their strength and whether they could be gamed — not merely that tests exist.

- **Edge cases and error conditions live here**, not in edge tests: each required field missing on its
  own, wrong types, out-of-range and boundary values, empty results, a missing id, duplicates, repeated
  operations where idempotency is claimed, concurrent calls where safety is claimed — and every error
  variant the code can return, matched by variant, not by "it failed".
- **Assert a property where the code has an invariant** — parsers, validators, encoders, anything with a
  round trip, an ordering or a "never panics" claim. A property is hard to game: it holds over inputs the
  author did not pick, so code shaped to pass chosen examples fails it. On critical logic (parsers,
  validators, security boundaries) the assertion is a property, not a single worked example. Use the
  property framework the repository already has (proptest, hypothesis, fast-check); where it has none, a
  seeded loop over generated input in plain std is the default.
- **Assert at the strength the spec mandates.** Where the spec names a value, assert that value:

  - Write: `assert_eq!(err, Error::MissingField("name"))`
  - Not: `assert!(result.is_err())` — it passes on every wrong error too.

**Before writing the first unit test, read the reference for the repository's language** —
`references/rust.md`, `references/python.md` or `references/typescript.md`, section *Unit tests*.
</unit-tests>

<edge-tests>
**The test engineer writes edge tests from a test plan derived from the spec, after the build, against the
built executable or running server.** They are black-box: drive only the external boundary — argv,
environment and stdin in, exit code, stdout, stderr and files out; an HTTP request in, status and body
out; a browser in, the rendered page out. ⛔ Never import, call or reimplement the product's code.

**An edge test covers each way in once, not each input:**

- every command, subcommand or endpoint, once, on realistic input;
- each error class once, at the surface — its exit code or HTTP status — not each cause of it;
- each route's access check once;
- the output format at the boundary — JSON shape, or exact text where the spec mandates it.

⚠ An edge case found while writing the plan goes to the unit-test list, not into a second edge test. A
fifth edge test on the same command is a unit test written at the wrong layer, where it is slower and
says less about which line broke.

- **It fails when the artifact is missing — never skips, never passes.** Resolve the binary from one
  environment variable or a fixed build-output path. Before any test runs, check it exists, is
  executable and answers a liveness probe (`--help` exits 0), and fail with a message naming the variable.
  ⚠ The silent routes: a `skip` when the binary is absent reports green, and a runner that exits with a
  "no tests ran" code (Python's `unittest` exits 5) can be read as benign by a wrapper. The guard passes
  only when the run exits non-zero, names the binary, and reports no test passed or skipped.
- **Fresh state per test**: its own temporary directory, port and data, built by code. A tree that is
  "this layout plus one odd thing" is built per test, not committed as a fixture.
- **No fixed sleeps.** Poll for the condition against a timeout.
- **One runner per repository's edge suite where possible.** Where the plan's rows are split across two
  runners, add a check that the union of their test ids covers every plan id; a row dropped from both
  otherwise reads as green.
</edge-tests>

<edge-form>
**Choose the edge test's form by what the test drives, in every repository, whatever its language — then
read the reference it names before the first test.** This is canon P-TDDPairs: the edge form is not chosen
per repository language, and a repository with no other Python is not a reason to write the edge test in
its own language.

| # | The edge test drives | Form | Read |
|---|---|---|---|
| 1 | a page in a browser | Playwright TypeScript, `retries: 0`, against the built server. Playwright is a dependency: where the repository does not carry it, ask whoever dispatched you to have it added, with name, version and purpose | `references/typescript.md`, *Edge tests* |
| 2 | a binary (argv, stdin, files) or a server over its protocol (HTTP, stdio) | Python stdlib `unittest` + `subprocess`, run with `uv run --no-config --no-project --python <managed 3.12 path>` (path source and reasons: `references/python.md`), PEP 723 inline header; uv is the only Python prerequisite | `references/python.md`, *Edge tests*; *HTTP and stdio surfaces* for a server or a stdio protocol |
| 3 | neither (a library with no binary or server) | ask whoever dispatched you | — |

A web app's REST endpoints are a surface like any other: they follow row 2, not row 1, which covers the
browser page only. ⛔ Never pick a harness by habit, and never write an edge test in Rust: there is no Rust
edge form and no `tests/*.rs` integration-test binary. ⚠ "Match the existing harness" picks the runner
within a form, not the form: a repository whose existing integration tests are Rust still gets its next
edge test in Python. An existing Rust suite moves, into the module or into the Python edge suite, when a
change already touches it, never in a sweep. The rule for a third-party package in a Python edge test is in
`references/python.md`, *Edge tests*.
</edge-form>

<test-code-bar>
**Test code has a lower bar than product code** — in language (the edge test's Python is required in any
repository, not merely allowed), strictness and style (repetition, long functions and panicking accessors are
fine). **Three things hold:**

1. **A test can fail.** See it fail — red before green, a seeded defect, or the missing-binary run —
   before trusting its green. An assertion inside a branch that never runs, or a bare `except` around
   the assertion, cannot fail.
2. **It asserts what the spec mandates, at that strength.** Weaker passes on wrong output. Stronger than
   the spec — pinning wording the spec leaves open — breaks on a change the spec allows.
3. **It never carries a real secret.** Use made-up tokens and keys generated per run. A committed test
   key that trips a secret scanner is fixed in the fixture, never by filtering the scanner.

⛔ **Never weaken or delete an assertion to make a test pass.** A red is the suite reporting something;
report what it reports, and leave the disposition to whoever dispatched you.
</test-code-bar>

<expectations>
**An agent-written edge test never lands with expectations generated by an overwrite or snapshot mode —
`TRYCMD=overwrite`, `cargo insta accept`, Playwright `--update-snapshots`, `jest -u` — unless the generated
diff was reviewed against the spec, or an independent spec-derived check covers the same output.** A
generated expectation records what the code does, so it agrees with the bug it was meant to catch.
⚠ Where the repository uses such a tool (`TRYCMD` and `cargo insta` belong to an existing Rust suite, which
moves to Python when a change touches it), make the runner refuse the overwrite mode itself (for example,
assert the variable is unset), so the guard travels with the test rather than with whoever runs it. The
guard and the per-tool patterns: `references/typescript.md`, *Generated expectations*; for an existing Rust
suite, `references/rust.md`, *Generated expectations*.
</expectations>

<dependencies>
**Plain std and stdlib are the default; never add a test dependency to make a scenario reachable.** Every
framework this skill and its references name — pytest, pytest-bdd, hypothesis, proptest,
trycmd, insta, fast-check, Playwright — applies where the repository already uses it, and is otherwise a
dependency under the `dev-loop` skill's `<dependencies>`: the implementer decides and reports it, and the
edge-test author asks whoever dispatched it for a manifest addition.
</dependencies>
