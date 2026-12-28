//! R-11's seven patterns (`docs/specs/2026-11-19-puck-config.md`), the one copy every test
//! that checks model text uses. A test binary includes it with
//! `#[path = "support/patterns.rs"] mod patterns;`, not through `support/mod.rs`: a binary
//! that never checks model text would otherwise carry it unused.

/// One pattern: whether the text holds what the model must never be told.
type Pattern = fn(&str) -> bool;

/// The seven patterns in the order the spec lists them, each with the canned string it is
/// first checked against (the control).
const SEVEN: [(&str, Pattern); 7] = [
    ("/tmp/x", bars_absolute_path),
    ("brain.toml", |t| t.contains("brain.toml")),
    ("home.toml", |t| t.contains("home.toml")),
    ("~/.config", |t| t.contains(".config")),
    ("config setup", |t| t.contains("config setup")),
    ("puck config", |t| t.contains("puck config")),
    ("BRAIN_DB_PATH", bars_variable),
];

/// `(^|[\s"'(=:])/[^\s/]`
fn bars_absolute_path(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    chars.iter().enumerate().any(|(i, c)| {
        let boundary = i == 0
            || chars
                .get(i - 1)
                .is_some_and(|p| p.is_whitespace() || matches!(p, '"' | '\'' | '(' | '=' | ':'));
        *c == '/'
            && boundary
            && chars
                .get(i + 1)
                .is_some_and(|n| !n.is_whitespace() && *n != '/')
    })
}

/// `\$?\b[A-Z][A-Z0-9_]{2,}\b`: a whole word of three or more upper-case characters, digits
/// and underscores that starts with a letter.
fn bars_variable(text: &str) -> bool {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .any(|word| {
            word.len() >= 3
                && word.starts_with(|c: char| c.is_ascii_uppercase())
                && word
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        })
}

/// The control first: each pattern matches its canned string. Then `text` matches none.
pub fn assert_matches_none_of_the_seven(text: &str) {
    for (canned, pattern) in SEVEN {
        assert!(pattern(canned), "control: a pattern must match {canned:?}");
    }
    for (canned, pattern) in SEVEN {
        assert!(
            !pattern(text),
            "{text:?} matches the pattern for {canned:?}"
        );
    }
}
