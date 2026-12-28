//! Integration tests for `puck`.
//!
//! Tests invoke the binary as a subprocess via `assert_cmd`, verifying
//! the real CLI surface — no mocked arg parsing.

mod support;

use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn no_subcommand_exits_nonzero() {
    let puck_home = tempfile::tempdir().unwrap();
    Command::from_std(support::puck(Some(puck_home.path()), true))
        .assert()
        .failure()
        .stderr(predicate::str::contains("Usage"));
}
