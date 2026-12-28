//! `#3336` R12/R13: `cmd/puck/upstream-sources.toml`'s schema, parsing
//! and validation — the compiled list of doc sets `puck upstream docs`
//! fetches from.
//!
//! Distinct from [`crate::source`] (singular): that module resolves R6's
//! *changelog* source (the harness file versus its fallback) and never
//! touches this file. This module is R12's *docs* sources file — a
//! wholly separate configuration surface that happens to share a root
//! word with the other.
//!
//! This module only parses and validates (R13: "any violation is exit 2,
//! reported before any fetch"); it never fetches and never decides which
//! path on disk to read from — the caller (`cmd/puck/upstream.rs`)
//! resolves whether `text` came from the compiled default or a
//! `--sources` fixture and hands it to [`parse`] either way.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::allowlist;

/// R13's set-name pattern is `^[a-z][a-z0-9-]{0,31}$` — 32 characters
/// total, first excluded from the trailing-character budget below.
const SET_NAME_MAX_LEN: usize = 32;
/// R13's file-name pattern is `^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$` — 128
/// characters total, same shape as [`SET_NAME_MAX_LEN`].
const FILE_NAME_MAX_LEN: usize = 128;

/// One `[[set.urls]]` row's raw shape (§6.3). `#[serde(deny_unknown_fields)]`
/// is what makes an unknown key at this level a config error rather than
/// a silently ignored field (§6.3: "Unknown keys at any level are a
/// config error").
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawUrlEntry {
    url: String,
    file: String,
}

/// One `[[set]]` table's raw shape (§6.3), deserialized directly from
/// TOML, before any of R13's rules are checked.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSet {
    name: String,
    #[serde(default)]
    purpose: Option<String>,
    #[serde(default)]
    index: Option<String>,
    #[serde(default)]
    prefix: Option<String>,
    #[serde(default)]
    suffix: Option<String>,
    #[serde(default)]
    docs: Vec<String>,
    #[serde(default)]
    urls: Vec<RawUrlEntry>,
    #[serde(default)]
    aliases: BTreeMap<String, String>,
}

/// The whole file's raw shape: a bare `[[set]]` array at the document
/// root (§6.3's illustrative example carries no other top-level key).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSourcesFile {
    #[serde(rename = "set")]
    sets: Vec<RawSet>,
}

/// One validated doc source — a `[[set.urls]]` row as written, or a
/// `docs` slug already expanded into the same shape (R11: "a slug
/// resolves to `prefix + slug + suffix` and to file
/// `slug.replace('/', '-') + suffix`"). Either way, `file` has already
/// passed R13's file-name rule by the time it reaches this type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UrlEntry {
    pub url: String,
    pub file: String,
}

/// One validated `[[set]]` — `name` checked against R13's pattern and
/// uniqueness, every `urls` entry (explicit and slug-expanded alike)
/// checked against R13's file-name rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Set {
    pub name: String,
    pub purpose: Option<String>,
    pub index: Option<String>,
    pub prefix: Option<String>,
    pub suffix: Option<String>,
    pub urls: Vec<UrlEntry>,
    /// The declared `docs` slugs, unexpanded (`#3336` T10) — `--index`'s
    /// own "the set's `docs` list" (R11), kept separately from `urls`
    /// (which only holds the already-expanded `prefix + slug + suffix`
    /// shape) because `--index` needs the bare slug to diff against what
    /// it extracts from the upstream index, not the URL or file name that
    /// slug expanded into.
    pub docs: Vec<String>,
    pub aliases: BTreeMap<String, String>,
}

