//! R45 (b) / R40 (p) — the attribution instrument: *which source decided*
//! that a path is ignored. libgit2's ignore test answers yes or no and never
//! names a rule or a source, so this is tool code.
//!
//! ⛔ **Conservative by construction.** The evaluator understands exactly the
//! gitignore forms the committed `.gitignore` files of this workspace's
//! repositories use — `*`, `?`, `**` as a whole path segment, a leading or
//! interior `/` (anchoring), a trailing `/` (directories only), `#` comments
//! and `!` negation — and answers [`Verdict::Undecided`] for anything else
//! (`[…]` classes, a backslash, `**` glued to other characters). `Undecided`
//! is never a permit: R45 (b) reads it as "not a committed rule's decision",
//! so the entry is classified instead of ignored. The failure direction is
//! the safe one (`control-integrity` CI2): an unparseable rule can only cost
//! a refusal, never a deletion.
//!
//! Last match wins inside one file; the deepest `.gitignore` is consulted
//! first, then `info/exclude`, then the global file (git's precedence). Only
//! the first source that has an opinion decides.

/// What one source's rules say about one path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The last matching rule ignores the path.
    Ignored,
    /// The last matching rule is a `!` negation.
    NotIgnored,
    /// No rule matches.
    NoMatch,
    /// A rule this evaluator cannot read might match, so no claim is made.
    Undecided,
}

#[derive(Debug)]
struct Rule {
    negated: bool,
    dir_only: bool,
    anchored: bool,
    /// Pattern segments split on `/` (anchored form) or the single basename
    /// pattern (unanchored form).
    segments: Vec<String>,
    supported: bool,
}

/// One parsed ignore file, rooted at the directory it lives in.
#[derive(Debug)]
pub struct RuleSet {
    rules: Vec<Rule>,
    ignore_case: bool,
}

impl RuleSet {
    /// Parses `text` (the bytes of one ignore file). Never fails: a line the
    /// evaluator cannot read is kept as an unsupported rule so that
    /// [`RuleSet::verdict`] can refuse to decide past it.
    #[must_use]
    pub fn parse(text: &str, ignore_case: bool) -> Self {
        let mut rules = Vec::new();
        for raw in text.lines() {
            let line = raw.trim_end_matches('\r');
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            // Trailing spaces are significant only when escaped, and escapes
            // are unsupported: a trailing space is a line this cannot read.
            let unreadable_tail = line.ends_with(' ');
            let (negated, body) = match line.strip_prefix('!') {
                Some(rest) => (true, rest),
                None => (false, line),
            };
            let (dir_only, body) = match body.strip_suffix('/') {
                Some(rest) => (true, rest),
                None => (false, body),
            };
            if body.is_empty() {
                continue;
            }
            let anchored = body.contains('/');
            let body = body.strip_prefix('/').unwrap_or(body);
            let segments: Vec<String> = body.split('/').map(str::to_string).collect();
            let supported = !unreadable_tail && segments.iter().all(|s| segment_supported(s));
            rules.push(Rule {
                negated,
                dir_only,
                anchored,
                segments,
                supported,
            });
        }
        Self { rules, ignore_case }
    }

    /// The verdict for `rel` — components relative to this file's directory —
    /// where `is_dir` says whether the path is a directory.
    #[must_use]
    pub fn verdict(&self, rel: &[&str], is_dir: bool) -> Verdict {
        for rule in self.rules.iter().rev() {
            if !rule.supported {
                // It might match and override every earlier rule.
                return Verdict::Undecided;
            }
            if rule.dir_only && !is_dir {
                continue;
            }
            if rule.matches(rel, self.ignore_case) {
                return if rule.negated {
                    Verdict::NotIgnored
                } else {
                    Verdict::Ignored
                };
            }
        }
        Verdict::NoMatch
    }
}

fn segment_supported(segment: &str) -> bool {
    if segment == "**" {
        return true;
    }
    !segment.contains("**") && !segment.contains(['[', ']', '\\'])
}

impl Rule {
    fn matches(&self, rel: &[&str], ignore_case: bool) -> bool {
        if !self.anchored {
            // A slash-free pattern matches the basename at any depth.
            return match (self.segments.as_slice(), rel.last()) {
                ([pattern], Some(name)) => glob(pattern, name, ignore_case),
                _ => false,
            };
        }
        match_segments(&self.segments, rel, ignore_case)
    }
}

