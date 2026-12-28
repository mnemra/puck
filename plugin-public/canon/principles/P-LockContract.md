---
name: "P-LockContract"
anchors: ["V-Simplicity", "V-MigrationCost", "V-Consistency"]
last-modified: "2026-12-22"
last-reviewed: null
reviewed-by: null
statement: |
  Lock the contract; vary the implementation.
  The locked contract need not be code — a specification is one: its
  invariants, schema, requirements and acceptance scenarios lock, and the plan
  and implementation vary behind them.
  An invariant intrinsic to what the artifact is locks at the stage it is
  defined, even when it is not exposed until a later one.
  A lock binds the implementation, not the facts: where later work has
  falsified what the locked text says, raise it rather than ship it unchanged.
---

Lock the contract; vary the implementation. (Anchors V-Simplicity, V-MigrationCost, V-Consistency.)

**Why.** The contract is what other code depends on. Implementations are swappable when the contract is stable. Locking the contract is what makes substitution safe — the runtime, the storage backend, the third-party SDK can all change behind a stable seam.

**How it shows up.** A CI orchestrator that calls a single workspace recipe, with all gate logic behind that recipe — runner choice (hosted, self-hosted, local) becomes substitutable. A trait in front of a feature-flag backend lets the backend swap from environment variables to a hosted SDK without touching call sites. A finding-identity tuple anchored on content rather than line numbers survives format-rewriting. The contract that gets locked need not be code. A specification is itself a contract: the designed-tier artifact (its invariants, schema, requirements, and acceptance scenarios) is locked, and the committed-tier plan and implementation vary behind it. An invariant intrinsic to what the artifact *is* locks at the stage it is defined, even when it is not exposed until a later one.

**What the falsification clause does and does not license.** A lock is a promise about *variation* — that implementations may move and the seam will not. It was never a promise that the world the lock described would hold still. So the two failures are separate: re-opening a lock because the implementation turned out to be inconvenient is the thing the lock exists to refuse, while shipping a statement the reader can see is false, on the grounds that the text was frozen, converts a stability mechanism into a licence to publish a known error. The disposition when a lock has been falsified is to raise it, not to quietly re-lock it on your own reading — a lock holds what was asked for and binds work that is not in front of you, and changing what was asked for is a test `P-RaiseDontImprovise` puts above an agent's own call.

**Anti-example.** Hard-coding a specific tool invocation directly in CI YAML. Pinning a contract to a specific runner. Putting business logic in the orchestrator layer instead of behind the contract. Collapsing a designed-tier specification and its committed-tier plan into one artifact (a spec that carries release-bound tasks), so the durable contract and the transient sequencing can no longer vary independently. Honoring a locked freeze literally after a later reshape has falsified the world the freeze assumed, shipping a now-false statement because the contract said "do not re-touch."

