// ─── Test-helper lint carve-out ─────────────────────────────────────────────
// Same trap `cmd/check-scratch-clean/tests/gate_test.rs` documents:
// `clippy.toml`'s `allow-unwrap-in-tests` only covers `#[cfg(test)]`-gated
// code and `#[test]` fns, not a separate `tests/*.rs` integration-test
// crate's own helper functions.
#![expect(
    clippy::unwrap_used,
    reason = "fixture helpers for puck canon check-records (#3716); clippy.toml's \
              allow-unwrap-in-tests covers #[test] fns only, not these helpers"
)]

//! R17: end-to-end proof against the BUILT `puck` binary — a temporary
//! canon root, repo root and (where R18 needs it) git checkout — covering
//! the clean case, every reason id in R13 with a seeded violation, both
//! refusals, and the live-tree positive control of R14.
//! `P-TrustworthySignal`: an enumeration that gates what runs ships its
//! reconciliation check in the same change, demonstrably failing on a
//! seeded violation.

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;

use assert_cmd::Command;
use predicates::prelude::*;

// ─────────────────────────────── Fixture ───────────────────────────────────

struct Fixture {
    _dir: tempfile::TempDir,
    canon_root: PathBuf,
    repo_root: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let canon_root = dir.path().join("canon");
        let repo_root = dir.path().join("repo");
        fs::create_dir_all(&canon_root).unwrap();
        fs::create_dir_all(&repo_root).unwrap();
        Self {
            _dir: dir,
            canon_root,
            repo_root,
        }
    }

    fn canon_file(&self, rel: &str, body: &str) {
        let path = self.canon_root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }

    fn repo_file(&self, rel: &str, body: &str) {
        let path = self.repo_root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }

    fn init_git(&self, branch: &str) {
        run_git(&self.repo_root, &["init", "-q", "-b", branch]);
        run_git(
            &self.repo_root,
            &["config", "user.email", "test@example.com"],
        );
        run_git(&self.repo_root, &["config", "user.name", "Test"]);
    }

    fn command(&self) -> Command {
        let home = self._dir.path().join("home");
        let mut cmd = Command::from_std(support::puck(Some(&home), true));
        cmd.arg("canon")
            .arg("check-records")
            .arg("--canon-root")
            .arg(&self.canon_root)
            .arg("--repo-root")
            .arg(&self.repo_root);
        cmd
    }

    fn run(&self, min_records: usize) -> assert_cmd::assert::Assert {
        self.command()
            .args(["--min-records", &min_records.to_string()])
            .assert()
    }
}

fn run_git(dir: &Path, args: &[&str]) {
    let status = StdCommand::new("git")
        .current_dir(dir)
        .args(args)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?} failed in {}", dir.display());
}

/// Wraps a record body into a full canon item file: frontmatter with a
/// real `statement` (read ungated, R7), and the one `toml implementation`
/// fenced block the record lives in.
fn canon_item(name: &str, statement: &str, record_toml: &str) -> String {
    format!(
        "---\nname: \"{name}\"\nstatement: |\n  {statement}\nlast-reviewed: null\nreviewed-by: null\n---\n\n# {name}\n\n**Implementation.**\n\n```toml implementation\n{record_toml}\n```\n"
    )
}

/// A minimal, fully valid one-clause, one-entry record: clause `c1`
/// covered live by an entry whose anchor is present at `repo_root/carried.md`.
const VALID_STATEMENT: &str = "Do the thing properly, every time.";
const VALID_CLAUSE_TEXT: &str = "Do the thing properly";
const VALID_ANCHOR: &str = "The rule: do the thing properly, no exceptions.";

fn valid_record_toml() -> String {
    format!(
        "schema = 1\n\n\
         [[clause]]\n\
         id = \"c1\"\n\
         text = \"{VALID_CLAUSE_TEXT}\"\n\n\
         [[implementation]]\n\
         id = \"carrier-one\"\n\
         kind = \"prose\"\n\
         class = \"carrier\"\n\
         status = \"live\"\n\
         path = \"carried.md\"\n\n\
         [[implementation.covers]]\n\
         clause = \"c1\"\n\
         anchor = \"{VALID_ANCHOR}\"\n"
    )
}

fn write_valid_fixture(fx: &Fixture) {
    fx.canon_file(
        "principles/P-Fixture.md",
        &canon_item("P-Fixture", VALID_STATEMENT, &valid_record_toml()),
    );
    fx.repo_file(
        "carried.md",
        &format!("Some preamble.\n\n{VALID_ANCHOR}\n\nSome epilogue.\n"),
    );
}

// ───────────────────────────────── R1 ───────────────────────────────────────

#[test]
fn check_records_missing_required_flag_exits_2() {
    let puck_home = tempfile::tempdir().unwrap();
    Command::from_std(support::puck(Some(puck_home.path()), true))
        .args(["canon", "check-records", "--repo-root", "."])
        .assert()
        .failure()
        .code(2);
}

