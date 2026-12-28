//! `#3336` R21 (T11): docs health — whether each declared set's cache is
//! stale, never fetched, or currently failing, computed only from the
//! set's own `<state>/docs/<set>/MANIFEST.json` and never from that
//! manifest's `run_at` (R21: "a failed run cannot reset the age; a fresh
//! set cannot hide a stale one"). [`compute`] is shared by [`crate::notice`]'s
//! `drift` rule 5 (the terminal-only suffix) and [`crate::delta`]'s
//! `docs cache:` line (R21: "`delta` SHALL always print one line") — one
//! computation, two renderings.
//!
//! Distinct from the per-source "failing since `<date>`" report `docs`
//! itself prints at the end of a writing run
//! ([`crate::docs::run_writing`]): that report needs to persist a
//! streak's START date across runs, which this module's inputs (the
//! declared sources list and the manifest alone) cannot express — see
//! that function's own doc for why it carries a small sidecar file
//! instead of extending §6.4's locked manifest schema.

use std::path::Path;

use chrono::{DateTime, Utc};

use crate::manifest;
use crate::sources::{Set, SourcesFile};

/// R21's staleness threshold: a set's age past this many days is
/// **stale**.
const STALE_THRESHOLD_DAYS: i64 = 30;

/// A declared set's cache age (R21). `Never` covers both "no manifest at
/// all" and "a manifest exists but no declared source in it has ever had
/// a `fetched`" — R21's own text folds the two into one outcome, and
/// nothing downstream needs to tell them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Age {
    Never,
    Days(i64),
}

/// One declared set's computed health (R21).
#[derive(Debug, Clone)]
pub struct SetHealth {
    pub name: String,
    pub age: Age,
    /// How many of this set's DECLARED sources are currently failing —
    /// listed in the manifest's `not_found`, or absent from `sources`
    /// entirely while the manifest exists (R21).
    pub failing_count: usize,
}

/// What [`compute`] needs (F21: every field an ordinary, injectable
/// option, never a test-only seam). `now` is injected, not read via
/// `Utc::now()` inside this module, so R27(a)/(b)'s seeded controls (and
/// any caller) can compare a fixture's own known instant against the
/// computation rather than a value that could drift between fixture
/// construction and the call.
pub struct Inputs<'a> {
    /// The state directory `<state>/docs/<set>/MANIFEST.json` is resolved
    /// under.
    pub state_dir: &'a Path,
    /// The compiled sources list — health is computed over its
    /// **declared** sets and sources only (R21), never over whatever a
    /// manifest happens to hold.
    pub sources: &'a SourcesFile,
    pub now: DateTime<Utc>,
}

/// R21: one [`SetHealth`] per declared set, in the sources file's own
/// declaration order.
#[must_use]
pub fn compute(inputs: &Inputs<'_>) -> Vec<SetHealth> {
    inputs
        .sources
        .sets()
        .iter()
        .map(|set| compute_one(inputs.state_dir, set, inputs.now))
        .collect()
}

/// R21's per-set computation: `age` from `now - min(fetched)` over the
/// declared sources that have one (`Never` when none do, or no manifest
/// exists at all); `failing_count` from the declared sources that are
/// either in the manifest's `not_found` or missing from its `sources`
/// map entirely (a manifest read error is folded into "no manifest" —
/// this is a health DISPLAY, not a control boundary, and a corrupt
/// manifest is [`crate::docs::run_writing`]'s own concern to surface at
/// the point it tries to load one, not this read-only report's).
fn compute_one(state_dir: &Path, set: &Set, now: DateTime<Utc>) -> SetHealth {
    let manifest_path = state_dir.join("docs").join(&set.name).join("MANIFEST.json");
    let manifest = manifest::load(&manifest_path).ok().flatten();

    let age = manifest.as_ref().map_or(Age::Never, |manifest| {
        let oldest_fetched = set
            .urls
            .iter()
            .filter_map(|entry| manifest.sources.get(&entry.url))
            .filter_map(|source_entry| source_entry.fetched.as_deref())
            .filter_map(|fetched| DateTime::parse_from_rfc3339(fetched).ok())
            .map(|dt| dt.with_timezone(&Utc))
            .min();
        oldest_fetched.map_or(Age::Never, |oldest| Age::Days((now - oldest).num_days()))
    });

    let failing_count = manifest.as_ref().map_or(0, |manifest| {
        set.urls
            .iter()
            .filter(|entry| {
                manifest.not_found.contains(&entry.url)
                    || !manifest.sources.contains_key(&entry.url)
            })
            .count()
    });

    SetHealth {
        name: set.name.clone(),
        age,
        failing_count,
    }
}

