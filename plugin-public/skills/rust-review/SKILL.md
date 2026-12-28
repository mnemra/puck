---
name: rust-review
description: Load on any Rust implementation self-review or independent code review, always together with the review-core skill — this file carries only the Rust deltas. Panicking accessors, unsafe blocks, error types, Rust silent-failure forms, type design, lifetimes, lock scope and await-safety, detached tasks, allocation in hot paths, Rust forms of the injection and traversal checks, test presence and Rust-specific gaming tells, doc comments, pre-merge gates.
---

<rust-review>

Load the `review-core` skill with this lens; it carries the shared silent-failure, assertion-strength,
anti-gaming, composition and comment-accuracy checks.

<!-- The silent-failure stack forms, <type-design> and the doc-accuracy bullets are adapted from the
     `pr-review-toolkit` plugin's `silent-failure-hunter`, `type-design-analyzer` and `comment-analyzer`
     agents (Apache-2.0); modified: condensed, reworded, ratings and confidence bands removed, Rust forms
     beyond clippy's lints added. Source: `references/NOTICE.md`;
     licence text: `../../LICENSE-Apache-2.0.txt` -->

<correctness>

- No `.unwrap()` or `.expect()` in production paths — use `?`, `match`, or `if let`
- `unsafe` blocks only where necessary, with a comment explaining why they're sound
- Error types are meaningful — not `Box<dyn Error>` or `anyhow` in library code (binary crates can use `anyhow`)
- Lifetimes not over-constrained (no `'static` or owned clone forced where a borrow fits)
- `clone()` calls in hot paths are justified, not a borrow-checker escape hatch
- Match arms exhaustive — no wildcard `_` that silently ignores new enum variants
- No detached `spawn` with a dropped `JoinHandle` unless intentional and commented
- Minimal lock scope — no mutex held across `.await`

Stack forms for review-core `<silent-failure>`. Clippy's `let_underscore_must_use`, `unused_result_ok` and
`map_err_ignore` catch `let _ =`, a bare `.ok();` and `map_err(|_| …)`; where a repo does not enable
them, those are findings too. The lints miss these:

- `unwrap_or_default()`, `unwrap_or(..)` or `unwrap_or_else(|_| ..)` on a `Result`, where the caller
  needed to know the operation failed: the default hides the failure as an ordinary value. A default the
  spec asks for, on an error that means "absent", is not this.
- `.ok()` used as a value (`.ok()?`, `.ok().and_then(..)`), or `?` on an `Option` whose `None` means a
  failure: the error is gone before anything can report it.
- An `Err(_) =>` arm, or `if let Ok(..)` with no `else`, that drops the error without binding it.
- `filter_map(Result::ok)` or `.flatten()` over an iterator of `Result`s: each failed item vanishes.
- `map_err(|_e| ..)`: an underscore-named binding passes `map_err_ignore` and still drops the cause.

</correctness>

<type-design>

Where the diff adds a type or changes one's fields, variants or visibility:

- **Stringly-typed domain concepts:** an ID, unit or email as a bare `String` or integer. Use a newtype
  (`UserId(Uuid)`, `Cents(u64)`), so two IDs cannot be swapped.
- **Boolean-field soup:** `is_active`, `is_verified` and `is_deleted` over what is a state machine. Use an
  enum, so impossible combinations cannot be built.
- **Invariants that live only in documentation:** "must not be empty" in a doc comment, or "callers must
  ensure …". Enforce it in a validating constructor or a `TryFrom` at the boundary, where invalid input
  first arrives.
- **Exposed mutable internals:** a `pub` field (`pub items: Vec<T>`) that lets a caller bypass the
  invariant the methods keep.
- **Enforcement that differs across mutation methods:** `new` validates but a setter or a direct field
  write does not.
- **`#[non_exhaustive]` on a type with no callers outside the workspace:** it has no effect in its own
  crate, and forces every sibling crate that matches on it into the wildcard arm `<correctness>` forbids.
  It belongs only on a public library API.