#[test]
fn check_records_help_lists_check_records_alongside_render() {
    let puck_home = tempfile::tempdir().unwrap();
    Command::from_std(support::puck(Some(puck_home.path()), true))
        .args(["canon", "--help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("check-records"))
        .stdout(predicate::str::contains("render"));
}

// ─────────────────────────── Clean case (R13/R14) ───────────────────────────

#[test]
fn check_records_clean_fixture_passes() {
    let fx = Fixture::new();
    write_valid_fixture(&fx);
    fx.run(1)
        .success()
        .stdout(predicate::str::contains("ok: 1 record(s)"));
}

// ─────────────────────────── R2: empty population ───────────────────────────

#[test]
fn check_records_refused_on_empty_canon_root() {
    let fx = Fixture::new();
    // No canon files written at all.
    fx.run(0)
        .failure()
        .code(2)
        .stdout(predicate::str::contains("refused: no canon files under"));
}

// ─────────────────────────── R3: out of scope ───────────────────────────────

#[test]
fn check_records_a_file_with_no_toml_block_is_out_of_scope_not_a_record() {
    let fx = Fixture::new();
    fx.canon_file(
        "principles/P-NoRecord.md",
        "---\nname: \"P-NoRecord\"\nstatement: |\n  Nothing enforced here.\nlast-reviewed: null\n---\n\n# P-NoRecord\n",
    );
    fx.run(0).success().stdout(predicate::str::contains(
        "ok: 0 record(s) over 1 canon file(s)",
    ));
}

#[test]
fn check_records_a_non_toml_fence_is_out_of_scope() {
    let fx = Fixture::new();
    fx.canon_file(
        "principles/P-Yaml.md",
        "---\nname: \"P-Yaml\"\nstatement: |\n  Nothing enforced here.\nlast-reviewed: null\n---\n\n```yaml\nkey: value\n```\n",
    );
    fx.run(0).success().stdout(predicate::str::contains(
        "ok: 0 record(s) over 1 canon file(s)",
    ));
}

// ────────────────────────── R4: malformed-block ─────────────────────────────

#[test]
fn check_records_malformed_block_two_toml_blocks_fails() {
    let fx = Fixture::new();
    let body = format!(
        "---\nname: \"P-TwoBlocks\"\nstatement: |\n  {VALID_STATEMENT}\nlast-reviewed: null\n---\n\n\
         ```toml implementation\n{}\n```\n\n```toml implementation\n{}\n```\n",
        valid_record_toml(),
        valid_record_toml()
    );
    fx.canon_file("principles/P-TwoBlocks.md", &body);
    fx.repo_file("carried.md", &format!("{VALID_ANCHOR}\n"));
    fx.run(0)
        .failure()
        .code(1)
        .stdout(predicate::str::contains("malformed-block: 2 toml block(s)"));
}

#[test]
fn check_records_malformed_block_wrong_info_string_fails() {
    let fx = Fixture::new();
    let body = format!(
        "---\nname: \"P-WrongInfo\"\nstatement: |\n  {VALID_STATEMENT}\nlast-reviewed: null\n---\n\n\
         ```toml\n{}\n```\n",
        valid_record_toml()
    );
    fx.canon_file("principles/P-WrongInfo.md", &body);
    fx.run(0)
        .failure()
        .code(1)
        .stdout(predicate::str::contains("malformed-block"));
}

/// Warden M3: a `toml implementation` fence that opens and never closes
/// before EOF used to silently vanish from the population instead of
/// failing — nothing downstream ever saw evidence the fence existed.
#[test]
fn check_records_malformed_block_unclosed_fence_fails() {
    let fx = Fixture::new();
    let body = format!(
        "---\nname: \"P-Unclosed\"\nstatement: |\n  {VALID_STATEMENT}\nlast-reviewed: null\n---\n\n\
         ```toml implementation\n{}\n",
        valid_record_toml()
    ); // deliberately no closing ``` fence at all
    fx.canon_file("principles/P-Unclosed.md", &body);
    fx.run(0)
        .failure()
        .code(1)
        .stdout(predicate::str::contains("malformed-block: unclosed fence"));
}

/// The `trim_end` half of M3: a closing fence with TRAILING whitespace
/// must still be recognized as a close, not silently swallow the rest of
/// the file into the block's body (which would corrupt the TOML parse in
/// a way unrelated to the actual defect).
#[test]
fn check_records_closing_fence_with_trailing_whitespace_still_closes() {
    let fx = Fixture::new();
    let body = format!(
        "---\nname: \"P-TrailingWs\"\nstatement: |\n  {VALID_STATEMENT}\nlast-reviewed: null\n---\n\n\
         ```toml implementation\n{}\n```   \n\nSome prose after the block, which must not be \
         swallowed into it.\n",
        valid_record_toml()
    );
    fx.canon_file("principles/P-TrailingWs.md", &body);
    fx.repo_file("carried.md", VALID_ANCHOR);
    // `--min-records 1`, not 0: a mutant that fails to recognize the fence
    // at all (so the file reads as out-of-scope, zero records) must not
    // pass this test vacuously the way a bare `--min-records 0` success
    // would — the point is that the block WAS recognized as a real record.
    fx.run(1)
        .success()
        .stdout(predicate::str::contains("ok: 1 record(s)"));
}

// ───────────────────────── R5: malformed-record ─────────────────────────────

#[test]
fn check_records_malformed_record_unknown_key_fails() {
    let fx = Fixture::new();
    let record = format!(
        "schema = 1\n\n[[clause]]\nid = \"c1\"\ntext = \"{VALID_CLAUSE_TEXT}\"\n\n\
         [[implementation]]\nid = \"carrier-one\"\nkind = \"prose\"\nclass = \"carrier\"\n\
         status = \"live\"\npath = \"carried.md\"\ncovered = true\n\n\
         [[implementation.covers]]\nclause = \"c1\"\nanchor = \"{VALID_ANCHOR}\"\n"
    );
    fx.canon_file(
        "principles/P-UnknownKey.md",
        &canon_item("P-UnknownKey", VALID_STATEMENT, &record),
    );
    fx.repo_file("carried.md", VALID_ANCHOR);
    fx.run(0).failure().code(1).stdout(predicate::str::contains(
        "carrier-one malformed-record: unknown key covered",
    ));
}

#[test]
fn check_records_malformed_record_covers_as_array_of_strings_fails() {
    let fx = Fixture::new();
    let record = format!(
        "schema = 1\n\n[[clause]]\nid = \"c1\"\ntext = \"{VALID_CLAUSE_TEXT}\"\n\n\
         [[implementation]]\nid = \"carrier-one\"\nkind = \"prose\"\nclass = \"carrier\"\n\
         status = \"live\"\npath = \"carried.md\"\ncovers = [\"c1\"]\n"
    );
    fx.canon_file(
        "principles/P-ArrayForm.md",
        &canon_item("P-ArrayForm", VALID_STATEMENT, &record),
    );
    fx.repo_file("carried.md", VALID_ANCHOR);
    fx.run(0)
        .failure()
        .code(1)
        .stdout(predicate::str::contains("malformed-record"));
}

#[test]
fn check_records_malformed_record_wrong_schema_fails() {
    let fx = Fixture::new();
    let record = valid_record_toml().replacen("schema = 1", "schema = 2", 1);
    fx.canon_file(
        "principles/P-WrongSchema.md",
        &canon_item("P-WrongSchema", VALID_STATEMENT, &record),
    );
    fx.repo_file("carried.md", VALID_ANCHOR);
    fx.run(0)
        .failure()
        .code(1)
        .stdout(predicate::str::contains("malformed-record: schema 2"));
}

#[test]
fn check_records_malformed_record_bad_status_value_fails() {
    let fx = Fixture::new();
    let record = valid_record_toml().replacen("status = \"live\"", "status = \"build\"", 1);
    fx.canon_file(
        "principles/P-BadStatus.md",
        &canon_item("P-BadStatus", VALID_STATEMENT, &record),
    );
    fx.repo_file("carried.md", VALID_ANCHOR);
    fx.run(0).failure().code(1).stdout(predicate::str::contains(
        "carrier-one malformed-record: status",
    ));
}

#[test]
fn check_records_malformed_record_entry_with_no_edges_fails() {
    let fx = Fixture::new();
    let record = "schema = 1\n\n[[clause]]\nid = \"c1\"\ntext = \"x\"\n\n\
                  [[implementation]]\nid = \"carrier-one\"\nkind = \"prose\"\nclass = \"carrier\"\n\
                  status = \"live\"\npath = \"carried.md\"\n";
    fx.canon_file(
        "principles/P-NoEdges.md",
        &canon_item("P-NoEdges", "x is required.", record),
    );
    fx.repo_file("carried.md", "x");
    fx.run(0)
        .failure()
        .code(1)
        .stdout(predicate::str::contains("malformed-record: no edges"));
}

#[test]
fn check_records_malformed_record_empty_anchor_fails() {
    let fx = Fixture::new();
    let record =
        valid_record_toml().replacen(&format!("anchor = \"{VALID_ANCHOR}\""), "anchor = \"\"", 1);
    fx.canon_file(
        "principles/P-EmptyAnchor.md",
        &canon_item("P-EmptyAnchor", VALID_STATEMENT, &record),
    );
    fx.repo_file("carried.md", VALID_ANCHOR);
    fx.run(0)
        .failure()
        .code(1)
        .stdout(predicate::str::contains("malformed-record"));
}

// ─── Warden H1: an empty record is malformed, not "ok having checked less
// ─── than it claims" ─────────────────────────────────────────────────────

#[test]
fn check_records_malformed_record_no_clauses_at_all_fails() {
    let fx = Fixture::new();
    let record = "schema = 1\n\n[[implementation]]\nid = \"an-entry\"\nkind = \"prose\"\n\
                  class = \"carrier\"\nstatus = \"live\"\npath = \"carried.md\"\n\n\
                  [[implementation.reaches]]\nclause = \"c1\"\nanchor = \"x\"\nscope = \"x\"\n";
    fx.canon_file(
        "principles/P-NoClauses.md",
        &canon_item("P-NoClauses", "nothing binds anything here.", record),
    );
    fx.repo_file("carried.md", "x");
    fx.run(0)
        .failure()
        .code(1)
        .stdout(predicate::str::contains("malformed-record: no clauses"));
}

#[test]
fn check_records_malformed_record_schema_only_fails_on_both_counts() {
    let fx = Fixture::new();
    fx.canon_file(
        "principles/P-Empty.md",
        &canon_item("P-Empty", "nothing binds anything here.", "schema = 1\n"),
    );
    fx.run(0)
        .failure()
        .code(1)
        .stdout(predicate::str::contains("malformed-record: no clauses"))
        .stdout(predicate::str::contains(
            "malformed-record: no implementations",
        ));
}

// ─────────────────────────────── R6: bad-id ─────────────────────────────────

#[test]
fn check_records_bad_id_duplicate_clause_fails() {
    let fx = Fixture::new();
    let record = format!(
        "schema = 1\n\n[[clause]]\nid = \"c1\"\ntext = \"{VALID_CLAUSE_TEXT}\"\n\n\
         [[clause]]\nid = \"c1\"\ntext = \"a second clause reusing c1\"\n\n\
         [[implementation]]\nid = \"carrier-one\"\nkind = \"prose\"\nclass = \"carrier\"\n\
         status = \"live\"\npath = \"carried.md\"\n\n\
         [[implementation.covers]]\nclause = \"c1\"\nanchor = \"{VALID_ANCHOR}\"\n"
    );
    fx.canon_file(
        "principles/P-DupClause.md",
        &canon_item("P-DupClause", VALID_STATEMENT, &record),
    );
    fx.repo_file("carried.md", VALID_ANCHOR);
    fx.run(0)
        .failure()
        .code(1)
        .stdout(predicate::str::contains("c1 bad-id: duplicate"));
}

#[test]
fn check_records_bad_id_edge_names_a_clause_that_does_not_exist_fails() {
    let fx = Fixture::new();
    let record =
        valid_record_toml().replacen("clause = \"c1\"\nanchor", "clause = \"c9\"\nanchor", 1);
    fx.canon_file(
        "principles/P-DanglingClause.md",
        &canon_item("P-DanglingClause", VALID_STATEMENT, &record),
    );
    fx.repo_file("carried.md", VALID_ANCHOR);
    fx.run(0)
        .failure()
        .code(1)
        .stdout(predicate::str::contains("carrier-one bad-id: c9"));
}

// ─────────────────────── R7: clause-not-in-statement ────────────────────────

#[test]
fn check_records_clause_not_in_statement_fails() {
    let fx = Fixture::new();
    let record = valid_record_toml().replacen(
        &format!("text = \"{VALID_CLAUSE_TEXT}\""),
        "text = \"This sentence is not in the statement at all\"",
        1,
    );
    fx.canon_file(
        "principles/P-NotInStatement.md",
        &canon_item("P-NotInStatement", VALID_STATEMENT, &record),
    );
    fx.repo_file("carried.md", VALID_ANCHOR);
    fx.run(0)
        .failure()
        .code(1)
        .stdout(predicate::str::contains("c1 clause-not-in-statement"));
}

#[test]
fn check_records_clause_in_statement_survives_a_reflow() {
    // Positive control for the test above: the same clause text, but the
    // STATEMENT is reflowed across different whitespace — must still pass,
    // proving the check is a whitespace-normalized substring match, not a
    // fragile line-exact one.
    let fx = Fixture::new();
    // Reflowed across extra spaces and a tab — deliberately NOT an embedded
    // `\n`, which would need a second indented continuation line in the
    // `statement: |` block scalar this helper writes as a single line.
    let reflowed_statement = "Do   the\tthing   properly,    every time.";
    fx.canon_file(
        "principles/P-Reflowed.md",
        &canon_item("P-Reflowed", reflowed_statement, &valid_record_toml()),
    );
    fx.repo_file("carried.md", VALID_ANCHOR);
    fx.run(0).success();
}

// ───────────────────────────── R8: path-unresolved ──────────────────────────

#[test]
fn check_records_path_unresolved_fails_on_a_missing_file() {
    let fx = Fixture::new();
    write_valid_fixture(&fx);
    fs::remove_file(fx.repo_root.join("carried.md")).unwrap();
    fx.run(0).failure().code(1).stdout(predicate::str::contains(
        "carrier-one path-unresolved: carried.md",
    ));
}

#[test]
fn check_records_path_unresolved_fails_on_a_dotdot_path() {
    let fx = Fixture::new();
    let record =
        valid_record_toml().replacen("path = \"carried.md\"", "path = \"../carried.md\"", 1);
    fx.canon_file(
        "principles/P-DotDot.md",
        &canon_item("P-DotDot", VALID_STATEMENT, &record),
    );
    // A real file exists one level ABOVE repo_root, so a "path-unresolved"
    // here is provably the `..` rule firing, not a missing file.
    fs::write(
        fx.repo_root.parent().unwrap().join("carried.md"),
        VALID_ANCHOR,
    )
    .unwrap();
    fx.run(0)
        .failure()
        .code(1)
        .stdout(predicate::str::contains("path-unresolved: ../carried.md"));
}

#[cfg(unix)]
#[test]
fn check_records_path_unresolved_fails_on_a_symlink_escaping_the_repo() {
    let fx = Fixture::new();
    write_valid_fixture(&fx);
    // Replace the real file with a relative-looking name that is actually a
    // symlink resolving OUTSIDE repo_root — R8's `canon.starts_with(repo_root)`
    // check must catch this even though the raw string itself has no `..`.
    fs::remove_file(fx.repo_root.join("carried.md")).unwrap();
    let outside_target = fx.repo_root.parent().unwrap().join("outside-carried.md");
    fs::write(&outside_target, VALID_ANCHOR).unwrap();
    std::os::unix::fs::symlink(&outside_target, fx.repo_root.join("carried.md")).unwrap();

    fx.run(0).failure().code(1).stdout(predicate::str::contains(
        "carrier-one path-unresolved: carried.md",
    ));
}

/// Warden M1: a record whose `path` resolves INSIDE `--canon-root` is a
/// tautology — that file, being the canon corpus itself, already contains
/// every anchor verbatim by construction. `canon_root` and `repo_root` are
/// deliberately NESTED here (unlike `Fixture`'s default sibling layout),
/// matching the real shape (`plugin-public/canon` under the repo root).
#[test]
fn check_records_path_unresolved_when_it_resolves_inside_canon_root() {
    let dir = tempfile::tempdir().unwrap();
    let repo_root = dir.path().to_path_buf();
    let canon_root = repo_root.join("canon");
    fs::create_dir_all(&canon_root).unwrap();
    fs::write(canon_root.join("other.md"), VALID_ANCHOR).unwrap();

    let record =
        valid_record_toml().replacen("path = \"carried.md\"", "path = \"canon/other.md\"", 1);
    fs::write(
        canon_root.join("P-SelfAnchor.md"),
        canon_item("P-SelfAnchor", VALID_STATEMENT, &record),
    )
    .unwrap();

    let puck_home = tempfile::tempdir().unwrap();
    Command::from_std(support::puck(Some(puck_home.path()), true))
        .arg("canon")
        .arg("check-records")
        .arg("--canon-root")
        .arg(&canon_root)
        .arg("--repo-root")
        .arg(&repo_root)
        .args(["--min-records", "0"])
        .assert()
        .failure()
        .code(1)
        .stdout(predicate::str::contains(
            "carrier-one path-unresolved: canon/other.md",
        ));
}

/// Warden M2: `DirEntry::file_type()` uses `lstat` semantics, so a symlink
/// sitting directly in the canon root reports neither `is_dir()` nor
/// `is_file()` — silently vanishing from the population rather than being
/// counted, walked, or flagged. The check must refuse rather than guess.
#[cfg(unix)]
#[test]
fn check_records_refuses_on_a_symlink_in_the_canon_root() {
    let fx = Fixture::new();
    write_valid_fixture(&fx);
    let real_target = fx.repo_root.join("carried.md");
    std::os::unix::fs::symlink(&real_target, fx.canon_root.join("a-symlink.md")).unwrap();

    fx.run(0)
        .failure()
        .code(2)
        .stdout(predicate::str::contains("refused:"))
        .stdout(predicate::str::contains("symlink"));
}

// ───────────────────────────── R9: anchor-not-found ─────────────────────────

#[test]
fn check_records_anchor_not_found_fails() {
    let fx = Fixture::new();
    write_valid_fixture(&fx);
    fx.repo_file("carried.md", "the anchor sentence is not here at all\n");
    fx.run(0).failure().code(1).stdout(predicate::str::contains(
        "carrier-one c1 anchor-not-found: carried.md",
    ));
}

#[test]
fn check_records_anchor_survives_a_reflow() {
    let fx = Fixture::new();
    fx.canon_file(
        "principles/P-Fixture.md",
        &canon_item("P-Fixture", VALID_STATEMENT, &valid_record_toml()),
    );
    // Same anchor sentence, reflowed across lines/tabs/extra spaces —
    // must still be found (whitespace-normalized byte search, R9).
    fx.repo_file(
        "carried.md",
        "The   rule:\tdo the\nthing properly,  no\texceptions.\n",
    );
    fx.run(0).success();
}

/// R17's own required positive control: an anchor containing a non-ASCII
/// character must be found byte-exact — a future change that lossy-decodes
/// bytes before the R9 search would turn this red.
#[test]
fn check_records_anchor_with_non_ascii_character_is_found() {
    let fx = Fixture::new();
    let anchor = "\u{2014} an em dash anchor \u{26d4} and a stop sign";
    let record = format!(
        "schema = 1\n\n[[clause]]\nid = \"c1\"\ntext = \"{VALID_CLAUSE_TEXT}\"\n\n\
         [[implementation]]\nid = \"carrier-one\"\nkind = \"prose\"\nclass = \"carrier\"\n\
         status = \"live\"\npath = \"carried.md\"\n\n\
         [[implementation.covers]]\nclause = \"c1\"\nanchor = \"{anchor}\"\n"
    );
    fx.canon_file(
        "principles/P-NonAscii.md",
        &canon_item("P-NonAscii", VALID_STATEMENT, &record),
    );
    fx.repo_file(
        "carried.md",
        &format!("prose before {anchor} prose after\n"),
    );
    fx.run(0).success();
}

/// Warden H2: every R9 fixture up to this point has exactly one edge, so a
/// mutant that checks only the FIRST anchor on an entry, or passes as soon
/// as ANY anchor is found (rather than checking each edge independently —
/// the rev-1 bug Charon's P3 caught), would survive. One live entry with
/// TWO `covers` edges, where only c1's anchor is actually present: the
/// c1 edge must pass silently and ONLY c2's must fail.
#[test]
fn check_records_anchor_not_found_is_checked_per_edge_not_per_entry() {
    let fx = Fixture::new();
    let c2_anchor = "a second, completely different anchor sentence";
    let record = format!(
        "schema = 1\n\n[[clause]]\nid = \"c1\"\ntext = \"{VALID_CLAUSE_TEXT}\"\n\n\
         [[clause]]\nid = \"c2\"\ntext = \"a second clause\"\n\n\
         [[implementation]]\nid = \"carrier-one\"\nkind = \"prose\"\nclass = \"carrier\"\n\
         status = \"live\"\npath = \"carried.md\"\n\n\
         [[implementation.covers]]\nclause = \"c1\"\nanchor = \"{VALID_ANCHOR}\"\n\n\
         [[implementation.covers]]\nclause = \"c2\"\nanchor = \"{c2_anchor}\"\n"
    );
    fx.canon_file(
        "principles/P-TwoEdges.md",
        &canon_item(
            "P-TwoEdges",
            &format!("{VALID_STATEMENT} a second clause, stated plainly."),
            &record,
        ),
    );
    // c1's anchor is present; c2's is deliberately NOT.
    fx.repo_file("carried.md", VALID_ANCHOR);

    let assert = fx.run(0).failure().code(1);
    let output = assert.get_output();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let fail_lines: Vec<&str> = stdout.lines().filter(|l| l.starts_with("FAIL")).collect();
    assert_eq!(
        fail_lines.len(),
        1,
        "expected exactly one FAIL line (c2 only), got:\n{stdout}"
    );
    assert!(
        fail_lines[0].contains("carrier-one c2 anchor-not-found"),
        "expected the single FAIL line to name c2, got: {}",
        fail_lines[0]
    );
    assert!(
        !stdout.contains(" c1 anchor-not-found"),
        "c1's anchor is present and must not be flagged: {stdout}"
    );
}

// ───────────────────────────── R10: status-fields ───────────────────────────

#[test]
fn check_records_status_fields_parked_without_cadence_fails() {
    let fx = Fixture::new();
    let record = "schema = 1\n\n[[clause]]\nid = \"c1\"\ntext = \"x\"\n\n\
                  [[implementation]]\nid = \"parked-one\"\nkind = \"gate\"\nclass = \"mechanism\"\n\
                  status = \"parked\"\ntracked-by = \"#3716\"\n\n\
                  [[implementation.covers]]\nclause = \"c1\"\n";
    fx.canon_file(
        "principles/P-ParkedNoCadence.md",
        &canon_item("P-ParkedNoCadence", "x is a thing.", record),
    );
    fx.run(0).failure().code(1).stdout(predicate::str::contains(
        "parked-one status-fields: parked needs cadence",
    ));
}

#[test]
fn check_records_status_fields_live_without_path_fails() {
    let fx = Fixture::new();
    let record = "schema = 1\n\n[[clause]]\nid = \"c1\"\ntext = \"x\"\n\n\
                  [[implementation]]\nid = \"live-no-path\"\nkind = \"prose\"\nclass = \"carrier\"\n\
                  status = \"live\"\n\n\
                  [[implementation.covers]]\nclause = \"c1\"\n";
    fx.canon_file(
        "principles/P-LiveNoPath.md",
        &canon_item("P-LiveNoPath", "x is a thing.", record),
    );
    fx.run(0).failure().code(1).stdout(predicate::str::contains(
        "live-no-path status-fields: live needs path",
    ));
}

// ───────────────────────────── R11: skill-preload ───────────────────────────

fn write_agent(fx: &Fixture, dir: &str, name: &str, disallowed_agent: bool, skills: &[&str]) {
    // R11 rev 4: an empty list (`[]`) is outside the accepted shapes, so an
    // empty roster is written as no line at all.
    let disallowed_line = if disallowed_agent {
        "disallowedTools: [Agent]\n".to_string()
    } else {
        String::new()
    };
    let skills_line = if skills.is_empty() {
        String::new()
    } else {
        format!("skills: [{}]\n", skills.join(", "))
    };
    fx.repo_file(
        &format!("{dir}/agents/{name}.md"),
        &format!(
            "---\nname: {name}\ndescription: x\ntools: Read\n{disallowed_line}{skills_line}---\n\nbody\n"
        ),
    );
}

/// Like `write_agent`, but with full control over the `tools:` line —
/// `write_agent` hardcodes `tools: Read` on every fixture agent, which
/// cannot express R11 rev 3's "no `tools:` line at all" case (a definition
/// with none inherits every tool, Warden M5). `tools_line: None` omits the
/// line entirely; `Some(list)` writes it. An empty `disallowed_tools` or
/// `skills` list is written as no line (R11 rev 4 refuses `[]`).
fn write_agent_with_tools(
    fx: &Fixture,
    dir: &str,
    name: &str,
    tools_line: Option<&[&str]>,
    disallowed_tools: &[&str],
    skills: &[&str],
) {
    let tools_part = tools_line.map_or_else(String::new, |t| format!("tools: {}\n", t.join(", ")));
    let disallowed_line = if disallowed_tools.is_empty() {
        String::new()
    } else {
        format!("disallowedTools: [{}]\n", disallowed_tools.join(", "))
    };
    let skills_line = if skills.is_empty() {
        String::new()
    } else {
        format!("skills: [{}]\n", skills.join(", "))
    };
    fx.repo_file(
        &format!("{dir}/agents/{name}.md"),
        &format!(
            "---\nname: {name}\ndescription: x\n{tools_part}{disallowed_line}{skills_line}---\n\nbody\n"
        ),
    );
}

fn skill_record(status: &str, actors: &str) -> String {
    skill_record_at(status, actors, "plugin-public/skills/a-skill/SKILL.md")
}

fn skill_record_at(status: &str, actors: &str, path: &str) -> String {
    format!(
        "schema = 1\n\n[[clause]]\nid = \"c1\"\ntext = \"x\"\n\n\
         [[implementation]]\nid = \"a-skill\"\nkind = \"skill\"\nclass = \"carrier\"\n\
         status = \"{status}\"\npath = \"{path}\"\nactors = \"{actors}\"\n\
         tracked-by = \"#3716\"\ncadence = \"each review\"\n\n\
         [[implementation.covers]]\nclause = \"c1\"\nanchor = \"do the skill thing\"\n"
    )
}

/// Like `skill_record`, plus a SECOND, independent `live` entry that also
/// covers `c1` — so a test can declare the skill entry `parked` without
/// tripping R12's `no-live-cover` on a record that otherwise has only one
/// entry covering its one clause (the shape the real
/// `P-VerifyInheritedState.md` avoids by having several live entries cover
/// `c1` already; a two-entry synthetic fixture needs its own second
/// coverer). The caller must also write a `carried.md` at `repo_root`
/// containing `backup cover anchor`.
fn skill_record_with_backup_cover(status: &str, actors: &str) -> String {
    format!(
        "{}\n[[implementation]]\nid = \"backup-cover\"\nkind = \"prose\"\nclass = \"carrier\"\n\
         status = \"live\"\npath = \"carried.md\"\n\n\
         [[implementation.covers]]\nclause = \"c1\"\nanchor = \"backup cover anchor\"\n",
        skill_record(status, actors)
    )
}

#[test]
fn check_records_skill_preload_declared_live_but_not_preloaded_fails() {
    let fx = Fixture::new();
    write_agent(&fx, "plugin-public", "Lead", false, &[]); // can-dispatch, does not preload
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.canon_file(
        "principles/P-SkillLive.md",
        &canon_item(
            "P-SkillLive",
            "x is a thing.",
            &skill_record("live", "can-dispatch"),
        ),
    );
    fx.run(0)
        .failure()
        .code(1)
        .stdout(predicate::str::contains("a-skill skill-preload"))
        .stdout(predicate::str::contains("does not list a-skill"));
}

#[test]
fn check_records_skill_preload_declared_parked_but_computes_live_fails() {
    let fx = Fixture::new();
    write_agent(&fx, "plugin-public", "Lead", false, &["a-skill"]); // preloads it
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.canon_file(
        "principles/P-SkillParked.md",
        &canon_item(
            "P-SkillParked",
            "x is a thing.",
            &skill_record("parked", "can-dispatch"),
        ),
    );
    // The exact line, not a substring: "computes live" is also a prefix of
    // "computes live via step", which is a different computation.
    let a = fx.run(0).failure().code(1);
    let lines = fail_lines_of(&a);
    let exact = "FAIL principles/P-SkillParked.md a-skill skill-preload: computes live";
    assert!(
        lines.iter().any(|l| l == exact),
        "expected the exact line {exact:?}, got {lines:?}"
    );
}

#[test]
fn check_records_skill_preload_declared_live_and_preloaded_passes() {
    let fx = Fixture::new();
    write_agent(&fx, "plugin-public", "Lead", false, &["a-skill"]);
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.canon_file(
        "principles/P-SkillOk.md",
        &canon_item(
            "P-SkillOk",
            "x is a thing.",
            &skill_record("live", "can-dispatch"),
        ),
    );
    fx.run(0).success();
}

#[test]
fn check_records_skill_preload_refuses_on_an_empty_agent_population() {
    let fx = Fixture::new();
    // Deliberately no plugin-public/agents or plugin-private/agents directory.
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.canon_file(
        "principles/P-NoAgents.md",
        &canon_item(
            "P-NoAgents",
            "x is a thing.",
            &skill_record("live", "can-dispatch"),
        ),
    );
    fx.run(0)
        .failure()
        .code(2)
        .stdout(predicate::str::contains("refused: no agent definitions"));
}

/// A record naming a step: the population route (`can-dispatch`) does NOT
/// preload the skill, but a named step does. Shared by the M6 step tests
/// and the M4 unreadable-step test below.
fn skill_record_with_step(status: &str, step_path: &str, step_anchor: &str) -> String {
    format!(
        "schema = 1\n\n[[clause]]\nid = \"c1\"\ntext = \"x\"\n\n\
         [[implementation]]\nid = \"a-skill\"\nkind = \"skill\"\nclass = \"carrier\"\n\
         status = \"{status}\"\npath = \"plugin-public/skills/a-skill/SKILL.md\"\n\
         actors = \"can-dispatch\"\ntracked-by = \"#3716\"\ncadence = \"each review\"\n\
         step = {{ path = \"{step_path}\", anchor = \"{step_anchor}\" }}\n\n\
         [[implementation.covers]]\nclause = \"c1\"\nanchor = \"do the skill thing\"\n"
    )
}

/// Warden M6, test 1/3: the step route computes live even though the
/// population route does not, and a declared `parked`/`wire` entry that
/// computes live via the step must fail naming the step explicitly (not
/// the generic "computes live" wording used when the POPULATION preloads
/// it) — the two computed-live-but-declared-not-live paths are different
/// defects with different fixes.
#[test]
fn check_records_skill_preload_step_found_and_parked_computes_live_via_step() {
    let fx = Fixture::new();
    write_agent(&fx, "plugin-public", "Lead", false, &[]); // can-dispatch, does not preload
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.repo_file(
        "docs/step-note.md",
        "When consuming a report, load a-skill first.\n",
    );
    fx.canon_file(
        "principles/P-SkillStepParked.md",
        &canon_item(
            "P-SkillStepParked",
            "x is a thing.",
            &skill_record_with_step(
                "parked",
                "docs/step-note.md",
                "When consuming a report, load a-skill first.",
            ),
        ),
    );
    fx.run(0).failure().code(1).stdout(predicate::str::contains(
        "a-skill skill-preload: computes live via step",
    ));
}

/// Warden M6, test 2/3: the same step route, declared `live` — must pass
/// cleanly, proving the step route is a genuine ALTERNATIVE to population
/// preload rather than merely a way to produce a different failure.
#[test]
fn check_records_skill_preload_step_found_and_live_passes() {
    let fx = Fixture::new();
    write_agent(&fx, "plugin-public", "Lead", false, &[]);
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.repo_file(
        "docs/step-note.md",
        "When consuming a report, load a-skill first.\n",
    );
    fx.canon_file(
        "principles/P-SkillStepLive.md",
        &canon_item(
            "P-SkillStepLive",
            "x is a thing.",
            &skill_record_with_step(
                "live",
                "docs/step-note.md",
                "When consuming a report, load a-skill first.",
            ),
        ),
    );
    fx.run(0).success();
}

/// Warden M6, test 3/3: `tool:NoSuchTool` matches no agent in the
/// population at all — the computed actor set is empty, which must NEVER
/// read as "every actor (there are none) preloads it" (a declared `live`
/// entry passing on a vacuous set is the fail-open shape this guards).
/// ⚠ R11 rev 3 (Warden M5): a `tools:` line's ABSENCE now includes an agent
/// in a `tool:<Name>` set (it inherits every tool). This test stays a
/// genuinely empty set only because `write_agent` hardcodes an explicit
/// `tools: Read` line on every fixture agent it writes — none of them omit
/// the line, so none is included on that ground.
#[test]
fn check_records_skill_preload_unknown_tool_actor_set_is_empty() {
    let fx = Fixture::new();
    write_agent(&fx, "plugin-public", "Lead", false, &[]); // tools: Read, never NoSuchTool
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.canon_file(
        "principles/P-SkillNoSuchTool.md",
        &canon_item(
            "P-SkillNoSuchTool",
            "x is a thing.",
            &skill_record("live", "tool:NoSuchTool"),
        ),
    );
    fx.run(0).failure().code(1).stdout(predicate::str::contains(
        "a-skill skill-preload: computed actor set is empty",
    ));
}

/// Warden M4: an unreadable step file (exists, resolves, but a mode-000
/// read fails) used to be swallowed as "not live via step" — either
/// silently downgrading a real apparatus failure into a wrong-flavoured
/// finding, or (on a `parked` entry, as here) into a clean `ok:`.
#[cfg(unix)]
#[test]
fn check_records_refuses_on_an_unreadable_step_file() {
    let fx = Fixture::new();
    write_agent(&fx, "plugin-public", "Lead", false, &[]);
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    let step_file = fx.repo_root.join("docs/step-note.md");
    fs::create_dir_all(step_file.parent().unwrap()).unwrap();
    fs::write(&step_file, "a step mentioning a-skill\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&step_file, fs::Permissions::from_mode(0o000)).unwrap();

    fx.canon_file(
        "principles/P-SkillStepUnreadable.md",
        &canon_item(
            "P-SkillStepUnreadable",
            "x is a thing.",
            &skill_record_with_step("parked", "docs/step-note.md", "a step mentioning a-skill"),
        ),
    );

    let result = fx.run(0);

    // Restore before the tempdir drops — same discipline as the R15
    // unreadable-canon-file test above.
    let mut restore = fs::metadata(&step_file).unwrap().permissions();
    restore.set_mode(0o644);
    fs::set_permissions(&step_file, restore).unwrap();

    result
        .failure()
        .code(2)
        .stdout(predicate::str::contains("refused:"));
}

// ──────────────── R11 rev 3: session-level actor (ruling 3, #3716) ──────────

/// S-REC-6 shape, synthetic: `Puck.md` is the only `can-dispatch` actor and
/// does not list the skill — declared `live` fails naming it session-level,
/// never "does not list" (a `skills:` line is never evidence for it).
#[test]
fn check_records_skill_preload_session_level_actor_declared_live_fails() {
    let fx = Fixture::new();
    write_agent(&fx, "plugin-public", "Puck", false, &[]);
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.canon_file(
        "principles/P-SessionLevelLive.md",
        &canon_item(
            "P-SessionLevelLive",
            "x is a thing.",
            &skill_record("live", "can-dispatch"),
        ),
    );
    fx.run(0).failure().code(1).stdout(predicate::str::contains(
        "a-skill skill-preload: plugin-public/agents/Puck.md is session-level, only a step counts",
    ));
}

/// S-REC-12: adding the skill to `Puck.md`'s `skills:` line changes nothing
/// for a `parked` entry — the population route can never apply to it.
#[test]
fn check_records_skill_preload_session_level_actor_skills_line_never_evidence_parked() {
    let fx = Fixture::new();
    write_agent(&fx, "plugin-public", "Puck", false, &["a-skill"]);
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    // R12's `no-live-cover` needs a SECOND live coverer of c1 (the real
    // record has several; this two-entry fixture needs its own) — see
    // `skill_record_with_backup_cover`'s doc comment.
    fx.repo_file("carried.md", "backup cover anchor\n");
    fx.canon_file(
        "principles/P-SessionLevelParked.md",
        &canon_item(
            "P-SessionLevelParked",
            "x is a thing.",
            &skill_record_with_backup_cover("parked", "can-dispatch"),
        ),
    );
    fx.run(0).success();
}

/// S-REC-13: the same `skills:` line addition, entry declared `live` —
/// still fails with the S-REC-6 session-level line, unchanged.
#[test]
fn check_records_skill_preload_session_level_actor_skills_line_never_evidence_live() {
    let fx = Fixture::new();
    write_agent(&fx, "plugin-public", "Puck", false, &["a-skill"]);
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.canon_file(
        "principles/P-SessionLevelLiveWithSkill.md",
        &canon_item(
            "P-SessionLevelLiveWithSkill",
            "x is a thing.",
            &skill_record("live", "can-dispatch"),
        ),
    );
    fx.run(0).failure().code(1).stdout(predicate::str::contains(
        "a-skill skill-preload: plugin-public/agents/Puck.md is session-level, only a step counts",
    ));
}

/// A fixture whose actor set is `{Puck.md, Forge.md}` (`actors = "all"`),
/// BOTH listing the skill, declared `live`: exactly one FAIL line, naming
/// `Puck.md` only — `Forge.md` lists the skill, so it is not named.
#[test]
fn check_records_skill_preload_session_level_plus_lister_names_only_session_level() {
    let fx = Fixture::new();
    write_agent(&fx, "plugin-public", "Puck", false, &["a-skill"]);
    write_agent(&fx, "plugin-public", "Forge", false, &["a-skill"]);
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.canon_file(
        "principles/P-SessionLevelPlusLister.md",
        &canon_item(
            "P-SessionLevelPlusLister",
            "x is a thing.",
            &skill_record("live", "all"),
        ),
    );
    let assert = fx.run(0).failure().code(1);
    let output = assert.get_output();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let fail_lines: Vec<&str> = stdout.lines().filter(|l| l.starts_with("FAIL")).collect();
    assert_eq!(
        fail_lines.len(),
        1,
        "expected exactly one FAIL line, got:\n{stdout}"
    );
    assert!(
        fail_lines[0].contains("plugin-public/agents/Puck.md is session-level, only a step counts"),
        "got: {}",
        fail_lines[0]
    );
    assert!(
        !stdout.contains("Forge.md"),
        "Forge.md lists the skill and must not be named: {stdout}"
    );
}

/// S-REC-16 / R11 rev 4 (Peter's ruling of 2026-09-29): the same
/// `{Puck.md, Forge.md}` set, `Forge.md` NOT listing the skill. Once a
/// session-level actor is in the set only a step can make the entry live, so
/// a "does not list" line for `Forge.md` would name a fix that cannot flip
/// the result: exactly ONE `FAIL` line, the session-level one.
#[test]
fn check_records_skill_preload_session_level_plus_non_lister_names_only_session_level() {
    let fx = Fixture::new();
    write_agent(&fx, "plugin-public", "Puck", false, &["a-skill"]);
    write_agent(&fx, "plugin-public", "Forge", false, &[]);
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.canon_file(
        "principles/P-SessionLevelPlusNonLister.md",
        &canon_item(
            "P-SessionLevelPlusNonLister",
            "x is a thing.",
            &skill_record("live", "all"),
        ),
    );
    let assert = fx.run(0).failure().code(1);
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();
    assert_eq!(
        fail_lines_of(&assert),
        vec![
            "FAIL principles/P-SessionLevelPlusNonLister.md a-skill skill-preload: plugin-public/agents/Puck.md is session-level, only a step counts"
                .to_string()
        ],
        "stdout:\n{stdout}"
    );
    assert!(
        !stdout.contains("Forge.md"),
        "Forge.md must not be named once a session-level actor is in the set: {stdout}"
    );
}

/// L3 (Warden): session-level detection is by filename under EITHER agents
/// directory. A `Puck.md` under `plugin-private/agents/` alone must be
/// detected, so detection limited to the public directory fails here.
#[test]
fn check_records_skill_preload_session_level_puck_under_plugin_private_is_detected() {
    let fx = Fixture::new();
    write_agent(&fx, "plugin-private", "Puck", false, &["a-skill"]);
    write_agent(&fx, "plugin-public", "Forge", false, &["a-skill"]);
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.canon_file(
        "principles/P-PrivatePuck.md",
        &canon_item(
            "P-PrivatePuck",
            "x is a thing.",
            &skill_record("live", "all"),
        ),
    );
    let assert = fx.run(0).failure().code(1);
    assert_eq!(
        fail_lines_of(&assert),
        vec![
            "FAIL principles/P-PrivatePuck.md a-skill skill-preload: plugin-private/agents/Puck.md is session-level, only a step counts"
                .to_string()
        ]
    );
}

/// The step route is unaffected by a session-level actor sitting in the
/// SAME computed set: `Puck.md` is present (`can-dispatch`) and does not
/// preload, but a named step still computes live — declared `parked` fails
/// naming the step, exactly as it would with any other actor in the set.
#[test]
fn check_records_skill_preload_step_route_unaffected_by_session_level_in_set_parked() {
    let fx = Fixture::new();
    write_agent(&fx, "plugin-public", "Puck", false, &[]);
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.repo_file(
        "docs/step-note.md",
        "When consuming a report, load a-skill first.\n",
    );
    fx.canon_file(
        "principles/P-SkillStepParkedSessionLevel.md",
        &canon_item(
            "P-SkillStepParkedSessionLevel",
            "x is a thing.",
            &skill_record_with_step(
                "parked",
                "docs/step-note.md",
                "When consuming a report, load a-skill first.",
            ),
        ),
    );
    fx.run(0).failure().code(1).stdout(predicate::str::contains(
        "a-skill skill-preload: computes live via step",
    ));
}

/// The same step route, declared `live` — passes cleanly, proving the step
/// is a genuine alternative even when the actor set contains the
/// session-level actor.
#[test]
fn check_records_skill_preload_step_route_unaffected_by_session_level_in_set_live() {
    let fx = Fixture::new();
    write_agent(&fx, "plugin-public", "Puck", false, &[]);
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.repo_file(
        "docs/step-note.md",
        "When consuming a report, load a-skill first.\n",
    );
    fx.canon_file(
        "principles/P-SkillStepLiveSessionLevel.md",
        &canon_item(
            "P-SkillStepLiveSessionLevel",
            "x is a thing.",
            &skill_record_with_step(
                "live",
                "docs/step-note.md",
                "When consuming a report, load a-skill first.",
            ),
        ),
    );
    fx.run(0).success();
}

/// R11 rev 3's own acceptance criterion, reproduced against the REAL
/// `plugin-public/canon/principles/P-VerifyInheritedState.md` and the REAL
/// `plugin-public/agents/Puck.md` — a synthetic fixture proves the
/// session-level RULE (above); only the live tree proves the FILENAME
/// MATCH and the relative-path rendering (`Puck.md` really has no
/// `tools:`/`skills:` line, and really renders as
/// `plugin-public/agents/Puck.md`). `--canon-root` is a scratch directory
/// holding one file — a copy of the real record with `agent-verify-skill`
/// flipped from `parked` to `live` — so exactly one new finding is
/// expected; `--repo-root` is the live checkout, read-only.
#[test]
fn check_records_live_tree_session_level_actor_declared_live_fails() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let source = repo_root.join("plugin-public/canon/principles/P-VerifyInheritedState.md");
    let original = fs::read_to_string(&source).unwrap();
    let needle =
        "id = \"agent-verify-skill\"\nkind = \"skill\"\nclass = \"carrier\"\nstatus = \"parked\"";
    let replacement =
        "id = \"agent-verify-skill\"\nkind = \"skill\"\nclass = \"carrier\"\nstatus = \"live\"";
    assert!(
        original.contains(needle),
        "P-VerifyInheritedState.md's agent-verify-skill entry shape changed — \
         update this test's needle to match"
    );
    let flipped = original.replacen(needle, replacement, 1);

    let dir = tempfile::tempdir().unwrap();
    let canon_root = dir.path().join("canon");
    fs::create_dir_all(&canon_root).unwrap();
    fs::write(canon_root.join("P-VerifyInheritedState.md"), &flipped).unwrap();

    let puck_home = tempfile::tempdir().unwrap();
    let assert = Command::from_std(support::puck(Some(puck_home.path()), true))
        .arg("canon")
        .arg("check-records")
        .arg("--canon-root")
        .arg(&canon_root)
        .arg("--repo-root")
        .arg(&repo_root)
        .args(["--min-records", "1"])
        .assert()
        .failure()
        .code(1);
    let output = assert.get_output();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let fail_lines: Vec<&str> = stdout.lines().filter(|l| l.starts_with("FAIL")).collect();
    assert_eq!(
        fail_lines.len(),
        1,
        "expected exactly one FAIL line (the session-level one), got:\n{stdout}"
    );
    assert!(
        fail_lines[0].contains(
            "agent-verify-skill skill-preload: plugin-public/agents/Puck.md is session-level, only a step counts"
        ),
        "got: {}",
        fail_lines[0]
    );
}

// ──────────────── R11 rev 3: tool:<Name> includes no-tools-line (ruling 4) ───
// Rev 6 (after Warden F2): the family is written on `Bash`/`Glob`, since
// `tool:Read`/`Write`/`Edit` are auto-granted names and fail `malformed-record`.

/// S-REC-14: `A.md` (`tools: Bash`, lists the skill) and `B.md` (NO
/// `tools:` line at all) — `tool:Bash` must include `B.md` (a definition
/// with no `tools:` line inherits every tool), and `B.md` does not list
/// the skill, so a declared `live` entry fails naming it.
#[test]
fn check_records_skill_preload_tool_actor_no_tools_line_is_included_and_fails() {
    let fx = Fixture::new();
    write_agent_with_tools(
        &fx,
        "plugin-public",
        "A",
        Some(&["Bash"]),
        &[],
        &["a-skill"],
    );
    write_agent_with_tools(&fx, "plugin-public", "B", None, &[], &[]);
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.canon_file(
        "principles/P-ToolNoLine.md",
        &canon_item(
            "P-ToolNoLine",
            "x is a thing.",
            &skill_record("live", "tool:Bash"),
        ),
    );
    fx.run(0).failure().code(1).stdout(predicate::str::contains(
        "a-skill skill-preload: plugin-public/agents/B.md does not list a-skill",
    ));
}

/// S-REC-15: the same fixture, `B.md` gains `disallowedTools: [Bash]` —
/// the exclusion still fires even with no `tools:` line, so `B.md` leaves
/// the `tool:Bash` set and the entry passes.
#[test]
fn check_records_skill_preload_tool_actor_disallowed_tools_excludes_no_tools_line_agent() {
    let fx = Fixture::new();
    write_agent_with_tools(
        &fx,
        "plugin-public",
        "A",
        Some(&["Bash"]),
        &[],
        &["a-skill"],
    );
    write_agent_with_tools(&fx, "plugin-public", "B", None, &["Bash"], &[]);
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.canon_file(
        "principles/P-ToolDisallowed.md",
        &canon_item(
            "P-ToolDisallowed",
            "x is a thing.",
            &skill_record("live", "tool:Bash"),
        ),
    );
    fx.run(0).success();
}

/// L1 (Warden): `B.md` HAS a `tools:` line listing `Read` AND
/// `disallowedTools: [Bash]`. The subtraction must apply on the explicit-list
/// arm too; every other subtraction fixture has no `tools:` line, so a
/// mutant that subtracts only on that arm would survive without this one.
#[test]
fn check_records_skill_preload_tool_actor_disallowed_tools_excludes_agent_that_lists_the_tool() {
    let fx = Fixture::new();
    write_agent_with_tools(
        &fx,
        "plugin-public",
        "A",
        Some(&["Bash"]),
        &[],
        &["a-skill"],
    );
    write_agent_with_tools(&fx, "plugin-public", "B", Some(&["Bash"]), &["Bash"], &[]);
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.canon_file(
        "principles/P-ToolListedAndDisallowed.md",
        &canon_item(
            "P-ToolListedAndDisallowed",
            "x is a thing.",
            &skill_record("live", "tool:Bash"),
        ),
    );
    fx.run(0).success();
}

/// The same fixture, `B.md` gets an EXPLICIT `tools: Glob` line (present,
/// but omits `Bash`) rather than no line at all — `B.md` is not in the
/// `tool:Bash` set on that ground, same outcome as the disallowed case but
/// via the other route out of the set.
#[test]
fn check_records_skill_preload_tool_actor_explicit_tools_line_omitting_name_excludes_it() {
    let fx = Fixture::new();
    write_agent_with_tools(
        &fx,
        "plugin-public",
        "A",
        Some(&["Bash"]),
        &[],
        &["a-skill"],
    );
    write_agent_with_tools(&fx, "plugin-public", "B", Some(&["Glob"]), &[], &[]);
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.canon_file(
        "principles/P-ToolOmits.md",
        &canon_item(
            "P-ToolOmits",
            "x is a thing.",
            &skill_record("live", "tool:Bash"),
        ),
    );
    fx.run(0).success();
}

// ───────────────────────────── R12: no-live-cover ───────────────────────────

#[test]
fn check_records_no_live_cover_fails_when_only_a_reaches_edge_exists() {
    let fx = Fixture::new();
    let record = format!(
        "schema = 1\n\n[[clause]]\nid = \"c1\"\ntext = \"{VALID_CLAUSE_TEXT}\"\n\n\
         [[implementation]]\nid = \"reacher\"\nkind = \"hook\"\nclass = \"carrier\"\n\
         status = \"live\"\npath = \"carried.md\"\n\n\
         [[implementation.reaches]]\nclause = \"c1\"\nanchor = \"{VALID_ANCHOR}\"\nscope = \"partial\"\n"
    );
    fx.canon_file(
        "principles/P-OnlyReaches.md",
        &canon_item("P-OnlyReaches", VALID_STATEMENT, &record),
    );
    fx.repo_file("carried.md", VALID_ANCHOR);
    fx.run(0)
        .failure()
        .code(1)
        .stdout(predicate::str::contains("c1 no-live-cover"));
}

#[test]
fn check_records_no_live_cover_fails_when_the_only_covering_entry_is_parked() {
    let fx = Fixture::new();
    let record = "schema = 1\n\n[[clause]]\nid = \"c1\"\ntext = \"x\"\n\n\
                  [[implementation]]\nid = \"parked-cover\"\nkind = \"gate\"\nclass = \"mechanism\"\n\
                  status = \"parked\"\ntracked-by = \"#3716\"\ncadence = \"each review\"\n\n\
                  [[implementation.covers]]\nclause = \"c1\"\n";
    fx.canon_file(
        "principles/P-ParkedCover.md",
        &canon_item("P-ParkedCover", "x is a thing.", record),
    );
    fx.run(0)
        .failure()
        .code(1)
        .stdout(predicate::str::contains("c1 no-live-cover"));
}

// ───────────────────────────── R18: wire-on-trunk ───────────────────────────

fn wire_fixture(fx: &Fixture) {
    let record = format!(
        "schema = 1\n\n[[clause]]\nid = \"c1\"\ntext = \"{VALID_CLAUSE_TEXT}\"\n\n\
         [[implementation]]\nid = \"live-carrier\"\nkind = \"prose\"\nclass = \"carrier\"\n\
         status = \"live\"\npath = \"carried.md\"\n\n\
         [[implementation.covers]]\nclause = \"c1\"\nanchor = \"{VALID_ANCHOR}\"\n\n\
         [[implementation]]\nid = \"wire-thing\"\nkind = \"gate\"\nclass = \"mechanism\"\n\
         status = \"wire\"\npath = \"carried.md\"\n\n\
         [[implementation.reaches]]\nclause = \"c1\"\nanchor = \"{VALID_ANCHOR}\"\nscope = \"future\"\n"
    );
    fx.canon_file(
        "principles/P-Wire.md",
        &canon_item("P-Wire", VALID_STATEMENT, &record),
    );
    fx.repo_file("carried.md", VALID_ANCHOR);
}

#[test]
fn check_records_wire_on_trunk_fails_on_main() {
    let fx = Fixture::new();
    wire_fixture(&fx);
    fx.init_git("main");
    fx.run(0)
        .failure()
        .code(1)
        .stdout(predicate::str::contains("wire-thing wire-on-trunk"));
}

#[test]
fn check_records_wire_passes_off_main() {
    let fx = Fixture::new();
    wire_fixture(&fx);
    fx.init_git("a-feature-branch");
    fx.run(0).success();
}

#[test]
fn check_records_wire_on_trunk_refuses_when_git_is_absent_from_path() {
    let fx = Fixture::new();
    wire_fixture(&fx);
    fx.init_git("main");
    fx.command()
        .args(["--min-records", "0"])
        .env("PATH", "/nonexistent-empty-dir-for-this-test")
        .assert()
        .failure()
        .code(2)
        .stdout(predicate::str::contains("refused:"));
}

// ───────────────────────────── R14: min-records ─────────────────────────────

#[test]
fn check_records_refused_min_records_floor_not_met() {
    let fx = Fixture::new();
    fx.canon_file(
        "principles/P-NoRecord.md",
        "---\nname: \"P-NoRecord\"\nstatement: |\n  Nothing enforced here.\nlast-reviewed: null\n---\n\n# P-NoRecord\n",
    );
    fx.run(1).failure().code(2).stdout(predicate::str::contains(
        "refused: 0 record(s) found, --min-records 1",
    ));
}

// ───────────────────────────── R15: unreadable file ─────────────────────────

#[test]
fn check_records_refused_on_an_unreadable_canon_file() {
    let fx = Fixture::new();
    write_valid_fixture(&fx);
    let unreadable = fx.canon_root.join("principles/P-Fixture.md");
    let mut perms = fs::metadata(&unreadable).unwrap().permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        perms.set_mode(0o000);
    }
    fs::set_permissions(&unreadable, perms).unwrap();

    let result = fx.run(0);

    // Restore before the tempdir drops, regardless of the assertion outcome
    // below — an unreadable file left behind would make `TempDir`'s own
    // drop-time cleanup fail on some platforms.
    let mut restore = fs::metadata(&unreadable).unwrap().permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        restore.set_mode(0o644);
    }
    fs::set_permissions(&unreadable, restore).unwrap();

    result
        .failure()
        .code(2)
        .stdout(predicate::str::contains("refused:"));
}

