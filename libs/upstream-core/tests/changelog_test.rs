//! Integration test for `upstream-core`'s changelog reader against the
//! committed synthetic fixture (R5, S-PARSE-1).
//!
//! `tests/fixtures/changelog-shape.md` is generated **once** from the
//! measured `~/.claude/cache/changelog.md` (397 headings, 219 of them
//! `2.1.x`, per `docs/specs/2026-09-17-upstream-drift.md` §1.2) with every
//! bullet body replaced by `- entry <n>`; the heading lines, blank lines
//! and the file's structure are otherwise untouched, so this fixture
//! reproduces the real file's block-boundary shape exactly without
//! carrying any of its vendor text. Nothing in this suite reads
//! `~/.claude/cache/changelog.md` itself.

use std::fs;
use std::path::{Path, PathBuf};

use upstream_core::Changelog;

fn fixture_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/changelog-shape.md")
}

/// R5, S-PARSE-1: over the committed 397-heading fixture, the block count
/// is 397, the count of blocks under `2.1` is 219, and the concatenation
/// of the preamble plus all blocks, in file order, equals the file
/// byte-for-byte — asserted as equality, never containment, so a reader
/// that silently drops a trailing newline or a block cannot pass.
#[test]
fn s_parse_1() {
    let original =
        fs::read_to_string(fixture_path()).expect("the committed fixture must be readable");
    let changelog = Changelog::parse(original.clone());

    assert_eq!(changelog.block_count(), 397);

    let two_one_count = changelog
        .all_blocks()
        .filter(|b| b.version.major == 2 && b.version.minor == 1)
        .count();
    assert_eq!(two_one_count, 219);

    let mut reconstructed = String::with_capacity(original.len());
    reconstructed.push_str(changelog.preamble());
    for block in changelog.all_blocks() {
        reconstructed.push_str(block.text);
    }
    assert_eq!(
        reconstructed, original,
        "preamble + all blocks, in file order, must equal the source byte-for-byte"
    );
}
