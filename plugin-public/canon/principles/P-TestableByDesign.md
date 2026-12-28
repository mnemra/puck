---
name: "P-TestableByDesign"
anchors: ["V-Quality", "V-Maintainability"]
last-modified: "2026-09-04"
last-reviewed: null
reviewed-by: null
statement: |
  Testability is decided at architecture and specification time, not while
  writing tests.
  A component receives its collaborators as constructor arguments; a seam is
  an exception a design justifies and names.
  Inject only what needs it — a collaborator with no testability or swap value
  is not injected.
  Drive an injected dependency real in the test, and substitute a controllable
  double only at a true system boundary — a database, the network, the wall
  clock — never per internal collaborator.
  A hidden test-only constructor signals under-injection; a test that mocks
  internal collaborators signals over-mocking.
  A specification answers how the behaviour is verified without booting the
  world, naming the observable behaviour and the injection seams.
  Where the spec named no seam and the component cannot be exercised without
  booting the world, raise it; do not bolt on a test-only constructor.
---

Testability is a design property decided at architecture and specification time, not a test-writing afterthought. (Anchors V-Quality, V-Maintainability.)

**Why.** Deferring testability is paid back later at interest. A component that constructs or boots its own collaborators (a database engine, an HTTP client, a clock, an embedded server) cannot be exercised in a test without reproducing that heavy setup, which forces a concession: a test-only constructor bolted onto the production type (an artificial seam that exists only for tests), or per-test infrastructure boots (slow, flaky — the very cost P-TrustworthySignal then fights). Both are symptoms of a dependency that should have been *injected*. The design default is therefore dependency injection: a component receives its collaborators as constructor arguments, so production and tests build it through the **same** path and the test drives the **real** code, not a stand-in. Not universal — some collaborators genuinely need a seam (a process-global, an embedded server that cannot be handed in) — but a seam is the exception a design justifies and names, not the reflex; reach for injection first. Injection is the default, but the reflex has its own anti-patterns and the disciplines below hold them off. First, inject only what needs it: a collaborator injected for no testability or swap value buys nothing and costs constructor bloat and pass-through indirection — the shallow-module and pass-through-variable smells (Ousterhout), and the test-induced design damage (DHH) of indirection that exists only to satisfy tests. Second, drive the injected dependency real in the test, or substitute a controllable double only at the true system boundary (a database, the network, the wall clock) — not per internal collaborator, since injecting everything so tests can mock everything produces interaction tests coupled to implementation structure, the opposite of the test driving the real code.

The injection seam is not a new seam concept: it is usually the **same structural lever** the canon already names — the change-isolation seam of P-MinBlastRadius (Feathers) and the stable contract seam of P-LockContract. A dependency injected behind a stable contract serves every one of those ends at once: the change lands behind it, the implementation swaps behind it, and the test drives through it. This principle adds the *testability* claim on that shared lever, and is the design-side complement to P-TDDPairs (who writes the test) and P-TrustworthySignal (no flaky infrastructure): design so the test *can* drive the real path cheaply and deterministically.

**How it shows up.** At architecture time, components are structured to *take* their infrastructure rather than own it — the composition root boots and owns the engine/pool/client and injects it downward, so leaf types are pure adapters over their dependencies. At specification time, "how is this verified without booting the world?" is a question the spec answers: it names the observable behavior and the injection seams that make it testable, rather than leaving the implementer to discover there is no seam. In implementation, a single constructor takes the injected dependency (`new(pool)`) and there is no parallel `#[cfg(test)]` / `#[doc(hidden)]` / `from_x_test_support` constructor — the appearance of one is the tripwire that the type should have injected the dependency instead. Tripwires bracket this principle from opposite sides: a hidden test-only constructor signals under-injection; a test that mocks internal collaborators rather than driving them signals injection used to over-mock. Agents default to both, so the seam decision and the boundary-only-mock rule are specified, not left to the implementer.

⚠ **The statement's closing clause — spec named no seam, component cannot be exercised without booting the world, raise it — was added on 2026-09-04 as this rule's cue.** It rules nothing new: the anti-example below is exactly that situation, and the forbidden move is the one taken there. What was missing was a sentence that fires at the moment the implementer meets it, which is where the rule is actually broken rather than where it is stated.

⛔ **REJECTED: the test-only constructor as an acceptable seam.** It is the move an implementer reaches for the moment a component cannot be built in a test, and it looks like a small local accommodation. It is not a seam — it is a second construction path that production never exercises, so the test drives a value the real system never builds, and the design defect it was covering stays uncorrected and unrecorded. Recorded beside the tripwire because the wrong reading (*a seam is justified here, and this is a seam*) is the natural one; a justified seam is named in the design, not discovered in the test file.

**Anti-example.** `PostgresStorage` booted and owned its own embedded Postgres engine, so a storage-contract test needing a real `PostgresStorage` value had no way to supply an already-provisioned pool; the first fix bolted on a hidden test-only constructor plus an `Option` field, and the proper fix made the pool an injected constructor argument for production and tests alike, deleting the test-only construct (2026-07-04; the injected form `PostgresStorage::new(pool)` shipped as the sole public constructor).