#[test]
fn check_records_refused_when_repo_root_is_not_a_directory() {
    let fx = Fixture::new();
    write_valid_fixture(&fx);
    let puck_home = tempfile::tempdir().unwrap();
    Command::from_std(support::puck(Some(puck_home.path()), true))
        .arg("canon")
        .arg("check-records")
        .arg("--canon-root")
        .arg(&fx.canon_root)
        .arg("--repo-root")
        .arg(fx.repo_root.join("carried.md")) // a file, not a directory — carried.md doesn't exist yet at repo_root level directly, but this path exists once write_valid_fixture ran
        .args(["--min-records", "0"])
        .assert()
        .failure()
        .code(2)
        .stdout(predicate::str::contains("refused:"));
}

#[test]
fn check_records_refused_when_repo_root_does_not_exist_at_all() {
    let fx = Fixture::new();
    write_valid_fixture(&fx);
    let puck_home = tempfile::tempdir().unwrap();
    Command::from_std(support::puck(Some(puck_home.path()), true))
        .arg("canon")
        .arg("check-records")
        .arg("--canon-root")
        .arg(&fx.canon_root)
        .arg("--repo-root")
        .arg("/nonexistent/does-not-exist-3716")
        .args(["--min-records", "0"])
        .assert()
        .failure()
        .code(2)
        .stdout(predicate::str::contains("refused:"));
}

