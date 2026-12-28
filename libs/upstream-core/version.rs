//! A `MAJOR.MINOR.PATCH` version triple.
//!
//! Comparison is numeric per component (R5): `2.1.9 < 2.1.10 < 2.2.0`, never
//! lexical. `derive(PartialOrd, Ord)` on a struct compares fields in
//! declaration order — `major`, then `minor`, then `patch` — which is
//! exactly numeric-per-component ordering as long as every field stays a
//! plain integer, so no hand-written `Ord` impl is needed (S-PARSE-3).

use std::fmt;

/// A version triple, compared numerically per component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl Version {
    /// Builds a triple directly from its three numeric components.
    #[must_use]
    pub fn new(major: u64, minor: u64, patch: u64) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl Version {
    /// Parses `s` as EXACTLY a `MAJOR.MINOR.PATCH` triple and nothing
    /// else — no leading `## `, no trailing text. Used for a stamp field
    /// (`#3336` §6.2, R4 rule 1), which is raw data rather than a
    /// changelog heading; [`crate::changelog`] has its own lenient,
    /// prefixed, trailing-text-tolerant parser for headings, which this
    /// is deliberately stricter than.
    #[must_use]
    pub fn parse_exact(s: &str) -> Option<Self> {
        let (major, rest) = take_digits(s)?;
        let rest = rest.strip_prefix('.')?;
        let (minor, rest) = take_digits(rest)?;
        let rest = rest.strip_prefix('.')?;
        let (patch, rest) = take_digits(rest)?;
        if rest.is_empty() {
            Some(Self::new(major, minor, patch))
        } else {
            None
        }
    }

    /// Finds the first `MAJOR.MINOR.PATCH` match anywhere in `text`,
    /// mirroring R2's regex `([0-9]+)\.([0-9]+)\.([0-9]+)` exactly — no
    /// anchor, no word boundary either side, leftmost match wins. Used
    /// only against a spawned `claude --version` child's stdout (R2);
    /// never against a changelog heading.
    #[must_use]
    pub fn find_first(text: &str) -> Option<Self> {
        for (idx, _) in text.char_indices() {
            let Some(slice) = text.get(idx..) else {
                continue;
            };
            if let Some(version) = try_parse_triple(slice) {
                return Some(version);
            }
        }
        None
    }
}

/// Same digit/triple scanning shape as `changelog::parse_heading`'s
/// helpers, but unanchored (no `## ` prefix, no trailing-text tolerance
/// gate) — kept as its own small copy rather than a shared abstraction:
/// two call sites with different anchoring rules is not yet a third
/// occurrence.
fn try_parse_triple(s: &str) -> Option<Version> {
    let (major, rest) = take_digits(s)?;
    let rest = rest.strip_prefix('.')?;
    let (minor, rest) = take_digits(rest)?;
    let rest = rest.strip_prefix('.')?;
    let (patch, _rest) = take_digits(rest)?;
    Some(Version::new(major, minor, patch))
}

/// Consumes a run of one or more ASCII digits from the start of `s`,
/// returning the parsed value and the remainder. `None` when `s` does not
/// start with a digit.
fn take_digits(s: &str) -> Option<(u64, &str)> {
    let end = s.find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len());
    if end == 0 {
        return None;
    }
    let digits = s.get(..end)?;
    let rest = s.get(end..)?;
    let value: u64 = digits.parse().ok()?;
    Some((value, rest))
}

#[cfg(test)]
mod tests {
    use super::Version;

    /// R5, S-PARSE-3: `2.1.9 < 2.1.10 < 2.2.0` — numeric per component, not
    /// lexical. A lexical (string) comparison would put `2.1.10` before
    /// `2.1.9` because `'1' < '9'` as characters; this asserts the numeric
    /// reading at all three comparison positions (patch, then minor).
    #[test]
    fn s_parse_3() {
        let v9 = Version::new(2, 1, 9);
        let v10 = Version::new(2, 1, 10);
        let v220 = Version::new(2, 2, 0);
        assert!(v9 < v10, "2.1.9 must compare less than 2.1.10");
        assert!(v10 < v220, "2.1.10 must compare less than 2.2.0");
        assert!(
            v9 < v220,
            "2.1.9 must compare less than 2.2.0 (transitivity)"
        );
    }

    #[test]
    fn equal_triples_compare_equal() {
        assert_eq!(Version::new(2, 1, 274), Version::new(2, 1, 274));
    }

    #[test]
    fn display_renders_dotted_triple() {
        assert_eq!(Version::new(2, 1, 274).to_string(), "2.1.274");
    }

    /// §6.2: a stamp's `reviewed_version` must be exactly a triple — no
    /// trailing text, unlike a changelog heading.
    #[test]
    fn parse_exact_accepts_bare_triple_only() {
        assert_eq!(
            Version::parse_exact("2.1.274"),
            Some(Version::new(2, 1, 274))
        );
        assert_eq!(
            Version::parse_exact("2.1.274 (2026-09-20)"),
            None,
            "trailing text is not permitted for a raw stamp field"
        );
        assert_eq!(
            Version::parse_exact("2.1"),
            None,
            "missing the patch component"
        );
        assert_eq!(Version::parse_exact("not a version"), None);
        assert_eq!(Version::parse_exact(""), None);
    }

    /// R2, S-VER-1/3: `find_first` mirrors the unanchored regex — it
    /// matches a triple anywhere in the text, and returns `None` when no
    /// digit run of the right shape exists.
    #[test]
    fn find_first_matches_regex_shape() {
        assert_eq!(
            Version::find_first("2.1.274 (Claude Code)\n"),
            Some(Version::new(2, 1, 274))
        );
        assert_eq!(
            Version::find_first("Claude Code version 2.1.274\n"),
            Some(Version::new(2, 1, 274)),
            "the match need not be at the start of the text"
        );
        assert_eq!(
            Version::find_first("banana\u{1b}[31m\n"),
            None,
            "no MAJOR.MINOR.PATCH run exists in this text"
        );
        assert_eq!(Version::find_first(""), None);
    }
}
