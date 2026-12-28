//! The whole-range checks of R-19, R-11 and R-15 (`docs/specs/2026-11-19-puck-config.md`; plan
//! task T23, brain task #4814) that need every surface present: every `puck` command and
//! registered hook refused or exempt while brain is not set up, the six surfaces that reach
//! `brain`, and the model text of R-11 criterion 5. Each test drives the BUILT `puck` (and the
//! plugin's Python hooks) under a fixture `HOME`; nothing reads the runner's `~/.config`.
//!
//! One test crate, not three files: the fixtures are used by every part, so none is carried
//! unused (`-D warnings` refuses dead test support).
//!
//! The spawn list and the hook fixtures are copied by hand from the in-crate reconciliation
//! (`cmd/puck/gate.rs`'s table); the in-crate test `r19_the_convergence_spawn_lists_agree_with_the_table`
//! reads `REFUSED_COMMANDS` and the `hooks()` list from these files' source and fails when a refused
//! member of the table is missing from one, or a list names one the table lacks.

mod commands;
mod fixtures;
mod hooks;
mod surfaces;

#[path = "../support/patterns.rs"]
mod patterns;
#[path = "../support/mod.rs"]
mod support;