// ───────────────────── R14 positive control: the live tree ─────────────────

/// The one test in this file that is NOT a synthetic fixture — the live
/// tree's own `plugin-public/canon` against this same repo checkout,
/// proving R14's "at least one real record" floor without hardcoding this
/// record's exact clause/implementation/edge counts, which change as the
/// record itself evolves (see the commit body for why those numbers are
/// deliberately not pinned here).
#[test]
fn check_records_live_tree_positive_control() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let canon_root = repo_root.join("plugin-public/canon");

    let puck_home = tempfile::tempdir().unwrap();
    let assert = Command::from_std(support::puck(Some(puck_home.path()), true))
        .arg("canon")
        .arg("check-records")
        .arg("--canon-root")
        .arg(&canon_root)
        .arg("--repo-root")
        .arg(&repo_root)
        .args(["--min-records", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("ok: "))
        .stdout(predicate::str::contains("record(s)"))
        .stdout(predicate::str::is_match("FAIL").unwrap().not());

    // Warden H1: parse the `ok:` line's own clause count rather than just
    // checking for the substring "record(s)" — a record that parsed but
    // carried zero clauses (the H1 defect) would still satisfy the checks
    // above, since it too prints "record(s)" and no `FAIL` line.
    let output = assert.get_output();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let ok_line = stdout
        .lines()
        .find(|l| l.starts_with("ok:"))
        .unwrap_or_else(|| panic!("no `ok:` line in stdout:\n{stdout}"));
    let clause_count: usize = ok_line
        .split(';')
        .nth(1)
        .and_then(|rest| rest.split(',').next())
        .and_then(|piece| piece.trim().split(' ').next())
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("could not parse clause count from `ok:` line: {ok_line}"));
    assert!(
        clause_count >= 1,
        "expected at least one clause in the live record, got {clause_count} from: {ok_line}"
    );
}

#[test]
fn check_records_two_independent_violations_in_two_files_both_report() {
    let fx = Fixture::new();
    write_valid_fixture(&fx); // clean, contributes no finding

    let second_record = "schema = 1\n\n[[clause]]\nid = \"c1\"\ntext = \"x\"\n\n\
                          [[implementation]]\nid = \"live-no-path\"\nkind = \"prose\"\n\
                          class = \"carrier\"\nstatus = \"live\"\n\n\
                          [[implementation.covers]]\nclause = \"c1\"\n";
    fx.canon_file(
        "principles/P-Second.md",
        &canon_item("P-Second", "x is a thing.", second_record),
    );

    // A second, fully independent defect in a THIRD file — a wrong schema
    // value, which (unlike a dangling clause reference) leaves every other
    // clause/edge otherwise valid, so it contributes exactly one finding
    // rather than a knock-on `no-live-cover` alongside it.
    let third_record = valid_record_toml().replacen("schema = 1", "schema = 2", 1);
    fx.canon_file(
        "principles/P-Third.md",
        &canon_item("P-Third", VALID_STATEMENT, &third_record),
    );

    let assert = fx.run(0).failure().code(1);
    let output = assert.get_output();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let fail_lines: Vec<&str> = stdout.lines().filter(|l| l.starts_with("FAIL")).collect();
    assert!(
        fail_lines
            .iter()
            .any(|l| l.contains("P-Second.md") && l.contains("status-fields")),
        "expected a status-fields FAIL for P-Second.md, got:\n{stdout}"
    );
    assert!(
        fail_lines
            .iter()
            .any(|l| l.contains("P-Third.md") && l.contains("malformed-record: schema 2")),
        "expected a malformed-record FAIL for P-Third.md, got:\n{stdout}"
    );
    assert_eq!(
        fail_lines.len(),
        2,
        "expected exactly two FAIL lines, one per violating file, got:\n{stdout}"
    );
}

// ─────────────────────── R13: reason id membership ──────────────────────────

/// Every reason id this crate can ever print is one of the closed ten —
/// pinned here as a compile-time-adjacent guard rather than a runtime
/// string scrape, since the enum itself IS the closed set (see
/// `canon_record_check_core::ReasonId`).
#[test]
fn check_records_reason_ids_are_exactly_the_closed_set_of_ten() {
    let expected = [
        "malformed-block",
        "malformed-record",
        "bad-id",
        "clause-not-in-statement",
        "path-unresolved",
        "anchor-not-found",
        "status-fields",
        "skill-preload",
        "no-live-cover",
        "wire-on-trunk",
    ];
    assert_eq!(canon_record_check_core::ReasonId::ALL.len(), expected.len());
    for (reason, name) in canon_record_check_core::ReasonId::ALL.iter().zip(expected) {
        assert_eq!(reason.as_str(), name);
    }
}

// ═══════════ Live-record scenarios S-REC-1…15 (spec rev 3, §2) ═══════════════
//
// The synthetic tests above prove each RULE. These prove the spec's named
// SCENARIOS against the real `P-VerifyInheritedState.md` record and the real
// files it names — a synthetic fixture cannot show that a real anchor still
// sits in a real file. Each scenario runs against `LiveCopy`: the real record
// plus a copy of every file the record names and every agent definition, in a
// temp repo root, so a mutation (a rename, an edit, a `skills:` line) never
// touches the checkout under test. The unmutated S-REC-1 run reads the real
// tree directly.

