//! `upstream-core` — the library behind `puck upstream` (`#3336`): the
//! changelog reader, version comparison, and — landing in later slices of
//! the same task — the stamp, sources, fetcher, git and notice-builder
//! logic that `cmd/puck/upstream.rs` will call into. See
//! `docs/specs/2026-09-17-upstream-drift.md` R25: this crate owns every
//! non-argument-handling piece of the feature; `cmd/puck/upstream.rs` stays
//! thin — clap, stdin, stdout, exit codes.
//!
//! # Scope, this slice (`#3336` T4)
//!
//! Adds the `drift` path end to end: the stdin gate lives in
//! `cmd/puck/upstream.rs` (thin CLI, per R25), but everything it calls
//! into is here — the stamp reader ([`stamp`]), the bounded version probe
//! ([`version_probe`]), R6's source resolution ([`source`]), the R4
//! notice builder ([`notice`]), and the exit-zero panic hook
//! ([`panic_hook`]). `ack` and `docs` (the stamp writer and the fetcher)
//! land in T6 and T8.
//!
//! `#3336` T5 adds [`delta`] end to end: R7's file writer and bounded
//! stdout index, and R8's provenance header.
//!
//! `#3336` T6 adds [`ack`] (R9) and the atomic stamp writer inside
//! [`stamp`] (R10).
//!
//! `#3336` T8 adds the `docs` sources file's schema and R13 validation
//! ([`sources`]), R16's compiled egress allowlist ([`allowlist`]), the
//! [`fetch`] module — the [`fetch::Fetcher`] seam (`Result<RawResponse,
//! String>`, so "never reached a server" is representable beside a
//! response), the shared [`fetch::classify`] function applying every R17
//! rule including `transport`, the clock-bounded [`fetch::fetch_bounded`],
//! the call-counting [`fetch::CountingFetcher`] decorator, and
//! [`fetch::UreqFetcher`], the production transport — and [`docs`], the
//! `--check` orchestration building R15's report lines. (The seam moved
//! below classification in a same-task correction — see [`fetch`]'s own
//! module doc for why: R17's response-shaped rules must be reachable by
//! an injected double, not only by a real HTTPS transport.)
//!
//! `#3336` T9 run 1 turns `--check` into a run that writes: [`manifest`]
//! owns §6.4's `MANIFEST.json` shape and its atomic read/write, and
//! [`docs::run_writing`] is the new entry point — atomic body writes,
//! the manifest written last, R20's provenance line and R15's `diff:`
//! line.
//!
//! `#3336` T9 run 2 closes the three pieces run 1 left: [`repo`] owns
//! the docs cache's own git repository — initialized on the first
//! writing run with a repository-local identity, staged and committed
//! after every writing run including a no-op one (R14); [`lock`] owns
//! R19's exclusive advisory lock on `<state>/lock`, held from before the
//! first fetch until after the commit; and [`docs::run_writing`] gained
//! the commit-message counters and the lock acquisition that tie the two
//! together (`docs::run` / `--check` is unchanged by any of this — it
//! takes no lock and touches no git state, R19).
//!
//! `#3336` T10 adds R11's `--index` half: [`docs::resolve_indexed_set`]
//! and [`docs::run_index`] fetch a set's own `index` URL and report the
//! upstream slugs absent from that set's `docs` list and its `aliases` —
//! a third, independent orchestration beside `docs::run`/`run_writing`
//! that never touches `state_dir`, the cache or the lock.
//!
//! `#3336` T11 adds [`health`]: docs staleness/never/failing computed
//! from each declared set's manifest alone (R21), shared by `drift`'s
//! rule-5 suffix and `delta`'s `docs cache:` line; and, inside
//! [`docs::run_writing`] itself, the "failing since `<date>`" report a
//! writing run prints when a source has failed in every run since its
//! last success or has never succeeded.
//!
//! # Module map
//!
//! | Module | Owns |
//! |---|---|
//! | [`version`] | [`Version`] — a `MAJOR.MINOR.PATCH` triple, compared numerically per component, never lexically (R5, S-PARSE-3); also R2's unanchored `find_first` and §6.2's strict `parse_exact` |
//! | [`changelog`] | [`Changelog`] — the lenient heading pattern, block boundaries, and `(from, to]` ranging with the stray-`## `-line report R7 prints as a WARNING (R5, S-PARSE-1, S-PARSE-2, S-PARSE-4) |
//! | [`stamp`] | The stamp reader against exactly §6.2's key set (R4 rule 1 / rule 3), and the atomic writer `ack` calls (R10) |
//! | [`version_probe`] | The bounded `claude --version` child and its three failure words (R2) |
//! | [`source`] | R6's four-way harness/fallback *changelog* resolution — never fetches. Not to be confused with [`sources`] (plural), R12's *docs* sources file |
//! | [`notice`] | R4's six-rule notice builder and R3's JSON envelope |
//! | [`delta`] | R7's file writer and bounded stdout index, R8's provenance header |
//! | [`ack`] | R9's validation, `--rewind` guard, unreadable-stamp rename-aside, and scoped delta-file deletion |
//! | [`panic_hook`] | `install_exit_zero_panic_hook` (R1, S-HOOK-5) |
//! | [`sources`] | R12/R13: the `upstream-sources.toml` schema, parsing and validation — set-name and file-name rules, slug expansion, R16 URL-allowlist wiring; `SourcesFile` is constructible only here (S-CFG-6) |
//! | [`allowlist`] | R16's compiled egress prefix allowlist and its URL classifier |
//! | [`fetch`] | R17/R25's `Fetcher` seam, `classify` (all six R17 outcomes, `transport` included), the clock-injectable `fetch_bounded`, the closed `FetchError` vocabulary, `CountingFetcher`, and `UreqFetcher` — the production `ureq` transport |
//! | [`docs`] | R11/R15's `--check` orchestration (`run`) plus R14/R18/R19/R20's writing run (`run_writing`): set selection, the fetch loop, atomic body writes, the per-source/per-set report lines, the lock acquisition and the git commit; and R11's `--index` half (`resolve_indexed_set`, `run_index`) |
//! | [`manifest`] | §6.4's `MANIFEST.json` shape and its atomic read/write (R18) — `docs::run_writing`'s own record of what a writing run did, distinct from [`sources`]'s (R12/R13) record of what to fetch |
//! | [`repo`] | R14: the docs cache's own git repository — init with a repository-local identity, staging every path under it, and committing with R14's `refresh <date>: <clauses>` message |
//! | [`lock`] | R19: the exclusive advisory lock on `<state>/lock`, bounded at 5 s, held from before the first fetch until after the commit |
//! | [`health`] | R21: docs staleness/never/failing computed from each declared set's manifest, and the shared docs-cache-line rendering `notice` and `delta` both call |

pub mod ack;
pub mod allowlist;
pub mod changelog;
pub mod delta;
pub mod docs;
pub mod fetch;
pub mod health;
pub mod lock;
pub mod manifest;
pub mod notice;
pub mod panic_hook;
pub mod repo;
pub mod source;
pub mod sources;
pub mod stamp;
pub mod version;
pub mod version_probe;

pub use changelog::{Block, Changelog, NonHeadingLine, RangeResult};
pub use panic_hook::install_exit_zero_panic_hook;
pub use version::Version;