Hold back where the stronger type costs more than the bug it prevents: complexity out of proportion,
a break from the codebase's existing convention, or a migration across many call sites for a marginal
gain. Name the tradeoff in the finding.

</type-design>

<security>

- External data deserialized into typed structs with `#[serde(deny_unknown_fields)]` where a stray field matters — not trusted on field presence
- API endpoints check auth before any data access
- SQL through bound parameters (`sqlx::query!`, `.bind()`), never `format!` into a query string
- `Command` takes each outside value as its own `.arg`, never through `sh -c` with `format!`; put `--` before positional outside values, or reject a leading `-`, so a value cannot act as an option
- Path inputs: `canonicalize`, then `starts_with` the allowed base, before the file call
- Errors returned to a client carry no internal state (no `{:?}` of an internal error in a response body)
- Outbound fetch of an outside URL (`reqwest`, `ureq`) is SSRF: listed hosts and `https:` only, and permit only a resolved address that is globally routable unicast, not a list of forbidden ranges. `IpAddr::is_global` is unstable (feature `ip`), so the code owns the classifier: load the `security` skill for the permitted form and its lists (IPv4 is a blocklist and fails open on an omitted block). Connect to the address checked, and re-validate each redirect hop
  - A proxy voids the check, because it resolves the name. `reqwest` uses the system proxy unless `.no_proxy()` is set; `ureq`'s default config reads `ALL_PROXY` first, then `HTTPS_PROXY` and `HTTP_PROXY` (`proxy(None)` on its config builder turns it off)
- Temp files: a guessable name under `std::env::temp_dir()` with `File::create` follows a symlink planted there and creates mode 0666 & ~umask (0644 under umask 022); use `OpenOptions::new().write(true).create_new(true)` with `OpenOptionsExt::mode(0o600)`, or a private 0700 directory

</security>

<performance>

- Allocations in hot paths minimized — prefer borrowing over owning where it makes sense
- Async tasks don't block the executor — CPU-heavy work uses `spawn_blocking`
- Database queries select only needed columns, not `SELECT *`

</performance>

<testing>

**Presence / coverage** (baseline — necessary, not sufficient):

- `#[cfg(test)]` module present for new files with non-trivial logic
- Tests use realistic data, not just empty strings and zeros
- `Result`-returning functions tested for both `Ok` and `Err` variants
- Edge tests (Python, per P-TDDPairs; not a Rust `tests/*.rs` binary) cover API endpoints if behavior changed

Stack tells for review-core `<anti-gaming>`:

- **Deletion / suppression:** `#[ignore]`, `#[should_panic]` where the original asserted success.
- **Assertion relaxation:** `assert_eq!` → `assert!(... .is_ok())`, exact → `contains`, `==` → range/approx, `≥ N` → `≥ N-1`. `assert!(true)` is the Rust tautology.

</testing>

<code-maintainability>

- Public API items (`pub fn`, `pub struct`) have doc comments (`///`)
- `# Panics`, `# Errors` and `# Safety` sections are present where they apply, and match what the code
  does
- Intra-doc links (``[`Foo`]``) still resolve after a rename. They break only under `cargo doc`, which
  a gate that does not run it never reports
- Doc examples compile. A binary crate's doctests never run under `cargo test`, so read them
- A module gaining substantial new surface updates its `//!` module doc
- Module structure logical — no `utils.rs` dumping grounds
- Derives (`Clone`, `Debug`, `PartialEq`, etc.) only added when actually needed

</code-maintainability>

<pre-merge>

- Run the gate the project's `CLAUDE.md` names, or the repo's documented CI recipe; if none is named, say so. Never a narrower cargo command in its place; a clippy warning suppressed without justification is a finding
- No `dbg!()` or `println!()` debug output left in
- Dependency advisories acknowledged via the project's advisory tool (`cargo audit`, `cargo deny check`)
- Database migrations (if any) are forward-compatible

</pre-merge>

</rust-review>