const LIVE_RECORD_REL: &str = "plugin-public/canon/principles/P-VerifyInheritedState.md";
const LIVE_RECORD_NAME: &str = "principles/P-VerifyInheritedState.md";

fn real_repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// `text` with the first `from` replaced by `to`. Panics when `from` is
/// absent, so a scenario whose seeded mutation silently found nothing to
/// mutate fails loudly instead of passing as the clean case.
fn replace_once(text: &str, from: &str, to: &str) -> String {
    assert!(
        text.contains(from),
        "seed text not found, the scenario would test nothing: {from:?}"
    );
    text.replacen(from, to, 1)
}

/// Inserts `line` as the last frontmatter line of an agent definition.
fn add_frontmatter_line(text: &str, line: &str) -> String {
    let (head, tail) = text.split_once("\n---\n").unwrap();
    format!("{head}\n{line}\n---\n{tail}")
}

struct LiveCopy {
    fx: Fixture,
    record: String,
}

impl LiveCopy {
    /// Copies the record, every `path`/`step.path` it names, and every
    /// `*.md` directly under both agents directories.
    fn new() -> Self {
        let real = real_repo_root();
        let record = fs::read_to_string(real.join(LIVE_RECORD_REL)).unwrap();
        let fx = Fixture::new();
        let mut rels: Vec<String> = Vec::new();
        for line in record.lines() {
            let trimmed = line.trim_start();
            if let Some(p) = trimmed
                .strip_prefix("path = \"")
                .and_then(|rest| rest.split('"').next())
            {
                rels.push(p.to_string());
            }
        }
        for dir in ["plugin-public/agents", "plugin-private/agents"] {
            for entry in real_agent_dir_entries(&real, dir) {
                let p = entry.unwrap().path();
                if p.extension().is_some_and(|e| e == "md") {
                    rels.push(format!(
                        "{dir}/{}",
                        p.file_name().unwrap().to_str().unwrap()
                    ));
                }
            }
        }
        assert!(
            rels.iter().any(|r| r == "plugin-public/hooks/task-load"),
            "the live record no longer names task-load; update LiveCopy's seed"
        );
        for rel in rels {
            fx.repo_file(&rel, &fs::read_to_string(real.join(&rel)).unwrap());
        }
        Self { fx, record }
    }

    fn repo_path(&self, rel: &str) -> PathBuf {
        self.fx.repo_root.join(rel)
    }

    fn edit_repo_file(&self, rel: &str, f: impl FnOnce(&str) -> String) {
        let p = self.repo_path(rel);
        let text = fs::read_to_string(&p).unwrap();
        fs::write(p, f(&text)).unwrap();
    }

    fn edit_record(&mut self, f: impl FnOnce(&str) -> String) {
        self.record = f(&self.record);
    }

    fn run(&self, min_records: usize) -> assert_cmd::assert::Assert {
        self.fx.canon_file(LIVE_RECORD_NAME, &self.record);
        self.fx.run(min_records)
    }
}

fn fail_lines_of(assert: &assert_cmd::assert::Assert) -> Vec<String> {
    String::from_utf8_lossy(&assert.get_output().stdout)
        .lines()
        .filter(|l| l.starts_with("FAIL"))
        .map(str::to_string)
        .collect()
}

const SESSION_LEVEL_LINE: &str = "FAIL principles/P-VerifyInheritedState.md agent-verify-skill skill-preload: plugin-public/agents/Puck.md is session-level, only a step counts";
const AGENT_VERIFY_STEP_SENTENCE: &str = "Before relaying a completion report, load agent-verify.";

const AGENT_VERIFY_ENTRY_STATUS_PARKED: &str =
    "id = \"agent-verify-skill\"\nkind = \"skill\"\nclass = \"carrier\"\nstatus = \"parked\"";
const AGENT_VERIFY_ENTRY_STATUS_LIVE: &str =
    "id = \"agent-verify-skill\"\nkind = \"skill\"\nclass = \"carrier\"\nstatus = \"live\"";

/// S-REC-1, R2 (population floor), R14 (real `ok:` line): the real tree, no copy.
#[test]
fn check_records_s_rec_1_live_tree_ok_line_counts() {
    let repo_root = real_repo_root();
    let canon_root = repo_root.join("plugin-public/canon");
    let puck_home = tempfile::tempdir().unwrap();
    let assert = Command::from_std(support::puck(Some(puck_home.path()), true))
        .arg("canon")
        .arg("check-records")
        .arg("--canon-root")
        .arg(&canon_root)
        .arg("--repo-root")
        .arg(&repo_root)
        .args(["--min-records", "1"])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).to_string();
    let ok_lines: Vec<&str> = stdout.lines().filter(|l| l.starts_with("ok:")).collect();
    assert_eq!(ok_lines.len(), 1, "expected exactly one ok line: {stdout}");
    let rest = ok_lines[0]
        .strip_prefix("ok: 1 record(s) over ")
        .unwrap_or_else(|| panic!("not the 1-record ok line: {}", ok_lines[0]));
    let (n, tail) = rest.split_once(" canon file(s); ").unwrap();
    assert_eq!(tail, "4 clause(s), 7 implementation(s), 20 edge(s)");

    // R2 bullet 2: the population is at least what `find plugin-public/canon
    // -name '*.md' -not -path '*/.*'` returns.
    fn count_md(dir: &Path) -> usize {
        let mut total = 0;
        for entry in fs::read_dir(dir).unwrap() {
            let p = entry.unwrap().path();
            let hidden = p
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with('.'));
            if hidden {
                continue;
            }
            if p.is_dir() {
                total += count_md(&p);
            } else if p.extension().is_some_and(|e| e == "md") {
                total += 1;
            }
        }
        total
    }
    let population: usize = n.parse().unwrap();
    assert!(
        population >= count_md(&canon_root),
        "population {population} below the find count"
    );
}

/// The unmutated copy passes with the same counts: proves `LiveCopy` is a
/// faithful stand-in, so every red below is the seeded mutation and not a
/// copy fault.
#[test]
fn check_records_s_rec_live_copy_baseline_is_clean() {
    let lc = LiveCopy::new();
    lc.run(1).success().stdout(predicate::str::contains(
        "ok: 1 record(s) over 1 canon file(s); 4 clause(s), 7 implementation(s), 20 edge(s)",
    ));
}

/// S-REC-2 (R8 bullet 1 on the live record): the hook is gone.
#[test]
fn check_records_s_rec_2_renamed_hook_is_path_unresolved() {
    let lc = LiveCopy::new();
    fs::rename(
        lc.repo_path("plugin-public/hooks/task-load"),
        lc.repo_path("plugin-public/hooks/task-loadd"),
    )
    .unwrap();
    let a = lc.run(1).failure().code(1);
    assert_eq!(
        fail_lines_of(&a),
        vec![
            "FAIL principles/P-VerifyInheritedState.md task-load-task-row-cue path-unresolved: plugin-public/hooks/task-load"
                .to_string()
        ]
    );
}

/// S-REC-3: the sentence the c1 edge anchors on is edited in the hook.
#[test]
fn check_records_s_rec_3_edited_hook_sentence_is_anchor_not_found() {
    let lc = LiveCopy::new();
    lc.edit_repo_file("plugin-public/hooks/task-load", |t| {
        replace_once(
            t,
            "A task row is a claim a previous session filed",
            "A task row is a note an earlier session filed",
        )
    });
    let a = lc.run(1).failure().code(1);
    let lines = fail_lines_of(&a);
    assert!(
        lines.iter().any(|l| l
            == "FAIL principles/P-VerifyInheritedState.md task-load-task-row-cue c1 anchor-not-found: plugin-public/hooks/task-load"),
        "got: {lines:?}"
    );
}

/// S-REC-4 (R9 bullet 2): resident rule 3 cut to its heading. c1's anchor runs
/// from the heading into the roster sentence, so it goes red with c2/c3/c5.
#[test]
fn check_records_s_rec_4_resident_rule_3_reduced_to_heading() {
    let lc = LiveCopy::new();
    lc.edit_repo_file("plugin-public/rules/puck-resident.md", |t| {
        let heading =
            "**3. Re-verify what came from outside this context before anything rests on it.**";
        let (before, after_heading) = t.split_once(heading).unwrap();
        let (_, from_rule_4) = after_heading.split_once("**4.").unwrap();
        format!("{before}{heading}\n\n**4.{from_rule_4}")
    });
    let a = lc.run(1).failure().code(1);
    let mut lines = fail_lines_of(&a);
    lines.sort();
    let expected: Vec<String> = ["c1", "c2", "c3", "c5"]
        .iter()
        .map(|c| {
            format!(
                "FAIL principles/P-VerifyInheritedState.md resident-rule-3 {c} anchor-not-found: plugin-public/rules/puck-resident.md"
            )
        })
        .collect();
    assert_eq!(lines, expected);
}

/// R9 bullet 3, live: a whole-sentence reflow of an anchored sentence is exit 0.
#[test]
fn check_records_s_rec_live_reflowed_anchor_sentence_still_passes() {
    let lc = LiveCopy::new();
    lc.edit_repo_file("plugin-public/rules/puck-resident.md", |t| {
        replace_once(
            t,
            "Check state against the live system; check a rule",
            "Check state against\nthe live system;\ncheck a rule",
        )
    });
    lc.run(1).success();
}

fn without_resident_rule_3(record: &str) -> String {
    let next = "[[implementation]]\nid = \"resident-rule-1-register\"";
    let (before, rest) = record
        .split_once("[[implementation]]\nid = \"resident-rule-3\"")
        .unwrap();
    let (_, after) = rest.split_once(next).unwrap();
    format!("{before}{next}{after}")
}

/// S-REC-5 (R12 bullet 1): with the only `covers`-holding live entry gone, all
/// four clauses lose their live cover; the parked entry's `covers` do not count.
#[test]
fn check_records_s_rec_5_removed_resident_rule_3_leaves_no_live_cover() {
    let mut lc = LiveCopy::new();
    lc.edit_record(without_resident_rule_3);
    let a = lc.run(1).failure().code(1);
    let lines = fail_lines_of(&a);
    assert_eq!(lines.len(), 4, "got: {lines:?}");
    for c in ["c1", "c2", "c3", "c5"] {
        assert!(
            lines
                .iter()
                .any(|l| l.contains(&format!(" {c} no-live-cover"))),
            "no no-live-cover line for {c}: {lines:?}"
        );
    }
}

/// R12 bullet 2: one `reaches` edge on stash-load changed to `covers` gives
/// c1 a live cover again, so three `no-live-cover` lines, not four.
#[test]
fn check_records_r12_one_reaches_edge_made_covers_leaves_three_uncovered() {
    let mut lc = LiveCopy::new();
    lc.edit_record(|r| {
        let r = without_resident_rule_3(r);
        replace_once(
            &r,
            "[[implementation.reaches]]\nclause = \"c1\"\nanchor = \"Everything above is a PRIOR SESSION'S RELAYED CLAIM, including one you\"\nscope = \"The prior-session carrier instance.\"",
            "[[implementation.covers]]\nclause = \"c1\"\nanchor = \"Everything above is a PRIOR SESSION'S RELAYED CLAIM, including one you\"",
        )
    });
    let a = lc.run(1).failure().code(1);
    let lines = fail_lines_of(&a);
    assert_eq!(lines.len(), 3, "got: {lines:?}");
    assert!(!lines.iter().any(|l| l.contains(" c1 no-live-cover")));
    for c in ["c2", "c3", "c5"] {
        assert!(
            lines
                .iter()
                .any(|l| l.contains(&format!(" {c} no-live-cover"))),
            "missing {c}: {lines:?}"
        );
    }
}

/// S-REC-6 / R11 bullets 1-2: the computed `can-dispatch` set on the real
/// definitions is `{Puck.md}`. Declared `parked` (the record as shipped) it
/// passes (baseline test above); declared `live` it names Puck as session-level.
#[test]
fn check_records_s_rec_6_can_dispatch_live_names_session_level_puck() {
    let mut lc = LiveCopy::new();
    lc.edit_record(|r| {
        replace_once(
            r,
            AGENT_VERIFY_ENTRY_STATUS_PARKED,
            AGENT_VERIFY_ENTRY_STATUS_LIVE,
        )
    });
    let a = lc.run(1).failure().code(1);
    assert_eq!(fail_lines_of(&a), vec![SESSION_LEVEL_LINE.to_string()]);
}

/// S-REC-7 / R11 bullet 4: `agent-verify` on Forge, Rune, Bolt and Glitch does
/// not change the entry — they are not in the `can-dispatch` set.
#[test]
fn check_records_s_rec_7_implementers_listing_the_skill_changes_nothing() {
    let lc = LiveCopy::new();
    for name in ["Forge", "Rune", "Bolt", "Glitch"] {
        lc.edit_repo_file(&format!("plugin-public/agents/{name}.md"), |t| {
            replace_once(t, "skills: [", "skills: [agent-verify, ")
        });
    }
    lc.run(1).success();
}

/// S-REC-12 / R11 bullet 3: a `skills:` line created on `Puck.md` is no
/// evidence; the entry stays `parked` and passes.
#[test]
fn check_records_s_rec_12_puck_skills_line_is_not_evidence_parked_passes() {
    let lc = LiveCopy::new();
    give_puck_a_skills_line(&lc);
    lc.run(1).success();
}

/// S-REC-13: the same edit, declared `live`, gives the S-REC-6 line unchanged.
#[test]
fn check_records_s_rec_13_puck_skills_line_is_not_evidence_live_fails() {
    let mut lc = LiveCopy::new();
    give_puck_a_skills_line(&lc);
    lc.edit_record(|r| {
        replace_once(
            r,
            AGENT_VERIFY_ENTRY_STATUS_PARKED,
            AGENT_VERIFY_ENTRY_STATUS_LIVE,
        )
    });
    let a = lc.run(1).failure().code(1);
    assert_eq!(fail_lines_of(&a), vec![SESSION_LEVEL_LINE.to_string()]);
}

/// Adds `skills: [agent-verify]` to the copied `Puck.md`. Asserts first that
/// it has no `skills:` line: `add_frontmatter_line` appends, and a
/// pre-existing line would make the appended one a duplicate key (a refusal
/// under R11 rev 4), so a test built on it would stop exercising the
/// session-level rule it claims to.
fn give_puck_a_skills_line(lc: &LiveCopy) {
    lc.edit_repo_file("plugin-public/agents/Puck.md", |t| {
        assert!(
            !t.lines().any(|l| l.starts_with("skills:")),
            "Puck.md already carries a skills: line; this test would go vacuous"
        );
        add_frontmatter_line(t, "skills: [agent-verify]")
    });
}

fn with_agent_verify_step(record: &str, status_from: &str, status_to: &str) -> String {
    let with_status = replace_once(record, status_from, status_to);
    replace_once(
        &with_status,
        "actors = \"can-dispatch\"\n",
        &format!(
            "actors = \"can-dispatch\"\nstep = {{ path = \"plugin-public/agents/Puck.md\", anchor = \"{AGENT_VERIFY_STEP_SENTENCE}\" }}\n"
        ),
    )
}

/// R11 bullet 5, parked half: a found step naming the skill computes live, so
/// the `parked` declaration is wrong.
#[test]
fn check_records_r11_live_tree_found_step_makes_parked_entry_fail() {
    let mut lc = LiveCopy::new();
    lc.edit_repo_file("plugin-public/agents/Puck.md", |t| {
        format!("{t}\n{AGENT_VERIFY_STEP_SENTENCE}\n")
    });
    lc.edit_record(|r| {
        with_agent_verify_step(
            r,
            AGENT_VERIFY_ENTRY_STATUS_PARKED,
            AGENT_VERIFY_ENTRY_STATUS_PARKED,
        )
    });
    let a = lc.run(1).failure().code(1);
    assert_eq!(
        fail_lines_of(&a),
        vec![
            "FAIL principles/P-VerifyInheritedState.md agent-verify-skill skill-preload: computes live via step"
                .to_string()
        ]
    );
}

/// R11 bullet 5, live half: the same step, declared `live`, passes.
#[test]
fn check_records_r11_live_tree_found_step_makes_live_entry_pass() {
    let mut lc = LiveCopy::new();
    lc.edit_repo_file("plugin-public/agents/Puck.md", |t| {
        format!("{t}\n{AGENT_VERIFY_STEP_SENTENCE}\n")
    });
    lc.edit_record(|r| {
        with_agent_verify_step(
            r,
            AGENT_VERIFY_ENTRY_STATUS_PARKED,
            AGENT_VERIFY_ENTRY_STATUS_LIVE,
        )
    });
    lc.run(1).success();
}