/// The parsed, R13-validated sources file — what `docs` iterates. `_sealed`
/// carries no information (it is always `()`) and exists for exactly one
/// reason: it is not `pub`, so a struct literal `SourcesFile { sets: … }`
/// written anywhere outside this module fails to compile (R13, S-CFG-6).
/// [`parse`] is therefore the ONLY way to construct one, and it never
/// returns a value whose URLs have not already passed [`check_urls_allowed`]
/// — so "a config error cannot fetch first" is a property the type system
/// enforces, not a call-order convention a future caller has to remember
/// (revision 5, Gap B: the earlier design asserted this via a fetcher call
/// count on a code path that never held a fetcher, which is unfireable by
/// construction — `P-CheckCoversTheClaim` CC1(b)).
///
/// `sets` is private for the same reason `_sealed` exists, one layer up
/// (security review finding 2, `#3336` T8): the seal above bars
/// *construction* of a new `SourcesFile`, but a `pub sets: Vec<Set>` field
/// would still let anything holding an already-validated instance MUTATE
/// it in place — `file.sets[0].urls[0].url = "http://169.254.169.254/…"`
/// compiled clean and reached [`crate::fetch::UreqFetcher::fetch`] with no
/// error, measured directly. [`SourcesFile::sets`] returns a shared slice,
/// never `&mut`, so nothing outside this module can ever hold a mutable
/// reference into a validated file's sets — complete mediation for R16's
/// allowlist becomes a property of the type, not of every caller
/// remembering not to reach in and change a URL after the fact.
// No `#[expect(clippy::manual_non_exhaustive)]` needed here (there was
// one, briefly, while `sets` was still `pub` — removing it is itself
// part of this security-review pass's own fix, see the doc comment
// above): clippy's `manual_non_exhaustive` heuristic fires only on a
// struct with a MIX of `pub` fields and one private unit-typed marker,
// mimicking what `#[non_exhaustive]` alone could do. With `sets` ALSO
// private, every field is private, the struct no longer matches that
// shape, and the lint does not fire — an `#[expect]` left in place would
// itself fail the build as an unfulfilled expectation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcesFile {
    sets: Vec<Set>,
    _sealed: (),
}

impl SourcesFile {
    /// Every validated `[[set]]`, in file order — a SHARED slice, never
    /// `&mut`. This is the only way anything outside this module reaches
    /// a validated file's sets (security review finding 2): read-only, so
    /// a URL that passed R13/R16 on the way in cannot be rewritten after
    /// the fact and still reach a [`crate::fetch::Fetcher`] unnoticed.
    #[must_use]
    pub fn sets(&self) -> &[Set] {
        &self.sets
    }
}

/// Every way the sources file can be rejected. `RequiresCheck` is R12's
/// own `sources-requires-check`, and `UrlNotAllowed` is R16's
/// `url-not-allowed` — the two variants §6.5 names. Every other variant
/// is a schema violation the closed table gives no id: the same gap
/// `AckError::NoteTooLong` and `DeltaError`'s two usage refusals already
/// carry ([`SourcesError::reason_id`] returns `None` for them). Every
/// variant here is exit 2 (R12, R13, R16: each names exit 2).
#[derive(Debug, thiserror::Error)]
pub enum SourcesError {
    #[error("--sources is accepted only together with --check")]
    RequiresCheck,
    #[error("sources file is not valid TOML: {source}")]
    Toml {
        #[source]
        source: toml::de::Error,
    },
    #[error("set {index} ({name:?}): name must match ^[a-z][a-z0-9-]{{0,31}}$")]
    InvalidSetName { index: usize, name: String },
    #[error("set {name:?} is declared more than once")]
    DuplicateSetName { name: String },
    #[error(
        "set {set:?}: file {file:?} must match ^[A-Za-z0-9][A-Za-z0-9._-]{{0,127}}$ and contain no \"..\""
    )]
    InvalidFileName { set: String, file: String },
    #[error("set {set:?} declares a `docs` slug but has no `prefix`/`suffix` to expand it with")]
    SlugWithoutPrefixOrSuffix { set: String },
    #[error("set {set:?} {field}: {url:?} is not an allowed URL")]
    UrlNotAllowed {
        set: String,
        field: &'static str,
        url: String,
    },
    /// `#3336` T9 write decision 3 (this implementation's choice,
    /// not spec text — R13 states the file-name *pattern*, never
    /// cross-entry uniqueness within a set). Two sources sharing one
    /// `file` — literally, or by case alone (`A.md`/`a.md`, which
    /// collide on a case-insensitive filesystem such as the default
    /// macOS one) — would resolve to the SAME path under
    /// `<state>/docs/<set>/`, so T9's writer would silently let the
    /// second source's fetch overwrite the first's on every run and
    /// corrupt that source's own manifest entry (its `sha256`/`bytes`
    /// would describe bytes that are no longer on disk). Checked
    /// case-insensitively everywhere (not only on a case-insensitive
    /// filesystem) so a sources file valid on Linux stays valid when
    /// later run on macOS, matching R13's own "reported before any
    /// fetch" discipline for a config-shape problem.
    #[error(
        "set {set:?}: file {file:?} collides with {other:?} (case-insensitively) — both would \
         write the same cache path"
    )]
    DuplicateFileName {
        set: String,
        file: String,
        other: String,
    },
}