/// R21: the docs-staleness suffix, in declaration order, or `None` when
/// no set is stale, never or failing — the caller (`drift`'s rule 5,
/// `delta`'s own line) tells "nothing to say" apart from an empty string
/// this way.
///
/// Multi-set join, decided (`dogfooder-default`, T11): R21's own text
/// shows the stale/never list joining more than one set explicitly
/// (`<set> <age> days[, <set> never]`) but names the failing clause with
/// only one `<set> <n> source(s)` and no bracket notation for a second
/// failing set — a spec gap, not resolved here. The failing clause below
/// joins on the SAME `, `-separated pattern the stale/never list already
/// uses, so two failing sets render consistently with two stale ones
/// rather than inventing a second join rule. Revisit trigger: a spec
/// revision that pins the multi-failing-set join explicitly, or a real
/// sources file where two sets fail in the same run (today's compiled
/// list has two sets total, so this is currently unobserved in
/// production).
#[must_use]
pub fn build_suffix(report: &[SetHealth]) -> Option<String> {
    let stale_or_never: Vec<String> = report
        .iter()
        .filter_map(|set| match set.age {
            Age::Never => Some(format!("{} never", set.name)),
            Age::Days(days) if days > STALE_THRESHOLD_DAYS => {
                Some(format!("{} {days} days", set.name))
            }
            Age::Days(_) => None,
        })
        .collect();

    let failing: Vec<String> = report
        .iter()
        .filter(|set| set.failing_count > 0)
        .map(|set| format!("{} {} source(s)", set.name, set.failing_count))
        .collect();

    if stale_or_never.is_empty() && failing.is_empty() {
        return None;
    }

    let mut suffix = String::new();
    if !stale_or_never.is_empty() {
        suffix.push_str("; docs stale: ");
        suffix.push_str(&stale_or_never.join(", "));
    }
    if !failing.is_empty() {
        suffix.push_str("; docs failing: ");
        suffix.push_str(&failing.join(", "));
        suffix.push_str(" - fix the sources list and deploy");
    }
    if !stale_or_never.is_empty() {
        suffix.push_str(" - run: puck upstream docs");
    }
    Some(suffix)
}

/// `delta`'s own rendering of [`build_suffix`]'s output (R21: "`delta`
/// SHALL always print one line `docs cache: fresh` or `docs cache: `
/// followed by the same suffix text without its leading `; `").
#[must_use]
pub fn delta_cache_line(report: &[SetHealth]) -> String {
    match build_suffix(report) {
        None => "docs cache: fresh".to_string(),
        Some(suffix) => format!(
            "docs cache: {}",
            suffix.strip_prefix("; ").unwrap_or(&suffix)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::{Age, SetHealth, build_suffix, delta_cache_line};

    fn set(name: &str, age: Age, failing_count: usize) -> SetHealth {
        SetHealth {
            name: name.to_string(),
            age,
            failing_count,
        }
    }

    /// R21's own "Test Expectations" line: the negative control — no
    /// suffix when nothing is stale, never or failing.
    #[test]
    fn build_suffix_is_none_when_every_set_is_fresh_and_not_failing() {
        let report = vec![set("a", Age::Days(1), 0), set("b", Age::Days(2), 0)];
        assert!(build_suffix(&report).is_none());
        assert_eq!(delta_cache_line(&report), "docs cache: fresh");
    }

    /// A day count at exactly the 30-day threshold is NOT stale (R21:
    /// "stale when the age EXCEEDS 30 days").
    #[test]
    fn exactly_thirty_days_is_not_stale() {
        let report = vec![set("a", Age::Days(30), 0)];
        assert!(build_suffix(&report).is_none());
    }

    #[test]
    fn one_stale_set_renders_the_run_tail() {
        let report = vec![set("a", Age::Days(1), 0), set("b", Age::Days(40), 0)];
        assert_eq!(
            build_suffix(&report).as_deref(),
            Some("; docs stale: b 40 days - run: puck upstream docs")
        );
    }

    #[test]
    fn a_never_fetched_set_renders_never() {
        let report = vec![set("a", Age::Never, 0)];
        assert_eq!(
            build_suffix(&report).as_deref(),
            Some("; docs stale: a never - run: puck upstream docs")
        );
    }

    #[test]
    fn a_failing_set_with_no_stale_or_never_set_gets_no_run_tail() {
        // Not exercised by any §5 S-AGE row (every fixture pairs a
        // failing set with a stale or never age) — this is R21's own
        // text read literally: the run tail is conditioned on "stale or
        // never" alone, independent of "failing".
        let report = vec![set("a", Age::Days(1), 2)];
        assert_eq!(
            build_suffix(&report).as_deref(),
            Some("; docs failing: a 2 source(s) - fix the sources list and deploy")
        );
    }

    #[test]
    fn stale_and_failing_on_the_same_set_compose_in_order() {
        let report = vec![set("a", Age::Days(40), 3)];
        assert_eq!(
            build_suffix(&report).as_deref(),
            Some(
                "; docs stale: a 40 days; docs failing: a 3 source(s) - fix the sources list \
                 and deploy - run: puck upstream docs"
            )
        );
        assert_eq!(
            delta_cache_line(&report),
            "docs cache: docs stale: a 40 days; docs failing: a 3 source(s) - fix the sources \
             list and deploy - run: puck upstream docs"
        );
    }
}