/// S-REC-8: the record block deleted from the real item is a refusal, not a
/// silent green.
#[test]
fn check_records_s_rec_8_deleted_record_block_refuses_at_the_floor() {
    let mut lc = LiveCopy::new();
    lc.edit_record(|r| {
        let (before, rest) = r.split_once("```toml implementation").unwrap();
        let (_, after) = rest.split_once("\n```\n").unwrap();
        format!("{before}{after}")
    });
    lc.run(1).failure().code(2).stdout(predicate::str::contains(
        "refused: 0 record(s) found, --min-records 1",
    ));
}

/// S-REC-10: forty canon files with no `toml` block, floor 0.
#[test]
fn check_records_s_rec_10_forty_recordless_files_ok_line_is_all_zeros() {
    let fx = Fixture::new();
    for i in 0..40 {
        fx.canon_file(
            &format!("principles/P-No{i}.md"),
            &format!("---\nname: \"P-No{i}\"\nstatement: |\n  Nothing enforced.\nlast-reviewed: null\n---\n\n# P-No{i}\n"),
        );
    }
    fx.run(0).success().stdout(predicate::str::contains(
        "ok: 0 record(s) over 40 canon file(s); 0 clause(s), 0 implementation(s), 0 edge(s)",
    ));
}

/// S-REC-11: the statement rewritten so c2's sentence no longer appears.
#[test]
fn check_records_s_rec_11_statement_without_c2_sentence_fails() {
    let mut lc = LiveCopy::new();
    lc.edit_record(|r| {
        replace_once(
            r,
            "An assertion is not evidence regardless of who produced it, including you in\n  an earlier session: a self-authored claim reads as already-verified and is\n  not.\n",
            "A producer's assertion proves nothing.\n",
        )
    });
    let a = lc.run(1).failure().code(1);
    let lines = fail_lines_of(&a);
    assert_eq!(lines.len(), 1, "got: {lines:?}");
    assert!(
        lines[0]
            .starts_with("FAIL principles/P-VerifyInheritedState.md c2 clause-not-in-statement"),
        "got: {}",
        lines[0]
    );
}

/// R7 bullet 1: one word of the sentence `c5` quotes changed in the statement.
#[test]
fn check_records_r7_one_word_changed_in_the_c5_statement_sentence_fails() {
    let mut lc = LiveCopy::new();
    lc.edit_record(|r| {
        replace_once(
            r,
            "Never choose the label instead of the attempt",
            "Never pick the label instead of the attempt",
        )
    });
    let a = lc.run(1).failure().code(1);
    let lines = fail_lines_of(&a);
    assert_eq!(lines.len(), 1, "got: {lines:?}");
    assert!(
        lines[0]
            .starts_with("FAIL principles/P-VerifyInheritedState.md c5 clause-not-in-statement"),
        "got: {}",
        lines[0]
    );
}

// ═══════════════ Spec rev 4: R5 nameless skill, R11 accepted shapes ═════════════

/// A fixture whose `kind = "skill"` entry names `path`, with a real
/// `SKILL.md` at `--repo-root` (so the anchor is findable and R8/R9 have
/// nothing to say), a second live entry covering `c1` (so declaring the
/// skill entry `parked` does not add a `no-live-cover` line), and a `Lead`
/// agent that does not list the skill.
fn nameless_skill_fixture(status: &str, path: &str) -> Fixture {
    let fx = Fixture::new();
    write_agent(&fx, "plugin-public", "Lead", false, &[]);
    let skill_md = "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n";
    fx.repo_file("SKILL.md", skill_md);
    fx.repo_file("plugin-public/skills/a-skill/SKILL.md", skill_md);
    fx.repo_file("carried.md", "backup cover anchor\n");
    fx.canon_file(
        "principles/P-Nameless.md",
        &canon_item(
            "P-Nameless",
            "x is a thing.",
            &skill_record_with_backup_cover_at(status, "can-dispatch", path),
        ),
    );
    fx
}

fn skill_record_with_backup_cover_at(status: &str, actors: &str, path: &str) -> String {
    format!(
        "{}\n[[implementation]]\nid = \"backup-cover\"\nkind = \"prose\"\nclass = \"carrier\"\n\
         status = \"live\"\npath = \"carried.md\"\n\n\
         [[implementation.covers]]\nclause = \"c1\"\nanchor = \"backup cover anchor\"\n",
        skill_record_at(status, actors, path)
    )
}

fn assert_names_no_skill(status: &str, path: &str) {
    let fx = nameless_skill_fixture(status, path);
    let a = fx.run(0).failure().code(1);
    // Exactly the one line: malformed under this status, and R11 (which
    // would print a `skill-preload` line for `live`) is never evaluated.
    assert_eq!(
        fail_lines_of(&a),
        vec![format!(
            "FAIL principles/P-Nameless.md a-skill malformed-record: path {path} names no skill"
        )]
    );
}

/// S-REC-18 / R5: `SKILL.md` with no parent directory, declared `parked`.
#[test]
fn check_records_s_rec_18_skill_path_with_no_directory_parked_is_malformed() {
    assert_names_no_skill("parked", "SKILL.md");
}

/// R5: the same path declared `live` — malformed under every status.
#[test]
fn check_records_r5_skill_path_with_no_directory_live_is_malformed() {
    assert_names_no_skill("live", "SKILL.md");
}

#[test]
fn check_records_r5_skill_path_with_dot_parent_is_malformed() {
    assert_names_no_skill("parked", "./SKILL.md");
}

#[test]
fn check_records_r5_skill_path_with_dotdot_parent_is_malformed() {
    assert_names_no_skill("parked", "../SKILL.md");
}

/// R5 positive control: a path that yields `a-skill` is not malformed, and
/// R11 runs for it — declared `live` with a non-listing `Lead`, it fails
/// `skill-preload` naming the computed skill.
#[test]
fn check_records_r5_skill_path_with_a_directory_yields_the_skill_name() {
    let fx = nameless_skill_fixture("live", "plugin-public/skills/a-skill/SKILL.md");
    let a = fx.run(0).failure().code(1);
    assert_eq!(
        fail_lines_of(&a),
        vec![
            "FAIL principles/P-Nameless.md a-skill skill-preload: plugin-public/agents/Lead.md does not list a-skill"
                .to_string()
        ]
    );
}

/// The `tool:Bash` fixture of S-REC-14: `A.md` lists the skill, `B.md` does
/// not; the entry is declared `live`. `a_frontmatter`/`b_frontmatter` are
/// the raw lines between the `---` fences of each definition.
fn shape_fixture(a_frontmatter: &str, b_frontmatter: &str) -> Fixture {
    let fx = Fixture::new();
    for (name, fm) in [("A", a_frontmatter), ("B", b_frontmatter)] {
        fx.repo_file(
            &format!("plugin-public/agents/{name}.md"),
            &format!("---\nname: {name}\ndescription: x\n{fm}---\n\nbody\n"),
        );
    }
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.canon_file(
        "principles/P-Shape.md",
        &canon_item(
            "P-Shape",
            "x is a thing.",
            &skill_record("live", "tool:Bash"),
        ),
    );
    fx
}

const A_LISTS_SKILL: &str = "tools: Bash\nskills: [a-skill]\n";

/// R11 rev 4: exit 2, the single locked refusal line, and nothing else on
/// stdout — no `FAIL` line and no `ok:` line.
fn assert_unparsed(a_frontmatter: &str, b_frontmatter: &str, key: &str, file: &str) {
    let fx = shape_fixture(a_frontmatter, b_frontmatter);
    let a = fx.run(0).failure().code(2);
    assert_eq!(
        String::from_utf8_lossy(&a.get_output().stdout),
        format!("refused: unparsed {key} in {file}\n")
    );
}

/// R11 rev 5: exit 2 and the single block-wide refusal line with its locator.
fn assert_unparsed_frontmatter(
    a_frontmatter: &str,
    b_frontmatter: &str,
    file: &str,
    locator: &str,
) {
    let fx = shape_fixture(a_frontmatter, b_frontmatter);
    let a = fx.run(0).failure().code(2);
    assert_eq!(
        String::from_utf8_lossy(&a.get_output().stdout),
        format!("refused: unparsed frontmatter in {file}: {locator}\n")
    );
}

/// S-REC-17: a block list.
#[test]
fn check_records_r11_unparsed_tools_block_list_refuses() {
    assert_unparsed(
        A_LISTS_SKILL,
        "tools:\n  - Read\n",
        "tools",
        "plugin-public/agents/B.md",
    );
}

#[test]
fn check_records_r11_unparsed_tools_tab_indented_block_list_refuses() {
    assert_unparsed(
        A_LISTS_SKILL,
        "tools:\n\t- Read\n",
        "tools",
        "plugin-public/agents/B.md",
    );
}

#[test]
fn check_records_r11_unparsed_tools_bare_key_refuses() {
    assert_unparsed(
        A_LISTS_SKILL,
        "tools:\n",
        "tools",
        "plugin-public/agents/B.md",
    );
}

#[test]
fn check_records_r11_unparsed_tools_trailing_comment_refuses() {
    assert_unparsed(
        A_LISTS_SKILL,
        "tools: Read, Write # and Edit\n",
        "tools",
        "plugin-public/agents/B.md",
    );
}

#[test]
fn check_records_r11_unparsed_tools_folded_scalar_refuses() {
    assert_unparsed(
        A_LISTS_SKILL,
        "tools: >\n  Read\n",
        "tools",
        "plugin-public/agents/B.md",
    );
}

#[test]
fn check_records_r11_unparsed_tools_literal_scalar_refuses() {
    assert_unparsed(
        A_LISTS_SKILL,
        "tools: |\n  Read\n",
        "tools",
        "plugin-public/agents/B.md",
    );
}

#[test]
fn check_records_r11_unparsed_tools_specifier_with_a_comma_refuses() {
    assert_unparsed(
        A_LISTS_SKILL,
        "tools: Read, Agent(Forge, Rune)\n",
        "tools",
        "plugin-public/agents/B.md",
    );
}

#[test]
fn check_records_r11_unparsed_tools_empty_brackets_refuses() {
    assert_unparsed(
        A_LISTS_SKILL,
        "tools: []\n",
        "tools",
        "plugin-public/agents/B.md",
    );
}

#[test]
fn check_records_r11_unparsed_tools_quoted_element_refuses() {
    assert_unparsed(
        A_LISTS_SKILL,
        "tools: \"Read\", Write\n",
        "tools",
        "plugin-public/agents/B.md",
    );
}

#[test]
fn check_records_r11_unparsed_tools_duplicated_key_refuses() {
    assert_unparsed(
        A_LISTS_SKILL,
        "tools: Read, Write\ntools: Read, Write\n",
        "tools",
        "plugin-public/agents/B.md",
    );
}

/// Not in the spec's list: an unclosed bracket. Read as a bare list it
/// would hold the element `[Read`, silently dropping `Read` from the set.
#[test]
fn check_records_r11_unparsed_tools_unclosed_bracket_refuses() {
    assert_unparsed(
        A_LISTS_SKILL,
        "tools: [Read, Write\n",
        "tools",
        "plugin-public/agents/B.md",
    );
}

#[test]
fn check_records_r11_unparsed_skills_block_list_refuses() {
    assert_unparsed(
        "tools: Read\nskills:\n  - a-skill\n",
        "tools: Read\n",
        "skills",
        "plugin-public/agents/A.md",
    );
}

#[test]
fn check_records_r11_unparsed_disallowed_tools_trailing_comment_refuses() {
    assert_unparsed(
        A_LISTS_SKILL,
        "tools: Read\ndisallowedTools: Agent # keep\n",
        "disallowedTools",
        "plugin-public/agents/B.md",
    );
}

/// "The first offending file and key": files are visited in path order and
/// keys in the order tools, skills, disallowedTools — not directory order.
#[test]
fn check_records_r11_refusal_names_the_first_offending_file_and_key() {
    let fx = shape_fixture(
        "tools: Read\nskills: [a-skill]\ndisallowedTools: Agent # x\n",
        "tools:\nskills:\n  - a-skill\n",
    );
    fx.repo_file(
        "plugin-public/agents/Z.md",
        "---\nname: Z\ntools: [Read\n---\n",
    );
    let a = fx.run(0).failure().code(2);
    assert_eq!(
        String::from_utf8_lossy(&a.get_output().stdout),
        "refused: unparsed disallowedTools in plugin-public/agents/A.md\n"
    );
}

/// A bracketed and a bare list parse to the same elements: both agents are
/// in the `tool:Bash` set (and would be in `tool:Glob`), and only `B.md`
/// fails to list the skill.
#[test]
fn check_records_r11_bracketed_and_bare_tools_lists_parse_alike() {
    let fx = shape_fixture(
        "tools: Bash, Glob\nskills: [a-skill]\n",
        "tools: [Bash, Glob]\n",
    );
    let a = fx.run(0).failure().code(1);
    assert_eq!(
        fail_lines_of(&a),
        vec![
            "FAIL principles/P-Shape.md a-skill skill-preload: plugin-public/agents/B.md does not list a-skill"
                .to_string()
        ]
    );
}

/// The live positive control's guard, keyed on a PARSED record: the library's
/// own reader returns the in-scope records' implementation entries, and the
/// guard asks whether one of them is a `kind = "skill"` entry that survived R5
/// and R6. Never a substring of any file — `RECORD-FORMAT.md` carries
/// `kind = "skill"` in prose (its fence is `text`) and satisfied the old
/// substring guard while the reader never ran (Warden Q4).
fn canon_root_holds_a_skill_entry(canon_root: &Path, repo_root: &Path) -> bool {
    canon_record_check_core::implementation_entries(canon_root, repo_root)
        .unwrap()
        .iter()
        .any(|entry| entry.kind == "skill")
}

/// R11 rev 5 positive control: the closed grammar matches the tree the check
/// lands on. Runs the real canon root against the real repo root and asserts
/// no `refused: unparsed` line, a non-empty definition population, and that
/// the canon root holds a skill entry so the reader ran. Pins neither the
/// definition count nor the shape distribution: adding a definition inside
/// the grammar must not turn it red.
#[test]
fn check_records_r11_live_tree_agent_definitions_all_parse() {
    let real = real_repo_root();
    let mut definitions = 0;
    for dir in ["plugin-public/agents", "plugin-private/agents"] {
        for entry in real_agent_dir_entries(&real, dir) {
            if entry.unwrap().path().extension().is_some_and(|e| e == "md") {
                definitions += 1;
            }
        }
    }
    assert!(definitions > 0, "no agent definitions under the real tree");
    // Non-vacuity: the reader only runs when some record holds a
    // `kind = "skill"` entry (R11), so without one this control would pass
    // having read no definition.
    assert!(
        canon_root_holds_a_skill_entry(&real.join("plugin-public/canon"), &real),
        "no parsed record under the real canon root holds a kind = \"skill\" entry, so the agent definitions are never read"
    );
    let puck_home = tempfile::tempdir().unwrap();
    let assert = Command::from_std(support::puck(Some(puck_home.path()), true))
        .arg("canon")
        .arg("check-records")
        .arg("--canon-root")
        .arg(real.join("plugin-public/canon"))
        .arg("--repo-root")
        .arg(&real)
        .args(["--min-records", "1"])
        .assert();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();
    assert!(
        !stdout.contains("refused: unparsed"),
        "a real agent definition is outside the accepted shapes:\n{stdout}"
    );
    assert_eq!(
        assert.get_output().status.code(),
        Some(0),
        "stdout:\n{stdout}"
    );
}

/// `tools: Read` is an accepted value on its own; under rev 5 the refusal
/// names the indented line that follows it, because the first failing line
/// names the refusal and that line is not a roster line (line 5 of the file:
/// `name`, `description`, `tools`, then the item).
#[test]
fn check_records_r11_tools_valid_value_followed_by_an_indented_item_names_that_line() {
    assert_unparsed_frontmatter(
        A_LISTS_SKILL,
        "tools: Read\n  - Write\n",
        "plugin-public/agents/B.md",
        "line 5",
    );
}

// ───────────────── R11 rev 5: the closed frontmatter grammar ─────────────────

/// Writes each `(repo-relative path, content)` in the order given — so a
/// test can create `A.md` before `Z.md` and not depend on `read_dir` order —
/// plus a real skill, and one record with the entry declared `live`.
fn raw_agents_fixture(files: &[(&str, &str)], record: &str) -> Fixture {
    let fx = Fixture::new();
    for (rel, content) in files {
        fx.repo_file(rel, content);
    }
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.canon_file(
        "principles/P-Raw.md",
        &canon_item("P-Raw", "x is a thing.", record),
    );
    fx
}

