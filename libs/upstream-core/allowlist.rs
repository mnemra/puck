//! `#3336` R16: the compiled egress allowlist `puck upstream docs`
//! fetches through — the only three URL prefixes this tool will ever
//! fetch from. Widening it is a source-code change, never a config
//! change: nothing in `cmd/puck/upstream-sources.toml` or a `--sources`
//! fixture can add a fourth (F19; control-integrity CI2).
//!
//! This module only classifies a URL string; it never fetches and never
//! reads a file.

/// R16's exactly-three prefixes. Checked as "starts with any of these",
/// not "starts with the first that applies" — order carries no meaning.
pub const ALLOWED_URL_PREFIXES: [&str; 3] = [
    "https://platform.claude.com/",
    "https://code.claude.com/docs/",
    "https://raw.githubusercontent.com/anthropics/claude-code/",
];

/// The remainder after a matched prefix may contain only these bytes
/// (security review, finding 5, `#3336` T8): every URL in the compiled
/// sources list is plain ASCII with no percent-encoding, so restricting
/// to this set costs nothing there, and it closes the whole class of
/// encoded-`..` variant at once rather than enumerating them. Chosen to
/// be the smallest set the seeded list actually needs — alphanumerics, a
/// path separator, and the handful of punctuation marks a slug or a
/// (currently unused, but plausible) query string needs.
const PERMITTED_REMAINDER_CHARS: &str = "/?=&._~-";

/// True when every character of `remainder` is ASCII-alphanumeric or one
/// of [`PERMITTED_REMAINDER_CHARS`] — an allowlist over the remainder's
/// own charset, not a blocklist over specific escape sequences.
fn is_permitted_remainder(remainder: &str) -> bool {
    remainder
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || PERMITTED_REMAINDER_CHARS.contains(c))
}

/// R16: true when `url` may be fetched — starts with one of
/// [`ALLOWED_URL_PREFIXES`], carries no userinfo and no fragment, and the
/// remainder after the matched prefix is composed only of
/// [`PERMITTED_REMAINDER_CHARS`] and contains no `..` path segment.
///
/// The remainder's charset is checked BEFORE the `..` segment check, not
/// instead of it: enumerating the forbidden (`..` alone) let every
/// encoded or alternately-delimited variant through — measured against
/// this exact function before this fix: `%2e%2e`, `..%2f`, `%2E%2E`,
/// `..\..\` and `..;/` (a path-parameter-delimited traversal some
/// servers still honour) all returned `true`. Requiring a PERMITTED
/// charset instead closes the whole class — a `%`, a `\` or a `;`
/// anywhere in the remainder is rejected outright, so there is no encoded
/// form of `..` left to enumerate. The bare `..` check is kept too (an
/// unencoded `..` is itself inside the permitted charset, since `.` and
/// `-`/`/` are, so the charset check alone would not catch it).
///
/// The three checks (userinfo, fragment, path traversal) are independent
/// rather than relying on the prefix match alone to exclude userinfo and
/// a fragment incidentally (it mostly would, for these three prefixes,
/// since a userinfo component sits *before* the host and so breaks the
/// literal prefix match — but a fragment does not:
/// `https://code.claude.com/docs/x.md#@evil` still matches the prefix and
/// must be rejected on its own terms).
#[must_use]
pub fn is_allowed(url: &str) -> bool {
    let Some(prefix) = ALLOWED_URL_PREFIXES
        .iter()
        .find(|prefix| url.starts_with(**prefix))
    else {
        return false;
    };
    if url.contains('#') {
        return false;
    }
    if has_userinfo(url) {
        return false;
    }
    let Some(remainder) = url.get(prefix.len()..) else {
        return false;
    };
    if !is_permitted_remainder(remainder) {
        return false;
    }
    !remainder.split('/').any(|segment| segment == "..")
}

/// True when the URL's authority component — the substring between
/// `://` and the first `/`, `?` or `#` after it — carries userinfo (a
/// `user[:pass]@` before the host, as in `https://user@host/…`). Scoped
/// to that substring specifically so an `@` inside the path or query is
/// never mistaken for one.
fn has_userinfo(url: &str) -> bool {
    let Some((_, after_scheme)) = url.split_once("://") else {
        return false;
    };
    let authority = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    authority.contains('@')
}

// The spec-derived acceptance suite for R16 (S-URL-1, S-URL-2) is a
// separate context's to author (D6) at the binary level, against
// `puck upstream docs`. What follows is a minimal sanity check on this
// module's own two non-trivial branches — the ones simple prefix
// matching alone wouldn't already guarantee — kept small on purpose so
// it doesn't shadow that suite.
#[cfg(test)]
mod tests {
    use super::is_allowed;

    #[test]
    fn accepts_a_url_that_matches_a_prefix_cleanly() {
        assert!(is_allowed("https://code.claude.com/docs/en/hooks.md"));
    }

    /// The one branch prefix-matching alone can't catch: a URL that
    /// matches a compiled prefix and then escapes it with `..`.
    #[test]
    fn rejects_a_path_traversal_segment_after_the_prefix() {
        assert!(!is_allowed("https://code.claude.com/docs/../x"));
    }

    /// The other: a fragment is client-side only, but R16 forbids it
    /// outright rather than relying on that, so a URL matching a prefix
    /// cleanly must still be rejected when one is present.
    #[test]
    fn rejects_a_fragment_even_when_the_prefix_otherwise_matches() {
        assert!(!is_allowed(
            "https://code.claude.com/docs/en/hooks.md#@evil"
        ));
    }

    /// Security review finding 5: every one of these passed the OLD
    /// `..`-only check (measured directly against the pre-fix function).
    /// The permitted-charset check rejects all five without needing to
    /// enumerate any of them by name.
    #[test]
    fn rejects_every_encoded_or_alternately_delimited_traversal_variant() {
        for suffix in [
            "%2e%2e",
            "..%2f",
            "%2E%2E",
            "..\\..\\",
            "..;/",
            "%2e%2e/etc/passwd",
        ] {
            let url = format!("https://code.claude.com/docs/{suffix}");
            assert!(!is_allowed(&url), "{url} must be rejected");
        }
    }

    /// A query string (`?`/`=`/`&`) stays in the permitted charset — the
    /// fix narrows to what the seeded list needs, not to a bare path.
    #[test]
    fn accepts_a_query_string_in_the_permitted_charset() {
        assert!(is_allowed(
            "https://code.claude.com/docs/en/hooks.md?a=1&b=2"
        ));
    }
}