impl SourcesError {
    /// §6.5's reason id, where the table gives one. `RequiresCheck` and
    /// `UrlNotAllowed` are R12's and R16's own ids; every other variant
    /// is a schema violation the closed table names no id for.
    #[must_use]
    pub fn reason_id(&self) -> Option<&'static str> {
        match self {
            Self::RequiresCheck => Some("sources-requires-check"),
            Self::UrlNotAllowed { .. } => Some("url-not-allowed"),
            Self::Toml { .. }
            | Self::InvalidSetName { .. }
            | Self::DuplicateSetName { .. }
            | Self::InvalidFileName { .. }
            | Self::SlugWithoutPrefixOrSuffix { .. }
            | Self::DuplicateFileName { .. } => None,
        }
    }

    /// R12/R13/R16: every violation here is exit 2 (usage/config).
    /// Matched exhaustively, not returned as a bare constant, so a new
    /// variant that should be a different exit code fails to compile
    /// instead of silently inheriting this one (`AckError::exit_code`
    /// and `DeltaError::exit_code` follow the same discipline).
    #[must_use]
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::RequiresCheck
            | Self::Toml { .. }
            | Self::InvalidSetName { .. }
            | Self::DuplicateSetName { .. }
            | Self::InvalidFileName { .. }
            | Self::SlugWithoutPrefixOrSuffix { .. }
            | Self::UrlNotAllowed { .. }
            | Self::DuplicateFileName { .. } => 2,
        }
    }

    /// `<reason-id>: <message>` where §6.5 names one, the bare message
    /// otherwise — matches `AckError::stderr_line`'s convention.
    #[must_use]
    pub fn stderr_line(&self) -> String {
        match self.reason_id() {
            Some(id) => format!("{id}: {self}"),
            None => self.to_string(),
        }
    }
}

/// R13's set-name pattern: `^[a-z][a-z0-9-]{0,31}$`.
fn is_valid_set_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_lowercase() {
        return false;
    }
    let rest: Vec<char> = chars.collect();
    rest.len() < SET_NAME_MAX_LEN
        && rest
            .iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
}