/// The refusal line and nothing else on stdout: no `FAIL`, no `ok:`.
fn assert_refused_only(fx: &Fixture, line: &str) {
    let a = fx.run(0).failure().code(2);
    assert_eq!(
        String::from_utf8_lossy(&a.get_output().stdout),
        format!("refused: {line}\n")
    );
}

const B_MD: &str = "plugin-public/agents/B.md";

fn one_agent_b(content: &str) -> Fixture {
    raw_agents_fixture(&[(B_MD, content)], &skill_record("live", "all"))
}

/// S-REC-22: `*` on each of the three roster keys.
#[test]
fn check_records_s_rec_22_h1_star_in_tools_refuses() {
    let fx = one_agent_b("---\nname: B\ntools: Read, *\n---\n");
    assert_refused_only(&fx, "unparsed tools in plugin-public/agents/B.md");
}

#[test]
fn check_records_s_rec_22_h1_star_in_disallowed_tools_refuses() {
    let fx = one_agent_b("---\nname: B\ndisallowedTools: Agent, *\n---\n");
    assert_refused_only(&fx, "unparsed disallowedTools in plugin-public/agents/B.md");
}

#[test]
fn check_records_s_rec_22_h1_star_in_skills_refuses() {
    let fx = one_agent_b("---\nname: B\nskills: [a-skill, *]\n---\n");
    assert_refused_only(&fx, "unparsed skills in plugin-public/agents/B.md");
}

/// S-REC-23: an indented continuation line without `- `.
#[test]
fn check_records_s_rec_23_h2_indented_continuation_refuses_at_its_line() {
    let fx =
        one_agent_b("---\nname: B\ntools: Read, Write, Edit, Glob, Grep\n  Bash, Skill\n---\n");
    assert_refused_only(
        &fx,
        "unparsed frontmatter in plugin-public/agents/B.md: line 4",
    );
}

/// S-REC-24: `---` inside a non-roster value, then inside a roster value.
#[test]
fn check_records_s_rec_24_h3_in_block_fence_in_a_value_refuses_at_its_line() {
    let fx = one_agent_b("---\nname: B\ndescription: A --- B\nskills: [a-skill]\n---\n");
    assert_refused_only(
        &fx,
        "unparsed frontmatter in plugin-public/agents/B.md: line 3",
    );
}

#[test]
fn check_records_s_rec_24_h3_in_block_fence_in_a_roster_value_names_the_key() {
    let fx = one_agent_b("---\nname: B\ntools: Read --- Write\n---\n");
    assert_refused_only(&fx, "unparsed tools in plugin-public/agents/B.md");
}

/// Each block-wide locator, one fixture per failure.
fn assert_block_locator(content: &str, locator: &str) {
    let fx = one_agent_b(content);
    assert_refused_only(
        &fx,
        &format!("unparsed frontmatter in plugin-public/agents/B.md: {locator}"),
    );
}

#[test]
fn check_records_r11_locator_no_opening_fence_is_line_1() {
    assert_block_locator("name: B\ndescription: x\n", "line 1");
}

#[test]
fn check_records_r11_locator_definition_with_no_block_at_all_is_line_1() {
    assert_block_locator("just a body\n", "line 1");
}

#[test]
fn check_records_r11_locator_no_closing_fence() {
    assert_block_locator("---\nname: B\ntools: Read\n", "no closing fence");
}

#[test]
fn check_records_r11_locator_blank_line() {
    assert_block_locator("---\nname: B\n\ntools: Read\n---\n", "line 3");
}

#[test]
fn check_records_r11_locator_comment_line() {
    assert_block_locator("---\nname: B\n# comment\n---\n", "line 3");
}

#[test]
fn check_records_r11_locator_key_without_a_space_after_the_colon() {
    assert_block_locator("---\nname: B\ncolor:red\n---\n", "line 3");
}

#[test]
fn check_records_r11_locator_duplicated_non_roster_key_is_the_second_line() {
    assert_block_locator("---\nname: B\ndescription: x\nname: B\n---\n", "line 4");
}

/// R11 predicate 1 (rev-5 amendment): both fences are held to the exact
/// match, so a CRLF file's first line (`---` then CR) refuses as `line 1`.
#[test]
fn check_records_r11_locator_crlf_file_is_line_1() {
    assert_block_locator("---\r\nname: B\r\n---\r\n", "line 1");
}

/// R11 (rev-5 amendment): fences before lines. No closing fence is
/// `no closing fence` even though an earlier line would also fail.
#[test]
fn check_records_r11_fences_are_checked_before_any_line() {
    assert_block_locator("---\nname: B\n  indented\n", "no closing fence");
}

/// A roster key repeated keeps the key form.
#[test]
fn check_records_r11_repeated_roster_key_names_the_key() {
    let fx = one_agent_b("---\nname: B\ntools: Read\ntools: Read\n---\n");
    assert_refused_only(&fx, "unparsed tools in plugin-public/agents/B.md");
}

/// Stray brackets: not the one enclosing pair, or a closing bracket that is
/// not last. `tools: [Read, Write` is covered by the rev-4 test above.
#[test]
fn check_records_r11_stray_bracket_shapes_refuse() {
    for bad in [
        "tools: Read]",
        "tools: Read, [Write]",
        "tools: [Read], Write",
        "tools: [[Read]]",
    ] {
        let fx = one_agent_b(&format!("---\nname: B\n{bad}\n---\n"));
        assert_refused_only(&fx, "unparsed tools in plugin-public/agents/B.md");
    }
}

/// An empty roster refuses on every key; the deleted line reads as absent
/// and the run proceeds.
#[test]
fn check_records_r11_empty_rosters_refuse_on_every_key() {
    for (line, key) in [
        ("skills: []", "skills"),
        ("disallowedTools: []", "disallowedTools"),
        ("disallowedTools:", "disallowedTools"),
    ] {
        let fx = one_agent_b(&format!("---\nname: B\ntools: Read\n{line}\n---\n"));
        assert_refused_only(&fx, &format!("unparsed {key} in plugin-public/agents/B.md"));
    }
}

#[test]
fn check_records_r11_deleted_empty_roster_line_reads_as_absent_and_the_run_proceeds() {
    let fx = one_agent_b("---\nname: B\ntools: Read\n---\n");
    let a = fx.run(0).failure().code(1);
    assert_eq!(
        fail_lines_of(&a),
        vec![
            "FAIL principles/P-Raw.md a-skill skill-preload: plugin-public/agents/B.md does not list a-skill"
                .to_string()
        ]
    );
}

/// Byte order across files, with the fixture creating `A.md` before `Z.md`
/// so the result does not depend on `read_dir` order: every
/// `plugin-private/agents/` file precedes every `plugin-public/agents/` one.
#[test]
fn check_records_r11_first_offending_file_is_first_in_byte_order() {
    let fx = raw_agents_fixture(
        &[
            (
                "plugin-public/agents/A.md",
                "---\nname: A\ntools: Read, *\n---\n",
            ),
            (
                "plugin-private/agents/Z.md",
                "---\nname: Z\ntools: Read, *\n---\n",
            ),
        ],
        &skill_record("live", "all"),
    );
    assert_refused_only(&fx, "unparsed tools in plugin-private/agents/Z.md");
}

/// Within one file the first failing LINE names the refusal, not the first
/// key in a fixed key order.
#[test]
fn check_records_r11_two_offending_keys_are_named_in_line_order() {
    let skills_first =
        "---\nname: B\ntools: Read\nskills: [a-skill, *]\ndisallowedTools: Agent # keep\n---\n";
    let fx = one_agent_b(skills_first);
    assert_refused_only(&fx, "unparsed skills in plugin-public/agents/B.md");

    let disallowed_first =
        "---\nname: B\ntools: Read\ndisallowedTools: Agent # keep\nskills: [a-skill, *]\n---\n";
    let fx = one_agent_b(disallowed_first);
    assert_refused_only(&fx, "unparsed disallowedTools in plugin-public/agents/B.md");
}

/// S-REC-25: two session-level actors, one per agents directory. Exactly two
/// `FAIL` lines, private first.
#[test]
fn check_records_s_rec_25_two_puck_md_files_give_two_fail_lines_private_first() {
    let puck = "---\nname: Puck\nskills: [a-skill]\n---\n";
    let fx = raw_agents_fixture(
        &[
            ("plugin-public/agents/Puck.md", puck),
            ("plugin-private/agents/Puck.md", puck),
        ],
        &skill_record("live", "all"),
    );
    let a = fx.run(0).failure().code(1);
    assert_eq!(
        fail_lines_of(&a),
        vec![
            "FAIL principles/P-Raw.md a-skill skill-preload: plugin-private/agents/Puck.md is session-level, only a step counts".to_string(),
            "FAIL principles/P-Raw.md a-skill skill-preload: plugin-public/agents/Puck.md is session-level, only a step counts".to_string(),
        ]
    );
}

/// S-REC-20: the only live `covers` edge for `c1` sits on an entry R5
/// dropped, so both the R5 line and `no-live-cover` print.
#[test]
fn check_records_s_rec_20_dropped_entry_cascades_to_no_live_cover() {
    let fx = Fixture::new();
    write_agent(&fx, "plugin-public", "Lead", false, &[]);
    fx.repo_file("SKILL.md", "do the skill thing\n");
    fx.repo_file("carried.md", "reach anchor\n");
    // A second, `reaches`-only entry keeps the record from also printing
    // `no implementations`, and never counts as a cover (R12).
    let record = format!(
        "{}\n[[implementation]]\nid = \"reacher\"\nkind = \"hook\"\nclass = \"carrier\"\n\
         status = \"live\"\npath = \"carried.md\"\n\n\
         [[implementation.reaches]]\nclause = \"c1\"\nanchor = \"reach anchor\"\nscope = \"partial\"\n",
        skill_record_at("live", "all", "SKILL.md")
    );
    fx.canon_file(
        "principles/P-Cascade.md",
        &canon_item("P-Cascade", "x is a thing.", &record),
    );
    let a = fx.run(0).failure().code(1);
    assert_eq!(
        fail_lines_of(&a),
        vec![
            "FAIL principles/P-Cascade.md a-skill malformed-record: path SKILL.md names no skill"
                .to_string(),
            "FAIL principles/P-Cascade.md c1 no-live-cover: no live entry covers this clause"
                .to_string(),
        ]
    );
}

/// S-REC-21: agent definitions are read only when a `kind = "skill"` entry
/// survives. An unparseable definition beside a record with none is not read.
#[test]
fn check_records_s_rec_21_no_skill_entry_never_reads_the_agent_definitions() {
    let fx = Fixture::new();
    write_valid_fixture(&fx);
    fx.repo_file(B_MD, "---\nname: B\ntools: Read, *\n---\n");
    fx.run(1)
        .success()
        .stdout(predicate::str::starts_with("ok: 1 record(s)"));
}

/// The counterpart: the same unparseable definition, with a skill entry
/// added to the record, refuses.
#[test]
fn check_records_s_rec_21_adding_a_skill_entry_reads_the_agent_definitions() {
    let fx = one_agent_b("---\nname: B\ntools: Read, *\n---\n");
    assert_refused_only(&fx, "unparsed tools in plugin-public/agents/B.md");
}

/// The empty-population half of the lazy read: no definitions and no skill
/// entry is exit 0; with a skill entry it refuses (covered above by
/// `check_records_skill_preload_refuses_on_an_empty_agent_population`).
#[test]
fn check_records_s_rec_21_empty_agent_population_with_no_skill_entry_is_ok() {
    let fx = Fixture::new();
    write_valid_fixture(&fx);
    fx.run(1)
        .success()
        .stdout(predicate::str::starts_with("ok: 1 record(s)"));
}

// ──────────────── R11 layer 2 (rev 6): the YAML parse layer ──────────────────

/// A `B.md` whose block is `name: B` (file line 2) then `seed` (file line 3
/// onward), declared `live` against `actors = "all"`.
fn b_with_seed(seed: &str) -> Fixture {
    one_agent_b(&format!("---\nname: B\n{seed}\n---\n"))
}

const B_LINE_3: &str = "unparsed frontmatter in plugin-public/agents/B.md: line 3";

/// Crate-drift pin: `seed` on line 3 refuses `line 3`, and nothing else is
/// printed on stdout.
fn assert_line_3(seed: &str) {
    assert_refused_only(&b_with_seed(seed), B_LINE_3);
}

/// S-REC-26: a typed member of a flow-sequence roster.
#[test]
fn check_records_s_rec_26_boolean_roster_member_refuses() {
    let fx = one_agent_b("---\nname: B\nskills: [a-skill, true]\n---\n");
    assert_refused_only(&fx, "unparsed skills in plugin-public/agents/B.md");
}

/// S-REC-27: `skills: null` (`Yaml::Null`; Claude Code reads `[]`).
#[test]
fn check_records_s_rec_27_null_roster_refuses() {
    let fx = one_agent_b("---\nname: B\nskills: null\n---\n");
    assert_refused_only(&fx, "unparsed skills in plugin-public/agents/B.md");
}

/// The rest of the typed roster members: a reserved token in a comma list, and
/// in the other two keys' flow sequences.
#[test]
fn check_records_r11_typed_roster_members_refuse_by_key() {
    for (seed, key) in [
        ("tools: Read, null", "tools"),
        ("tools: Read, Null", "tools"),
        ("disallowedTools: [Agent, FALSE]", "disallowedTools"),
        ("skills: [a-skill, NULL]", "skills"),
    ] {
        let fx = b_with_seed(seed);
        assert_refused_only(&fx, &format!("unparsed {key} in plugin-public/agents/B.md"));
    }
}

/// S-REC-28: `color: yes` is a string under the core schema and under the
/// crate, so the run PROCEEDS: exit 1 for the entry's own `skill-preload`
/// finding, no `refused:` line. This is the pin that catches a crate swap to
/// a YAML 1.1 parser.
#[test]
fn check_records_s_rec_28_yes_is_a_string_and_the_run_proceeds() {
    for seed in ["color: yes", "tools: inf"] {
        let fx = b_with_seed(seed);
        let a = fx.run(0).failure().code(1);
        let stdout = String::from_utf8_lossy(&a.get_output().stdout).into_owned();
        assert!(!stdout.contains("refused:"), "{seed}: {stdout}");
        assert_eq!(fail_lines_of(&a).len(), 1, "{seed}: {stdout}");
    }
}

/// S-REC-29: `Yaml::Boolean` value.
#[test]
fn check_records_s_rec_29_boolean_value_refuses_at_its_line() {
    assert_line_3("color: True");
}

/// S-REC-30: `Null` and `NULL` — reserved tokens the crate leaves as strings.
/// A build resting on the crate alone accepts both.
#[test]
fn check_records_s_rec_30_null_and_upper_null_refuse_at_their_line() {
    assert_line_3("color: Null");
    assert_line_3("color: NULL");
}

/// S-REC-31: a real, an integer and a bare key. Under rev 6 the two numbers
/// are refused by predicate 7 (letter-first) before the crate is asked, with
/// the same locator; rule 4's numeric arms are pinned at the library's seam.
/// The bare key (`Yaml::Null`) is predicate 2's.
#[test]
fn check_records_s_rec_31_real_integer_and_empty_values_refuse_at_their_line() {
    assert_line_3("model: 1.0");
    assert_line_3("effort: 3");
    assert_line_3("color:");
}

/// S-REC-32: a `Yaml::Boolean` key.
#[test]
fn check_records_s_rec_32_boolean_key_refuses_at_its_line() {
    assert_line_3("true: a");
}

/// Rule 1 before rule 2: `true` and `True` are one YAML key, a `ScanError`.
/// The line is the crate's marker plus one, which the library's unit test
/// computes from its own parse; here the form is asserted, not a hand-derived
/// number.
#[test]
fn check_records_s_rec_32_two_spellings_of_one_key_are_a_scan_error_line() {
    let fx = b_with_seed("true: a\nTrue: b");
    let a = fx.run(0).failure().code(2);
    let stdout = String::from_utf8_lossy(&a.get_output().stdout).into_owned();
    let n = stdout
        .strip_prefix("refused: unparsed frontmatter in plugin-public/agents/B.md: line ")
        .and_then(|rest| rest.strip_suffix('\n'))
        .unwrap_or_else(|| panic!("not the block-wide form: {stdout:?}"));
    assert!(
        !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()),
        "locator is not a line number: {stdout:?}"
    );
}

/// S-REC-33: a lone CR inside a block line (predicate 6), on a non-roster
/// line and on a roster line; a CR in the body after the closing fence is
/// outside what the check reads.
#[test]
fn check_records_s_rec_33_lone_cr_refuses_at_its_line() {
    let fx = one_agent_b("---\nname: B\ndescription: d\r\"x\n---\n");
    assert_refused_only(&fx, B_LINE_3);
}

