//! TRIG (Data Model of the retro spec): what a tracker row or a commit does to the
//! reader. Pure functions over strings; no git, no tracker.
//!
//! The vocabulary is closed on purpose (LD-3): a row fires on a whole action, never a
//! word inside a summary, so `ruling`, `ruled` and `scope` never fire.

use crate::retro_types::Tier;

/// Paths under here are agent memory: excluded from DEPENDENCY and CONTROL matching,
/// and a commit touching only these is "memory-only".
const MEMORY_PREFIX: &str = ".claude/agent-memory/";

const DEPENDENCY_BASENAMES: [&str; 11] = [
    "Cargo.toml",
    "Cargo.lock",
    "package.json",
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "go.mod",
    "go.sum",
    "pyproject.toml",
    "uv.lock",
    "deny.toml",
];

const CONTROL_DIRECTORIES: [&str; 7] = [
    "hooks", "agents", "canon", "specs", ".github", "rules", ".cargo",
];

/// Name segments: a path component split on non-alphanumerics, case-folded, compared
/// whole. `author` is not `auth`; `oauth2` is not `oauth`.
const CONTROL_SEGMENTS: [&str; 17] = [
    "auth",
    "secret",
    "secrets",
    "credential",
    "credentials",
    "token",
    "tokens",
    "guard",
    "sandbox",
    "permission",
    "permissions",
    "oauth",
    "tls",
    "crypto",
    "hook",
    "check",
    "gate",
];

/// The row side of TRIG: whole action, case-folded.
pub fn row_tier(action: &str) -> Option<Tier> {
    match action.to_lowercase().as_str() {
        "parked" | "parked-for-peter" | "retro-item" | "hard-stop" => Some(Tier::Parked),
        "incident" => Some(Tier::Incident),
        "deviation" => Some(Tier::Deviation),
        "security" => Some(Tier::Security),
        "scope-premise" => Some(Tier::Scope),
        "open-decision" | "open-question" => Some(Tier::Open),
        _ => None,
    }
}

/// `near`: an action outside TRIG that holds one of the listed words or starts `open-`.
/// Only meaningful for an action `row_tier` rejected.
pub fn is_near(action: &str) -> bool {
    let a = action.to_lowercase();
    a.starts_with("open-")
        || [
            "park",
            "incident",
            "deviat",
            "secur",
            "premise",
            "hard-stop",
            "retro",
        ]
        .iter()
        .any(|w| a.contains(w))
}

pub fn is_memory_path(path: &str) -> bool {
    path.starts_with(MEMORY_PREFIX)
}

/// True when the commit changed paths and every one is agent memory.
pub fn memory_only(paths: &[String]) -> bool {
    !paths.is_empty() && paths.iter().all(|p| is_memory_path(p))
}

fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub fn is_dependency_path(path: &str) -> bool {
    !is_memory_path(path) && DEPENDENCY_BASENAMES.contains(&basename(path))
}

pub fn is_control_path(path: &str) -> bool {
    if is_memory_path(path) {
        return false;
    }
    let comps: Vec<&str> = path.split('/').filter(|c| !c.is_empty()).collect();
    let Some((last, dirs)) = comps.split_last() else {
        return false;
    };
    if dirs.iter().any(|d| {
        CONTROL_DIRECTORIES
            .iter()
            .any(|c| d.eq_ignore_ascii_case(c))
    }) {
        return true;
    }
    if last.eq_ignore_ascii_case("justfile") {
        return true;
    }
    // `.claude/settings*`: the entry directly under `.claude/`.
    if comps.first() == Some(&".claude") && comps.get(1).is_some_and(|c| c.starts_with("settings"))
    {
        return true;
    }
    comps.iter().any(|c| {
        c.to_lowercase()
            .split(|ch: char| !ch.is_alphanumeric())
            .any(|seg| CONTROL_SEGMENTS.contains(&seg))
    })
}

/// A `Retro:` line's valid values (merge skill names the same four).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetroValue {
    Security,
    Scope,
    Deviation,
    Routine,
}

/// Body lines (everything after the subject) that are exactly `Retro: <value>` for one
/// of the four values. `Retro: routine please` and `Retro: whatever` are not valid.
pub fn retro_values(message: &str) -> Vec<RetroValue> {
    message
        .lines()
        .skip(1)
        .filter_map(|l| match l {
            "Retro: security" => Some(RetroValue::Security),
            "Retro: scope" => Some(RetroValue::Scope),
            "Retro: deviation" => Some(RetroValue::Deviation),
            "Retro: routine" => Some(RetroValue::Routine),
            _ => None,
        })
        .collect()
}