/// R13's file-name pattern: `^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$`, with no
/// `..` anywhere in the name — checked independently of the character
/// class, since two dots pass it but are barred by R13 outright.
fn is_valid_file_name(name: &str) -> bool {
    if name.contains("..") {
        return false;
    }
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    let rest: Vec<char> = chars.collect();
    rest.len() < FILE_NAME_MAX_LEN
        && rest
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// R11/R13: expands one `docs` slug into its URL and file. The file name
/// is validated by the same rule as an explicit `[[set.urls]]` row.
fn expand_slug(set: &RawSet, slug: &str) -> Result<UrlEntry, SourcesError> {
    let (Some(prefix), Some(suffix)) = (&set.prefix, &set.suffix) else {
        return Err(SourcesError::SlugWithoutPrefixOrSuffix {
            set: set.name.clone(),
        });
    };
    let url = format!("{prefix}{slug}{suffix}");
    let file = format!("{}{suffix}", slug.replace('/', "-"));
    if !is_valid_file_name(&file) {
        return Err(SourcesError::InvalidFileName {
            set: set.name.clone(),
            file,
        });
    }
    Ok(UrlEntry { url, file })
}

/// `#3336` T9 write decision 3: records `file` (an explicit `[[set.urls]]`
/// row's, or a slug-expansion's) against `seen`, keyed lower-cased so the
/// check catches an exact duplicate and a case-only collision alike —
/// two sources that would write the same cache path on a case-insensitive
/// filesystem regardless of which literal case each declares. `seen` maps
/// the lower-cased key to the FIRST file name seen for it, so a
/// collision's error message can name both original-case spellings.
fn check_file_collision(
    set_name: &str,
    file: &str,
    seen: &mut std::collections::BTreeMap<String, String>,
) -> Result<(), SourcesError> {
    let key = file.to_ascii_lowercase();
    if let Some(other) = seen.get(&key) {
        return Err(SourcesError::DuplicateFileName {
            set: set_name.to_string(),
            file: file.to_string(),
            other: other.clone(),
        });
    }
    seen.insert(key, file.to_string());
    Ok(())
}

/// Parses and validates `text` as `cmd/puck/upstream-sources.toml`'s
/// schema (R12 §6.3), applying every R13 rule — set-name pattern and
/// uniqueness, file-name pattern for both an explicit `[[set.urls]]` row
/// and a slug-derived one — then R16's URL allowlist ([`check_urls_allowed`])
/// — before returning. Never fetches; never reads a path itself.
///
/// [`parse`] is the *only* way to construct a [`SourcesFile`], and it
/// never returns one whose URLs have not already passed
/// [`check_urls_allowed`] (control-integrity's complete-mediation
/// clause): a `SourcesFile` that skipped the R16 check would let a
/// future fetch loop built off it reach a disallowed URL with no error
/// and no signal. Calling [`check_urls_allowed`] again on an already-`Ok`
/// file is harmless (it can only re-confirm `Ok`) — it stays public for
/// direct testing of the allowlist wiring, not as a check callers must
/// remember to run.
///
/// # Errors
///
/// Returns [`SourcesError`] for the first violation found — schema
/// violations in set order then row order within a set, checked before
/// any URL — every violation is still caught before any fetch, since
/// nothing after this function runs until it returns `Ok`.
pub fn parse(text: &str) -> Result<SourcesFile, SourcesError> {
    let raw: RawSourcesFile =
        toml::from_str(text).map_err(|source| SourcesError::Toml { source })?;

    let mut seen_names = std::collections::BTreeSet::new();
    let mut sets = Vec::with_capacity(raw.sets.len());

    for (index, raw_set) in raw.sets.iter().enumerate() {
        if !is_valid_set_name(&raw_set.name) {
            return Err(SourcesError::InvalidSetName {
                index,
                name: raw_set.name.clone(),
            });
        }
        if !seen_names.insert(raw_set.name.clone()) {
            return Err(SourcesError::DuplicateSetName {
                name: raw_set.name.clone(),
            });
        }

        let mut urls = Vec::with_capacity(raw_set.urls.len() + raw_set.docs.len());
        let mut seen_files = std::collections::BTreeMap::new();
        for entry in &raw_set.urls {
            if !is_valid_file_name(&entry.file) {
                return Err(SourcesError::InvalidFileName {
                    set: raw_set.name.clone(),
                    file: entry.file.clone(),
                });
            }
            check_file_collision(&raw_set.name, &entry.file, &mut seen_files)?;
            urls.push(UrlEntry {
                url: entry.url.clone(),
                file: entry.file.clone(),
            });
        }
        for slug in &raw_set.docs {
            let entry = expand_slug(raw_set, slug)?;
            check_file_collision(&raw_set.name, &entry.file, &mut seen_files)?;
            urls.push(entry);
        }

        sets.push(Set {
            name: raw_set.name.clone(),
            purpose: raw_set.purpose.clone(),
            index: raw_set.index.clone(),
            prefix: raw_set.prefix.clone(),
            suffix: raw_set.suffix.clone(),
            urls,
            docs: raw_set.docs.clone(),
            aliases: raw_set.aliases.clone(),
        });
    }

    let file = SourcesFile { sets, _sealed: () };
    check_urls_allowed(&file)?;
    Ok(file)
}

/// R16: checks every URL that appears in `file` — every `[[set.urls]]`
/// row (slug-expanded ones included) and every set's `index`, when
/// present — against [`allowlist::is_allowed`]. `Ok(())` when every URL
/// passes; the first disallowed URL found otherwise, naming the set and
/// field it came from, in set order then `index` before `urls` within a
/// set.
///
/// [`parse`] already calls this before returning any [`SourcesFile`], so
/// a caller never needs to call it separately to be safe — it stays
/// public for direct testing of the allowlist wiring on its own.
///
/// # Errors
///
/// Returns [`SourcesError::UrlNotAllowed`] for the first URL that fails
/// [`allowlist::is_allowed`].
pub fn check_urls_allowed(file: &SourcesFile) -> Result<(), SourcesError> {
    for set in &file.sets {
        if let Some(index) = &set.index
            && !allowlist::is_allowed(index)
        {
            return Err(SourcesError::UrlNotAllowed {
                set: set.name.clone(),
                field: "index",
                url: index.clone(),
            });
        }
        for entry in &set.urls {
            if !allowlist::is_allowed(&entry.url) {
                return Err(SourcesError::UrlNotAllowed {
                    set: set.name.clone(),
                    field: "urls",
                    url: entry.url.clone(),
                });
            }
        }
    }
    Ok(())
}

// The spec-derived acceptance suite for R12/R13 (S-CFG-*) is a separate
// context's to author (D6) at the binary level, against
// `puck upstream docs --check --sources <fixture>`. What follows is a
// minimal sanity check on this module's own parsing and validation,
// enough to keep this slice's own work honest — not that suite.
#[cfg(test)]
mod tests {
    use super::{check_urls_allowed, parse};

    const VALID: &str = r#"
[[set]]
name = "model-pricing"
purpose = "pricing"

  [[set.urls]]
  url = "https://platform.claude.com/docs/en/about-claude/pricing.md"
  file = "pricing.md"

[[set]]
name = "claude-code"
purpose = "the harness"
prefix = "https://code.claude.com/docs/en/"
suffix = ".md"
docs = ["hooks", "whats-new/index"]

  [[set.urls]]
  url = "https://raw.githubusercontent.com/anthropics/claude-code/main/CHANGELOG.md"
  file = "CHANGELOG.md"
"#;

    #[test]
    fn parses_a_valid_file_and_expands_slugs() {
        let parsed = parse(VALID).unwrap();
        assert_eq!(parsed.sets().len(), 2);
        let claude_code = &parsed.sets()[1];
        assert_eq!(claude_code.name, "claude-code");
        assert!(
            claude_code
                .urls
                .iter()
                .any(|entry| entry.file == "whats-new-index.md"),
            "the whats-new/index slug must expand '/' to '-' in its file name: {:?}",
            claude_code.urls
        );
        check_urls_allowed(&parsed).unwrap();
    }

    #[test]
    fn rejects_an_unknown_top_level_key() {
        let text = format!("{VALID}\nunknown_key = 1\n");
        let err = parse(&text).unwrap_err();
        assert!(err.reason_id().is_none());
    }

    #[test]
    fn rejects_a_set_name_outside_the_pattern() {
        let text = VALID.replace("model-pricing", "Model-Pricing");
        let err = parse(&text).unwrap_err();
        assert!(matches!(err, super::SourcesError::InvalidSetName { .. }));
        assert_eq!(err.exit_code(), 2);
    }

    #[test]
    fn rejects_a_duplicate_set_name() {
        let text = VALID.replace("claude-code", "model-pricing");
        let err = parse(&text).unwrap_err();
        assert!(matches!(err, super::SourcesError::DuplicateSetName { .. }));
    }

    #[test]
    fn rejects_a_file_name_with_a_traversal_segment() {
        let text = VALID.replace("pricing.md", "../escape.md");
        let err = parse(&text).unwrap_err();
        assert!(matches!(err, super::SourcesError::InvalidFileName { .. }));
    }

    #[test]
    fn rejects_a_docs_slug_with_no_prefix_or_suffix() {
        let text = r#"
[[set]]
name = "no-prefix"
docs = ["hooks"]
"#;
        let err = parse(text).unwrap_err();
        assert!(matches!(
            err,
            super::SourcesError::SlugWithoutPrefixOrSuffix { .. }
        ));
    }

    /// `#3336` T9 write decision 3: an exact duplicate `file` within one
    /// set is rejected before any fetch.
    #[test]
    fn rejects_a_duplicate_file_name_within_a_set() {
        let text = r#"
[[set]]
name = "a"

  [[set.urls]]
  url = "https://platform.claude.com/docs/en/one.md"
  file = "same.md"

  [[set.urls]]
  url = "https://platform.claude.com/docs/en/two.md"
  file = "same.md"
"#;
        let err = parse(text).unwrap_err();
        assert!(matches!(err, super::SourcesError::DuplicateFileName { .. }));
        assert_eq!(err.exit_code(), 2);
    }

    /// `#3336` T9 write decision 3: a case-only collision (`A.md`/`a.md`)
    /// is rejected too — the two would share one cache path on a
    /// case-insensitive filesystem regardless of which case either
    /// source declares.
    #[test]
    fn rejects_a_case_insensitive_file_name_collision_within_a_set() {
        let text = r#"
[[set]]
name = "a"

  [[set.urls]]
  url = "https://platform.claude.com/docs/en/one.md"
  file = "Same.md"

  [[set.urls]]
  url = "https://platform.claude.com/docs/en/two.md"
  file = "same.md"
"#;
        let err = parse(text).unwrap_err();
        assert!(matches!(err, super::SourcesError::DuplicateFileName { .. }));
    }

    /// The same `file` in DIFFERENT sets is fine — they resolve to
    /// different cache paths (`<state>/docs/<set>/<file>`).
    #[test]
    fn the_same_file_name_in_different_sets_is_not_a_collision() {
        let text = r#"
[[set]]
name = "a"

  [[set.urls]]
  url = "https://platform.claude.com/docs/en/one.md"
  file = "same.md"

[[set]]
name = "b"

  [[set.urls]]
  url = "https://platform.claude.com/docs/en/two.md"
  file = "same.md"
"#;
        parse(text).unwrap();
    }

    /// `parse` runs R16's allowlist check itself (it is the only way to
    /// construct a `SourcesFile`, and never returns one that skipped it)
    /// — a disallowed URL is rejected here, not only by a separate call
    /// a future caller could forget to make.
    #[test]
    fn parse_rejects_a_disallowed_url() {
        let text = VALID.replace(
            "https://raw.githubusercontent.com/anthropics/claude-code/main/CHANGELOG.md",
            "https://example.com/CHANGELOG.md",
        );
        let err = parse(&text).unwrap_err();
        assert_eq!(err.reason_id(), Some("url-not-allowed"));
    }

    /// `#3336` T10, R11: `--index`'s own URL is a set's `index` field, and
    /// [`check_urls_allowed`] already walks it (see the `if let Some(index)
    /// = &set.index` arm above) — this is the direct positive/negative
    /// pair for that ARM specifically, distinct from
    /// `parse_rejects_a_disallowed_url` (which exercises a `urls` row).
    /// Confirms "the index URL passes the R16 allowlist before it is
    /// fetched" holds by the same construction every other URL in this
    /// file already gets, not by a second check `--index`'s own code path
    /// would have to remember to run.
    #[test]
    fn parse_rejects_a_disallowed_index_url() {
        let text = r#"
[[set]]
name = "claude-code"
index = "https://example.com/llms.txt"
prefix = "https://code.claude.com/docs/en/"
suffix = ".md"
"#;
        let err = parse(text).unwrap_err();
        assert_eq!(err.reason_id(), Some("url-not-allowed"));
    }
}

/// R13/R16, security review finding 2: a validated `SourcesFile`'s `sets`
/// cannot be reached mutably from outside this module — there is no
/// `sets_mut`, and the field itself is private, so a URL that passed
/// R13/R16 on the way in cannot be rewritten after the fact. Paired with
/// a `no_run` positive control on the SAME path
/// (`P-CheckCoversTheClaim`; the same discipline `merge-core::refs`'s own
/// `ResolvedRefHasNoStringConstructor` doctest already uses) — a rename
/// or a visibility slip anywhere along it turns both doc-tests red
/// instead of leaving the negative's pass unexplained.
///
/// ```compile_fail
/// let mut file = upstream_core::sources::parse("").unwrap();
/// file.sets[0].urls[0].url = "http://169.254.169.254/".to_string();
/// ```
///
/// Positive control — the real, public read path this negative's absence
/// depends on staying reachable (`no_run`: typechecked, never executed):
///
/// ```no_run
/// let file = upstream_core::sources::parse("").unwrap();
/// let _urls: &[upstream_core::sources::UrlEntry] = &file.sets()[0].urls;
/// ```
#[cfg(doctest)]
struct SourcesFileSetsIsNotMutablyReachable;
