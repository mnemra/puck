//! `merge-core` — mechanises `docs/specs/puck-merge.md`'s guards for CASE 1
//! (local-only repo landing), and detects-and-refuses CASE 2 (GitHub-backed)
//! rather than half-implementing it.
//!
//! ⛔ **Reimplementation on `git2` (`#3514`), superseding the earlier `gix`
//! build.** Peter ruled the library switch mid-build, 2026-09-07: *"switch
//! to git2, i won't spend a huge amount of time trying to get gix to
//! work."* The spec this crate implements against
//! (`docs/specs/puck-merge.md`) states the four defects found under `gix`
//! as requirements ON THE TOOL (R5, R9, R23, R27/R29), each marked
//! *probe-required* (R40) rather than assumed fixed by the library switch
//! — each decided by measurement. Revision 2 (`237e4dd`, activities 5035/5036) widened R40 to
//! seven probes (a)–(g), adding (f) R37's conditional delete and (g)
//! whether a case-folded point lookup's `Reference::name()` echoes the
//! request or the on-disk name — measured directly against `git2` 0.21 for
//! this fix: it echoes the request (see [`refs`]'s module doc).
//!
//! # Scope (v1, `#3514`)
//!
//! - CASE 1, end to end: topology detection, primary-checkout and trunk
//!   guards, branch preflight, delivery-shape decision, landing, checkout
//!   sync, verify handoff.
//! - CASE 2 and CASE 2-fork: [`topology::classify`] and
//!   [`topology::read_declaration`] classify them (R50–R54); the CLI layer
//!   refuses them with a message naming exactly what is unbuilt.
//! - Cleanup ([`cleanup::predicate`] then [`cleanup::execute`], with the CLI's
//!   agent-memory carry between them) is its own entry point, never an
//!   automatic tail of landing.
//!
//! # What stays outside this crate, on purpose
//!
//! Two judgments the spec names and this crate does not attempt (§1.1 F10):
//!
//! 1. **Whether the work is done.** The operator invoking `puck merge land`
//!    at all *is* that decision.
//! 2. **The commit message body.** [`message::read_and_clean`] only reads
//!    and normalises an operator-supplied file; it never composes prose.
//!
//! # Module map
//!
//! | Module | Spec section |
//! |---|---|
//! | [`support`] | shared `git2` helpers — the porcelain-vs-default-status fix lives here |
//! | [`topology`] | §4.2 — R11–R13 |
//! | [`refs`] | R5, R14, R16 — exact ref resolution, never a revspec |
//! | [`primary`] | §4.3 — R4, R15 |
//! | [`worktree`] | R19, R36–R38 — discovery and removal, never a guessed path |
//! | [`preflight`] | §4.4 — R16–R19 |
//! | [`message`] | R22–R24 — the message-file input and its cleanup transform |
//! | [`patch_equivalence`] | R42 — `delete-branch`'s ancestry-fallback classification |
//! | [`shape`] | §4.5 — R20–R26 |
//! | [`land`] | §4.6 — R27–R28, R30 |
//! | [`checkout_sync`] | R29 |
//! | [`verify`] | §4.7 — R32–R33 |
//! | [`cleanup`] | §4.9 — R36–R38, R47 (`delete-worktree`) |
//! | [`content`] | §4.13 — R45 classification, R46 report types |
//! | [`ignore_rules`] | R45 (b) — the attribution instrument (which source decided) |
//! | [`memory`] | R48 — the carry spec's R30 population and R21 check |
//! | [`error`] | the crate-wide [`error::MergeError`], one variant per R7 identifier |

mod carried;
pub mod checkout_sync;
pub mod cleanup;
pub mod content;
pub mod error;
pub mod ignore_rules;
pub mod land;
pub mod memory;
pub mod message;
pub mod patch_equivalence;
pub mod preflight;
pub mod primary;
pub mod refs;
pub mod shape;
pub mod support;
#[cfg(test)]
pub(crate) mod test_support;
pub mod topology;
pub mod verify;
pub mod worktree;

pub use error::MergeError;