/// The commit side of TRIG. A commit that fires several tiers prints once, at the first
/// in TRIG order. `Retro: routine` clears only CONTROL, never DEPENDENCY.
pub fn commit_tier(paths: &[String], values: &[RetroValue]) -> Option<Tier> {
    if values.contains(&RetroValue::Deviation) {
        Some(Tier::Deviation)
    } else if values.contains(&RetroValue::Security) {
        Some(Tier::Security)
    } else if paths.iter().any(|p| is_dependency_path(p)) {
        Some(Tier::Dependency)
    } else if values.contains(&RetroValue::Scope) {
        Some(Tier::Scope)
    } else if values.is_empty() && paths.iter().any(|p| is_control_path(p)) {
        Some(Tier::Control)
    } else {
        None
    }
}

/// Every `#<3-5 digits>` in `text`, in order. A run of digits longer than five is not
/// a task number.
pub fn task_numbers(text: &str) -> Vec<i64> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find('#') {
        rest = rest.get(at + 1..).unwrap_or("");
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if (3..=5).contains(&digits.len())
            && let Ok(n) = digits.parse()
        {
            out.push(n);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_fire_on_a_whole_case_folded_action_only() {
        assert_eq!(row_tier("PARKED"), Some(Tier::Parked));
        assert_eq!(row_tier("scope-premise"), Some(Tier::Scope));
        for never in ["ruling", "ruled", "scope", "landed", "parked-later"] {
            assert_eq!(row_tier(never), None, "{never}");
        }
    }

    #[test]
    fn near_holds_the_listed_words_and_the_open_prefix() {
        for near in [
            "parking-lot",
            "incidental",
            "deviated",
            "secure-fix",
            "premises",
            "hard-stopped",
            "retro-note",
            "open-thing",
        ] {
            assert!(is_near(near), "{near}");
        }
        for far in ["ruling", "scope", "landed"] {
            assert!(!is_near(far), "{far}");
        }
    }

    #[test]
    fn control_segments_match_whole_names_only() {
        for yes in [
            "src/hook.rs",
            "scripts/check-foo.py",
            "src/gate.rs",
            "src/auth.rs",
            "src/my-auth-thing.rs",
            "src/auth/mod.rs",
            "src/Auth.rs",
            "a/credentials.rs",
            "x/tls.rs",
        ] {
            assert!(is_control_path(yes), "{yes}");
        }
        for no in [
            "src/author.rs",
            "src/tokenizer.rs",
            "src/oauth2.rs",
            "docs/hooks.md",
            "docs/agent/x.md",
        ] {
            assert!(!is_control_path(no), "{no}");
        }
    }

    #[test]
    fn control_directories_basenames_and_claude_settings() {
        for yes in [
            "plugin-public/hooks/x.sh",
            "plugin-public/rules/x.md",
            ".cargo/config.toml",
            "agents/Sift.md",
            "docs/specs/s.md",
            ".github/workflows/ci.yml",
            "justfile",
            ".claude/settings.json",
            ".claude/settings.local.json",
        ] {
            assert!(is_control_path(yes), "{yes}");
        }
        assert!(!is_control_path(".claude/agent-memory/puck-Auth/auth.md"));
    }

    #[test]
    fn retro_lines_are_exact_body_lines() {
        assert_eq!(
            retro_values("s\n\nRetro: routine\n"),
            vec![RetroValue::Routine]
        );
        assert!(retro_values("s\n\nRetro: routine please\n").is_empty());
        assert!(
            retro_values("Retro: security").is_empty(),
            "the subject is not a body line"
        );
    }

    #[test]
    fn routine_never_clears_a_dependency_fire() {
        let paths = vec!["Cargo.toml".to_owned()];
        assert_eq!(
            commit_tier(&paths, &[RetroValue::Routine]),
            Some(Tier::Dependency)
        );
        let ctl = vec!["hooks/x.sh".to_owned()];
        assert_eq!(commit_tier(&ctl, &[]), Some(Tier::Control));
        assert_eq!(commit_tier(&ctl, &[RetroValue::Routine]), None);
        assert_eq!(
            commit_tier(&ctl, &[RetroValue::Security]),
            Some(Tier::Security)
        );
    }

    #[test]
    fn task_numbers_take_three_to_five_digit_runs() {
        assert_eq!(
            task_numbers("feat: x (#4545) and #31 #123456 #777"),
            vec![4545, 777]
        );
    }

    #[test]
    fn memory_only_needs_at_least_one_path() {
        assert!(!memory_only(&[]));
        assert!(memory_only(&[".claude/agent-memory/a/b.md".to_owned()]));
        assert!(!memory_only(&[
            ".claude/agent-memory/a/b.md".to_owned(),
            "src/a.rs".to_owned()
        ]));
    }
}