#[test]
fn check_records_s_rec_33_lone_cr_in_a_roster_line_names_the_key() {
    let fx = one_agent_b("---\nname: B\ntools: Read\r, Write\n---\n");
    assert_refused_only(&fx, "unparsed tools in plugin-public/agents/B.md");
}

#[test]
fn check_records_s_rec_33_cr_in_the_body_after_the_closing_fence_is_not_read() {
    let fx = one_agent_b("---\nname: B\n---\nbody\r\nmore\r\n");
    let a = fx.run(0).failure().code(1);
    let stdout = String::from_utf8_lossy(&a.get_output().stdout).into_owned();
    assert!(!stdout.contains("refused:"), "{stdout}");
}

/// S-REC-34: the multi-line quoted non-roster value — three column-0
/// `key: value` lines to the line grammar — refuses at its FIRST line, by
/// predicate 7 at the `"`. To `yaml-rust2` 0.13.0 this column-0 form is a
/// `ScanError`, not a fold, so rule 1 would name the same line; rule 5 is
/// reached only at the library's seam.
#[test]
fn check_records_s_rec_34_multi_line_quoted_value_refuses_at_its_first_line() {
    assert_line_3("description: \"foo\nskills: a-skill\ncolor: bar\"");
}

/// Predicate 7, each non-plain non-roster value as line 3.
#[test]
fn check_records_r11_predicate_7_non_plain_values_refuse_at_line_3() {
    for seed in [
        "description: \"quoted\"",
        "description: 'quoted'",
        "description: |",
        "description: >",
        "description: [a]",
        "description: {a: b}",
        "description: !!str foo",
        "description: &a foo",
        "description: *a",
        "description: # c",
    ] {
        assert_line_3(seed);
    }
}

/// S-REC-35: the shape in `Pixel.md` and `Wyrd.md` before this change is a
/// strict-YAML error (rule 1, the crate's `ScanError`); a trailing comment
/// on a plain scalar is not.
#[test]
fn check_records_s_rec_35_colon_space_inside_a_plain_scalar_refuses_at_its_line() {
    assert_line_3("description: a: b");
}

#[test]
fn check_records_s_rec_35_a_comment_on_a_plain_scalar_is_not_refused() {
    let fx = b_with_seed("description: foo # bar");
    let a = fx.run(0).failure().code(1);
    let stdout = String::from_utf8_lossy(&a.get_output().stdout).into_owned();
    assert!(!stdout.contains("refused:"), "{stdout}");
}

/// S-REC-36: an actor spec naming an aliased tool name. One string compare,
/// in `just ci`, the first time a record reaches the alias residual.
fn aliased_actor_fixture(actors: &str) -> Fixture {
    let fx = Fixture::new();
    write_agent(&fx, "plugin-public", "Lead", false, &[]);
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.repo_file("carried.md", "backup cover anchor\n");
    fx.canon_file(
        "principles/P-Alias.md",
        &canon_item(
            "P-Alias",
            "x is a thing.",
            &skill_record_with_backup_cover("parked", actors),
        ),
    );
    fx
}

#[test]
fn check_records_s_rec_36_tool_agent_and_tool_task_are_aliased_names() {
    for name in ["Agent", "Task"] {
        let fx = aliased_actor_fixture(&format!("tool:{name}"));
        let a = fx.run(0).failure().code(1);
        assert_eq!(
            fail_lines_of(&a),
            vec![format!(
                "FAIL principles/P-Alias.md a-skill malformed-record: actors tool:{name} is an aliased tool name"
            )],
            "for tool:{name}"
        );
    }
}

/// The control: an actor spec that is neither aliased nor auto-granted is not
/// malformed, and the entry, declared `parked`, computes not-live and passes.
#[test]
fn check_records_s_rec_36_tool_bash_is_not_an_aliased_name() {
    let fx = aliased_actor_fixture("tool:Bash");
    fx.run(0).success();
}

/// S-REC-42: `tool:Read`, `tool:Write` and `tool:Edit` are auto-granted names
/// (a `memory:` line grants them, behind a user setting the tree cannot see)
/// and fail `malformed-record`, with no `skill-preload` line. Reverses the
/// rev-6 criterion that had `tool:Read` passing (Warden F2).
#[test]
fn check_records_s_rec_42_auto_granted_tool_names_are_malformed() {
    for name in ["Read", "Write", "Edit"] {
        let fx = aliased_actor_fixture(&format!("tool:{name}"));
        let a = fx.run(0).failure().code(1);
        assert_eq!(
            fail_lines_of(&a),
            vec![format!(
                "FAIL principles/P-Alias.md a-skill malformed-record: actors tool:{name} is an auto-granted tool name"
            )],
            "for tool:{name}"
        );
        let stdout = String::from_utf8_lossy(&a.get_output().stdout).into_owned();
        assert!(!stdout.contains("skill-preload"), "{stdout}");
    }
}

/// The five actor-spec refusals fire before any agent definition is read: the
/// entry did not survive R5, so no surviving skill entry remains and the
/// unparseable `tools:` line on `B.md` is never opened.
#[test]
fn check_records_r11_auto_granted_refusal_fires_before_any_definition_is_read() {
    let fx = aliased_actor_fixture("tool:Edit");
    fx.repo_file(
        "plugin-public/agents/B.md",
        "---\nname: B\ntools:\n  - Read\n---\n",
    );
    let a = fx.run(0).failure().code(1);
    let stdout = String::from_utf8_lossy(&a.get_output().stdout).into_owned();
    assert!(
        stdout.contains("malformed-record: actors tool:Edit is an auto-granted tool name"),
        "{stdout}"
    );
    assert!(!stdout.contains("refused:"), "{stdout}");
}

/// S-REC-37: an empty block passes layer 1 vacuously; layer 2 refuses it.
#[test]
fn check_records_s_rec_37_empty_block_is_no_mapping() {
    assert_block_locator("---\n---\nbody\n", "no mapping");
}

/// S-REC-38 and the byte-level class (Warden F1), each as line 3: a value
/// beginning with anything but a letter refuses at layer 1. The four radix
/// forms are `Yaml::String` to the crate and numbers to Bun (as read).
#[test]
fn check_records_s_rec_38_a_non_letter_first_value_refuses_at_line_3() {
    for seed in [
        "description: +0x1F",
        "description: +0o17",
        "description: 0x8000000000000000",
        "description: 0o1000000000000000000000",
        "description: 7 days",
        "description: -x",
    ] {
        assert_line_3(seed);
    }
}

/// Predicate 7's control: a letter-first prose value with digits and a dash
/// later in it is not refused; the run proceeds to the entry's own finding.
#[test]
fn check_records_r11_predicate_7_letter_first_prose_is_not_refused() {
    let fx = b_with_seed("description: Plain text with 7 digits and a dash - inside");
    let a = fx.run(0).failure().code(1);
    let stdout = String::from_utf8_lossy(&a.get_output().stdout).into_owned();
    assert!(!stdout.contains("refused:"), "{stdout}");
}

/// S-REC-39: a NUL as the last byte of the last block line's value. To the
/// crate the NUL is end of input (the parse succeeds, every line key is
/// present, rule 5 accepts), so predicate 6 is the only thing that refuses.
#[test]
fn check_records_s_rec_39_nul_on_the_last_block_line_refuses_at_that_line() {
    let fx = one_agent_b("---\nname: B\ncolor: red\0\n---\n");
    assert_refused_only(&fx, B_LINE_3);
}

#[test]
fn check_records_r11_predicate_6_nul_in_a_description_refuses_at_line_3() {
    let fx = one_agent_b("---\nname: B\ndescription: a\0b\n---\n");
    assert_refused_only(&fx, B_LINE_3);
}

#[test]
fn check_records_r11_predicate_6_nul_on_a_roster_line_names_the_key() {
    let fx = one_agent_b("---\nname: B\ntools: Read\0\n---\n");
    assert_refused_only(&fx, "unparsed tools in plugin-public/agents/B.md");
}

#[test]
fn check_records_r11_predicate_6_del_and_esc_refuse_at_line_3() {
    for byte in ["\x7f", "\x1b"] {
        let fx = one_agent_b(&format!("---\nname: B\ndescription: a{byte}b\n---\n"));
        assert_refused_only(&fx, B_LINE_3);
    }
}

/// Predicate 6's control: a TAB inside a value is not refused.
#[test]
fn check_records_r11_predicate_6_a_tab_inside_a_value_is_not_refused() {
    let fx = one_agent_b("---\nname: B\ndescription: a\tb\n---\n");
    let a = fx.run(0).failure().code(1);
    let stdout = String::from_utf8_lossy(&a.get_output().stdout).into_owned();
    assert!(!stdout.contains("refused:"), "{stdout}");
}

/// S-REC-40 and the rest of predicate 8, each on `B.md` as line 4 (after
/// `name` and `description`), on the S-REC-14 fixture.
#[test]
fn check_records_s_rec_40_near_roster_keys_refuse_at_line_4() {
    for seed in [
        "Tools: Read\n",
        "tool_s: Read\n",
        "disallowed_tools: Agent\n",
        "disallowed-tools: Agent\n",
        "DisallowedTools: Agent\n",
        "SKILLS: a-skill\n",
    ] {
        assert_unparsed_frontmatter(A_LISTS_SKILL, seed, B_MD, "line 4");
    }
}

/// Predicate 8's controls: the exact spelling, and a key that does not
/// normalise to a roster key, are not refused.
#[test]
fn check_records_r11_predicate_8_exact_and_unrelated_keys_are_not_refused() {
    // `tools: Read` takes B out of the `tool:Bash` set (exit 0); `toolset: x`
    // is no roster key, so B has no `tools` line, stays in the set, and does
    // not list the skill (exit 1, a FAIL line — not a refusal).
    for (seed, code) in [("tools: Read\n", 0), ("toolset: x\n", 1)] {
        let fx = shape_fixture(A_LISTS_SKILL, seed);
        let a = fx.run(0);
        let a = if code == 0 {
            a.success().code(0)
        } else {
            a.failure().code(code)
        };
        let stdout = String::from_utf8_lossy(&a.get_output().stdout).into_owned();
        assert!(!stdout.contains("refused:"), "{seed}: {stdout}");
    }
}

/// S-REC-41: a `name` that is not the filename stem refuses with the stem.
/// Case is a byte, the plugin-qualified form is not the stem, and a block
/// with no `name` line refuses the same way.
#[test]
fn check_records_s_rec_41_a_name_that_is_not_the_stem_refuses() {
    for content in [
        "---\nname: C\n---\n",
        "---\nname: b\n---\n",
        "---\nname: puck:B\n---\n",
        "---\ndescription: d\n---\n",
    ] {
        assert_block_locator(content, "name is not B");
    }
}

/// Rule 6's control, and its layer order: `name: B` is not refused; a wrong
/// `name` on line 2 loses to a typed value on line 3 (rule 4) and to an
/// indented line 3 (layer 1).
#[test]
fn check_records_r11_rule_6_control_and_layer_order() {
    let fx = one_agent_b("---\nname: B\n---\n");
    let a = fx.run(0).failure().code(1);
    let stdout = String::from_utf8_lossy(&a.get_output().stdout).into_owned();
    assert!(!stdout.contains("refused:"), "{stdout}");

    assert_block_locator("---\nname: C\ncolor: True\n---\n", "line 3");
    assert_block_locator("---\nname: C\n  indented\n---\n", "line 3");
}

/// Layer order: layer 1 refuses first, so the typed value on line 3 is never
/// reached and the locator is the indented line 4.
#[test]
fn check_records_r11_layer_1_refuses_before_layer_2_reaches_a_typed_value() {
    let fx = one_agent_b("---\nname: B\ncolor: True\n  indented\n---\n");
    assert_refused_only(
        &fx,
        "unparsed frontmatter in plugin-public/agents/B.md: line 4",
    );
}

/// The live positive control's guard must not read prose as a record: a canon
/// root whose only `kind = "skill"` text sits in a `text` fence (as
/// `RECORD-FORMAT.md` line 88 does) holds NO entry, while a canon root with a
/// real record holds one. A guard reverted to a substring match turns this
/// red.
#[test]
fn check_records_r11_live_control_guard_is_keyed_on_a_parsed_record_not_a_substring() {
    let fx = Fixture::new();
    write_valid_fixture(&fx);
    fx.canon_file(
        "RECORD-FORMAT.md",
        "# Format\n\nAn entry carries `kind = \"skill\"` in prose:\n\n```text\nkind = \"skill\"\n```\n",
    );
    assert!(
        fs::read_to_string(fx.canon_root.join("RECORD-FORMAT.md"))
            .unwrap()
            .contains("kind = \"skill\""),
        "the prose carries the substring the old guard looked for"
    );
    assert!(
        !canon_root_holds_a_skill_entry(&fx.canon_root, &fx.repo_root),
        "prose was read as a skill entry"
    );

    let with_entry = aliased_actor_fixture("all");
    assert!(canon_root_holds_a_skill_entry(
        &with_entry.canon_root,
        &with_entry.repo_root
    ));
}

/// The entries of one real agents directory. `plugin-private/agents` is absent
/// once its last agent left (#4769), and git cannot track an empty directory;
/// every other directory must exist, so a vanished public one still panics.
fn real_agent_dir_entries(real: &Path, dir: &str) -> Vec<std::io::Result<fs::DirEntry>> {
    let path = real.join(dir);
    // The loader's own predicate: only NotFound is an absence.
    if dir == "plugin-private/agents"
        && matches!(fs::symlink_metadata(&path),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound)
    {
        return Vec::new();
    }
    fs::read_dir(path).unwrap().collect()
}

/// Copies every `*.md` directly under both real agents directories into the
/// fixture's repo root, and returns the repo-relative paths copied.
fn copy_real_agent_definitions(fx: &Fixture) -> Vec<String> {
    let real = real_repo_root();
    let mut copied = Vec::new();
    for dir in ["plugin-public/agents", "plugin-private/agents"] {
        for entry in real_agent_dir_entries(&real, dir) {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "md") {
                let rel = format!("{dir}/{}", path.file_name().unwrap().to_str().unwrap());
                fx.repo_file(&rel, &fs::read_to_string(&path).unwrap());
                copied.push(rel);
            }
        }
    }
    copied
}

/// A canon root holding one real record with a `kind = "skill"` entry
/// declared `parked` (over the actor set `all`, which holds the session-level
/// `Puck.md`, so it computes not-live and passes), and a repo root holding a
/// copy of the tree's agent definitions.
fn seeded_reader_fixture() -> (Fixture, Vec<String>) {
    let fx = Fixture::new();
    let copied = copy_real_agent_definitions(&fx);
    fx.repo_file(
        "plugin-public/skills/a-skill/SKILL.md",
        "---\nname: a-skill\ndescription: x\n---\n\ndo the skill thing\n",
    );
    fx.repo_file("carried.md", "backup cover anchor\n");
    fx.canon_file(
        "principles/P-Seeded.md",
        &canon_item(
            "P-Seeded",
            "x is a thing.",
            &skill_record_with_backup_cover("parked", "all"),
        ),
    );
    (fx, copied)
}

/// R11 seeded positive control for the reader: over a copy of the real
/// definitions, one line `true: x` appended inside `Warden.md`'s block refuses
/// at the appended line's number; the same fixture without it does not. The
/// pair proves the reader ran over that population — a reader that never
/// opened the definitions cannot tell the two fixtures apart.
#[test]
fn check_records_r11_seeded_control_the_reader_ran_over_the_real_definitions() {
    let (fx, copied) = seeded_reader_fixture();
    assert!(
        copied.iter().any(|r| r == "plugin-public/agents/Warden.md"),
        "the seed's target is not among the copied definitions: {copied:?}"
    );

    // Without the appended line: no `refused: unparsed` line.
    let clean = fx.run(0);
    let stdout = String::from_utf8_lossy(&clean.get_output().stdout).into_owned();
    assert!(
        !stdout.contains("refused: unparsed"),
        "the copied definitions are outside the grammar:\n{stdout}"
    );

    // With it: refused at the appended line.
    let seed = fx.repo_root.join("plugin-public/agents/Warden.md");
    let text = fs::read_to_string(&seed).unwrap();
    let (head, _) = text.split_once("\n---\n").unwrap();
    let appended_line = head.lines().count() + 1;
    fs::write(&seed, add_frontmatter_line(&text, "true: x")).unwrap();
    let seeded = fx.run(0).failure().code(2);
    assert_eq!(
        String::from_utf8_lossy(&seeded.get_output().stdout),
        format!(
            "refused: unparsed frontmatter in plugin-public/agents/Warden.md: line {appended_line}\n"
        )
    );
}