/// Matches pattern segments against path components; a `**` segment spans
/// zero or more components.
fn match_segments(pattern: &[String], path: &[&str], ignore_case: bool) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((first, rest)) if first == "**" => {
            if rest.is_empty() {
                // A trailing `/**` matches everything inside, not the
                // directory itself.
                return !path.is_empty();
            }
            (0..=path.len())
                .any(|skip| match_segments(rest, path.get(skip..).unwrap_or(&[]), ignore_case))
        }
        Some((first, rest)) => match path.split_first() {
            Some((name, tail)) => {
                glob(first, name, ignore_case) && match_segments(rest, tail, ignore_case)
            }
            None => false,
        },
    }
}

/// `*` and `?` over one path component; neither crosses a `/` because the
/// caller has already split on it.
fn glob(pattern: &str, text: &str, ignore_case: bool) -> bool {
    let fold = |s: &str| -> Vec<char> {
        if ignore_case {
            s.chars().flat_map(char::to_lowercase).collect()
        } else {
            s.chars().collect()
        }
    };
    let p = fold(pattern);
    let t = fold(text);
    glob_chars(&p, &t)
}

fn glob_chars(pattern: &[char], text: &[char]) -> bool {
    match pattern.split_first() {
        None => text.is_empty(),
        Some(('*', rest)) => {
            (0..=text.len()).any(|n| glob_chars(rest, text.get(n..).unwrap_or(&[])))
        }
        Some(('?', rest)) => match text.split_first() {
            Some((_, tail)) => glob_chars(rest, tail),
            None => false,
        },
        Some((c, rest)) => match text.split_first() {
            Some((t, tail)) => c == t && glob_chars(rest, tail),
            None => false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(rules: &str, path: &str, is_dir: bool) -> Verdict {
        let parts: Vec<&str> = path.split('/').collect();
        RuleSet::parse(rules, false).verdict(&parts, is_dir)
    }

    #[test]
    fn a_slash_free_pattern_matches_the_basename_at_any_depth() {
        assert_eq!(v("*.log\n", "a/b/build.log", false), Verdict::Ignored);
        assert_eq!(v("*.log\n", "a/b/build.txt", false), Verdict::NoMatch);
    }

    #[test]
    fn a_trailing_slash_matches_directories_only() {
        assert_eq!(v("target/\n", "target", true), Verdict::Ignored);
        assert_eq!(v("target/\n", "target", false), Verdict::NoMatch);
    }

    #[test]
    fn a_pattern_with_a_slash_is_anchored_to_the_file_directory() {
        assert_eq!(v("/plugin\n", "plugin", true), Verdict::Ignored);
        assert_eq!(v("/plugin\n", "x/plugin", true), Verdict::NoMatch);
        assert_eq!(
            v(".claude/*\n", ".claude/settings", false),
            Verdict::Ignored
        );
        assert_eq!(v(".claude/*\n", ".claude/a/b", false), Verdict::NoMatch);
    }

    #[test]
    fn the_last_matching_rule_wins_and_a_negation_re_includes() {
        let rules = ".claude/*\n!.claude/agent-memory/\n";
        assert_eq!(v(rules, ".claude/agent-memory", true), Verdict::NotIgnored);
        assert_eq!(v(rules, ".claude/settings.json", false), Verdict::Ignored);
    }

    #[test]
    fn double_star_spans_zero_or_more_components() {
        assert_eq!(v("a/**/z\n", "a/z", false), Verdict::Ignored);
        assert_eq!(v("a/**/z\n", "a/b/c/z", false), Verdict::Ignored);
        assert_eq!(v("a/**\n", "a/b", false), Verdict::Ignored);
        assert_eq!(v("a/**\n", "a", true), Verdict::NoMatch);
    }

    #[test]
    fn an_unreadable_rule_makes_the_whole_answer_undecided() {
        assert_eq!(v("[ab].txt\n", "a.txt", false), Verdict::Undecided);
        // A readable rule AFTER the unreadable one still decides: last wins.
        assert_eq!(v("[ab].txt\n*.txt\n", "a.txt", false), Verdict::Ignored);
        assert_eq!(v("*.txt\n[ab].txt\n", "a.txt", false), Verdict::Undecided);
        assert_eq!(v("a\\ b\n", "a b", false), Verdict::Undecided);
    }

    #[test]
    fn case_folding_follows_core_ignorecase() {
        let parts = ["Target"];
        assert_eq!(
            RuleSet::parse("target/\n", true).verdict(&parts, true),
            Verdict::Ignored
        );
        assert_eq!(
            RuleSet::parse("target/\n", false).verdict(&parts, true),
            Verdict::NoMatch
        );
    }

    #[test]
    fn comments_and_blank_lines_are_not_rules() {
        assert_eq!(v("# note\n\n", "x", false), Verdict::NoMatch);
    }
}
