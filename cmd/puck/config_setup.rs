//! `puck config setup`, the branches that land before `#4811`
//! (`docs/specs/2026-11-19-puck-config.md` R-12): R-9's verdict picks the branch.
//! The two asking branches check that a `brain` binary sits beside `puck` (R-15) and
//! then refuse `brain-setup-pending` before any terminal is opened (R-14 is held).
//! Nothing here writes, prompts or runs `brain`.

use std::fs;
use std::io;
use std::path::PathBuf;

use crate::brain_verdict::{Reason, Verdict, verdict};
use crate::escape::escaped;

/// One refusal: the reason id, the exit code R-12 gives it, and the text after the id.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Refusal {
    pub(crate) id: &'static str,
    pub(crate) exit: i32,
    pub(crate) message: String,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Brain is set up: print this database path, exit 0.
    Done(PathBuf),
    Refuse(Refusal),
}

/// What setup's locator found. `Clone` is for the unit tests, whose counting closure hands
/// the same value back on each call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Located {
    Found,
    Missing,
    /// The search itself failed (the cause), which is not the same as absent.
    Failed(String),
}

/// The pending line with no brain config.
const PENDING_NO_CONFIG: &str = "this command can't set brain up yet, and setting it up is the person's decision, not an agent's: tell the person, and leave the getting-started steps at https://github.com/prmanahan/brain to them";

/// The pending line with a config whose database is missing. It sends nobody to brain's
/// getting-started steps, which would replace that config.
const PENDING_NO_DATABASE: &str = "brain has a config file, but the database it names is missing: tell the person to restore the database or correct the path it names; brain's getting-started steps would replace the config file";

fn refuse(id: &'static str, exit: i32, message: impl Into<String>) -> Outcome {
    Outcome::Refuse(Refusal {
        id,
        exit,
        message: message.into(),
    })
}

/// R-12's branch by R-9's verdict. Every reason id is matched by name, with no wildcard
/// arm, so a new id does not compile until it is classified. `locate` runs only in the two
/// asking branches, and before their refusal: a missing `brain` is a broken install and
/// wins over the pending refusal (R-12). Until R-14 is unheld the asking branches stop
/// there, before any terminal is opened, so nothing is asked, written or run.
///
/// The detail in a refusal is the verdict's, already escaped as R16 escapes it (R-9). The
/// pending refusal is model text (R-11) and holds none of it.
pub(crate) fn decide(verdict: &Verdict, locate: impl FnOnce() -> Located) -> Outcome {
    let (reason, detail) = match verdict {
        Verdict::SetUp { database } => return Outcome::Done(database.clone()),
        Verdict::NotSetUp { reason, detail } => (*reason, detail),
    };
    match reason {
        Reason::NoUsableHome => refuse("no-usable-home", 1, detail),
        Reason::BrainConfigUnreadable | Reason::DatabasePathUnreadable => refuse(
            "operational-failure",
            3,
            format!("{}: {detail}", reason.id()),
        ),
        Reason::BrainConfigUnparseable
        | Reason::DatabasePathMissing
        | Reason::DatabasePathRelative => refuse(
            "brain-config-invalid",
            2,
            format!("{}: {detail}", reason.id()),
        ),
        Reason::DatabaseNotAFile => refuse("brain-database-invalid", 1, detail),
        Reason::BrainConfigAbsent | Reason::DatabaseNotFound => match locate() {
            Located::Found => refuse(
                "brain-setup-pending",
                1,
                if reason == Reason::DatabaseNotFound {
                    PENDING_NO_DATABASE
                } else {
                    PENDING_NO_CONFIG
                },
            ),
            Located::Missing => refuse("brain-setup-missing", 3, "no brain beside puck"),
            Located::Failed(cause) => refuse(
                "operational-failure",
                3,
                format!("looking for brain beside puck: {cause}"),
            ),
        },
    }
}

/// Setup's own locator (R-14, R-15), the one path to `brain` that is not gated by R-9's
/// verdict: the canonicalised `current_exe`'s directory, as the Python hooks resolve
/// theirs. It reads no environment variable, and only `puck config setup` calls it.
pub(crate) fn locate_brain_for_setup() -> Located {
    let me = match std::env::current_exe().and_then(fs::canonicalize) {
        Ok(me) => me,
        Err(err) => {
            return Located::Failed(escaped(&format!("cannot locate this binary: {err}")));
        }
    };
    let Some(dir) = me.parent() else {
        return Located::Failed("this binary has no parent directory".into());
    };
    match fs::metadata(dir.join("brain")) {
        Ok(meta) if meta.is_file() => Located::Found,
        Ok(_) => Located::Missing,
        // The parent of an executable is a directory, so NotFound is the only "absent".
        Err(err) if err.kind() == io::ErrorKind::NotFound => Located::Missing,
        Err(err) => Located::Failed(escaped(&err.to_string())),
    }
}

pub(crate) fn run() -> i32 {
    match decide(&verdict(), locate_brain_for_setup) {
        Outcome::Done(database) => {
            println!("{}", escaped(&database.display().to_string()));
            0
        }
        Outcome::Refuse(refusal) => {
            eprintln!("{}: {}", refusal.id, refusal.message);
            refusal.exit
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    /// What R-12 gives each of R-9's reason ids. Exhaustive on purpose: a new reason id
    /// does not compile until this table classifies it.
    enum Expect {
        Refuse(&'static str, i32),
        Asking,
    }

    fn expect(reason: Reason) -> Expect {
        match reason {
            Reason::NoUsableHome => Expect::Refuse("no-usable-home", 1),
            Reason::BrainConfigUnreadable | Reason::DatabasePathUnreadable => {
                Expect::Refuse("operational-failure", 3)
            }
            Reason::BrainConfigUnparseable
            | Reason::DatabasePathMissing
            | Reason::DatabasePathRelative => Expect::Refuse("brain-config-invalid", 2),
            Reason::DatabaseNotAFile => Expect::Refuse("brain-database-invalid", 1),
            Reason::BrainConfigAbsent | Reason::DatabaseNotFound => Expect::Asking,
        }
    }

    fn not_set_up(reason: Reason) -> Verdict {
        Verdict::NotSetUp {
            reason,
            detail: "the detail".into(),
        }
    }

    /// Runs `decide`, returning the outcome and how many times the locator ran.
    fn decide_counting(verdict: &Verdict, found: &Located) -> (Outcome, usize) {
        let calls = Cell::new(0_usize);
        let outcome = decide(verdict, || {
            calls.set(calls.get() + 1);
            found.clone()
        });
        (outcome, calls.get())
    }

    fn refusal(outcome: Outcome) -> Refusal {
        match outcome {
            Outcome::Refuse(refusal) => refusal,
            Outcome::Done(path) => panic!("expected a refusal, got Done({path:?})"),
        }
    }

    /// R-12 "Set up": the database path, nothing else, and no `brain` check.
    #[test]
    fn r12_set_up_is_done_with_the_database_path_and_checks_no_brain() {
        let database = PathBuf::from("/some/brain.db");
        let (outcome, calls) = decide_counting(
            &Verdict::SetUp {
                database: database.clone(),
            },
            &Located::Missing,
        );
        assert_eq!(outcome, Outcome::Done(database));
        assert_eq!(calls, 0);
    }

    /// R-12's branch list over every R-9 reason id that does not ask: the id and the exit
    /// code R-12 lists, and "in the two asking branches only": the `brain` check is not made.
    #[test]
    fn r12_each_non_asking_reason_exits_as_listed_without_checking_brain() {
        for reason in Reason::ALL {
            let Expect::Refuse(id, exit) = expect(reason) else {
                continue;
            };
            for located in [Located::Found, Located::Missing] {
                let (outcome, calls) = decide_counting(&not_set_up(reason), &located);
                let got = refusal(outcome);
                assert_eq!((got.id, got.exit), (id, exit), "{reason:?}");
                assert_eq!(calls, 0, "{reason:?} must not check for brain");
            }
        }
    }

    /// R-12 names the cause, the reason or the path in each non-asking refusal: the message
    /// holds the verdict's detail, and for the two that "name the reason" and "the cause"
    /// it holds R-9's reason id as well.
    #[test]
    fn r12_each_non_asking_message_names_the_detail_and_where_listed_the_reason() {
        for reason in Reason::ALL {
            let Expect::Refuse(id, _) = expect(reason) else {
                continue;
            };
            let got = refusal(decide_counting(&not_set_up(reason), &Located::Found).0);
            assert!(got.message.contains("the detail"), "{reason:?}: {got:?}");
            if id == "brain-config-invalid" || id == "operational-failure" {
                assert!(got.message.contains(reason.id()), "{reason:?}: {got:?}");
            }
        }
    }

    /// R-12: the order is the verdict, then the `brain` check, then the refusal: with
    /// `brain` beside `puck` an asking branch refuses `brain-setup-pending` (exit 1).
    #[test]
    fn r12_each_asking_reason_with_brain_present_refuses_pending_after_one_check() {
        for reason in Reason::ALL {
            if !matches!(expect(reason), Expect::Asking) {
                continue;
            }
            let (outcome, calls) = decide_counting(&not_set_up(reason), &Located::Found);
            let got = refusal(outcome);
            assert_eq!((got.id, got.exit), ("brain-setup-pending", 1), "{reason:?}");
            assert_eq!(calls, 1, "{reason:?}");
        }
    }

    /// R-12: a missing `brain` exits 3 `brain-setup-missing`, and wins over the pending
    /// refusal (the `brain` check comes first).
    #[test]
    fn r12_each_asking_reason_with_brain_missing_exits_3_missing_not_pending() {
        for reason in Reason::ALL {
            if !matches!(expect(reason), Expect::Asking) {
                continue;
            }
            let (outcome, calls) = decide_counting(&not_set_up(reason), &Located::Missing);
            let got = refusal(outcome);
            assert_eq!((got.id, got.exit), ("brain-setup-missing", 3), "{reason:?}");
            assert_eq!(calls, 1, "{reason:?}");
        }
    }

    /// A locator that could not search is an operational failure (exit 3), neither the
    /// pending refusal nor "missing": the install is not known to be broken.
    #[test]
    fn r12_a_failed_brain_search_is_operational_failure_exit_3() {
        for reason in Reason::ALL {
            if !matches!(expect(reason), Expect::Asking) {
                continue;
            }
            let (outcome, _) =
                decide_counting(&not_set_up(reason), &Located::Failed("no exe".into()));
            let got = refusal(outcome);
            assert_eq!((got.id, got.exit), ("operational-failure", 3), "{reason:?}");
            assert!(got.message.contains("no exe"), "{got:?}");
        }
    }

    /// R-12, R-11: each asking reason has its own one-line pending text, carrying no verdict
    /// detail. With a config present, brain's getting-started steps would replace it, so
    /// that text does not send anyone to them (the seven patterns are checked on the built
    /// binary).
    #[test]
    fn r11_each_pending_message_is_its_reasons_own_text() {
        let absent = "this command can't set brain up yet, and setting it up is the person's decision, not an agent's: tell the person, and leave the getting-started steps at https://github.com/prmanahan/brain to them";
        let missing = "brain has a config file, but the database it names is missing: tell the person to restore the database or correct the path it names; brain's getting-started steps would replace the config file";
        for (reason, expected) in [
            (Reason::BrainConfigAbsent, absent),
            (Reason::DatabaseNotFound, missing),
        ] {
            let (outcome, _) = decide_counting(&not_set_up(reason), &Located::Found);
            assert_eq!(refusal(outcome).message, expected, "{reason:?}");
        }
        assert!(!missing.contains("https://"), "{missing}");
    }
}
