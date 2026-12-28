//! R-5 (`docs/specs/2026-11-19-puck-config.md`): the auto-stash's effective
//! state, from the resolver's settings. The minimum lives here; the default,
//! 12, lives in the registry's `stash_stops` row (`config_registry`).

use crate::config_registry::Value;
use crate::config_resolver::{ResolveError, Resolved};

/// R-5: a threshold below this is raised to it.
pub(crate) const MIN_STOPS: i64 = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum StashState {
    Off,
    Threshold(i64),
    /// R-2's text, naming the setting that could not be read.
    Error(String),
}

/// R-5's rule over the two settings.
pub(crate) fn state_of(disable: bool, stops: i64) -> StashState {
    if disable || stops == 0 {
        StashState::Off
    } else {
        StashState::Threshold(stops.max(MIN_STOPS))
    }
}

/// The stash state for a resolver result. An error anywhere in DS-1 is an error
/// for both stash settings (R-2), so the state carries R-2's text, prefixed
/// with the setting it names: `stash_disable` when the error is that key's,
/// else `stash_stops`.
pub(crate) fn stash_state(resolved: &Result<Resolved, ResolveError>) -> StashState {
    let resolved = match resolved {
        Ok(resolved) => resolved,
        Err(err) => {
            let setting = match err.key() {
                Some("stash_disable") => "stash_disable",
                _ => "stash_stops",
            };
            return StashState::Error(format!("{setting}: {err}"));
        }
    };
    let value = |key: &str| {
        resolved
            .settings
            .iter()
            .find(|s| s.key == key)
            .and_then(|s| s.value)
    };
    match (value("stash_disable"), value("stash_stops")) {
        (Some(Value::Boolean(disable)), Some(Value::Integer(stops))) => state_of(disable, stops),
        _ => StashState::Error("stash_stops: the registry holds no usable stash row".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;
    use crate::config_registry::{DS1, REGISTRY};
    use crate::config_resolver::{ListedFile, resolve};

    fn state_for(ds1: Option<&str>) -> (StashState, String) {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("home.toml");
        if let Some(text) = ds1 {
            fs::write(&path, text).unwrap();
        }
        let got = resolve(
            REGISTRY,
            &[ListedFile {
                name: DS1,
                path: Some(path.clone()),
            }],
        );
        (stash_state(&got), path.display().to_string())
    }

    /// R-5 criterion 1: 0, 1, 2, 3, -5 and 40 give off, 3, 3, 3, 3 and 40.
    #[test]
    fn r5_the_threshold_table() {
        let cases = [
            (0, StashState::Off),
            (1, StashState::Threshold(3)),
            (2, StashState::Threshold(3)),
            (3, StashState::Threshold(3)),
            (-5, StashState::Threshold(3)),
            (40, StashState::Threshold(40)),
        ];
        for (stops, want) in cases {
            let (got, _) = state_for(Some(&format!("stash_stops = {stops}\n")));
            assert_eq!(got, want, "stash_stops = {stops}");
        }
    }

    /// R-5 criterion 1: unset is 12, and `stash_disable = true` wins over any
    /// threshold.
    #[test]
    fn r5_unset_is_12_and_stash_disable_wins() {
        assert_eq!(state_for(None).0, StashState::Threshold(12));
        assert_eq!(state_for(Some("")).0, StashState::Threshold(12));
        let (got, _) = state_for(Some("stash_stops = 40\nstash_disable = true\n"));
        assert_eq!(got, StashState::Off);
        let (got, _) = state_for(Some("stash_disable = false\n"));
        assert_eq!(got, StashState::Threshold(12));
    }

    /// R-5 as a property over the whole i64 range: not disabled, 0 is off and
    /// any other value is `max(n, 3)`; disabled is off for every value.
    #[test]
    fn r5_the_clamp_over_the_i64_range() {
        let mut values = vec![
            i64::MIN,
            i64::MIN + 1,
            -1,
            0,
            1,
            2,
            3,
            4,
            i64::MAX - 1,
            i64::MAX,
        ];
        let mut x: u64 = 0xD1B5_4A32_D192_ED03;
        for _ in 0..500 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            values.push(x as i64);
        }
        for n in values {
            let want = if n == 0 {
                StashState::Off
            } else {
                StashState::Threshold(n.max(MIN_STOPS))
            };
            assert_eq!(state_of(false, n), want, "{n}");
            assert_eq!(state_of(true, n), StashState::Off, "{n}");
        }
    }

    /// R-5 criterion 2: `stash_stops = "x"` is an error state whose text holds
    /// DS-1's path, the line and `stash_stops`.
    #[test]
    fn r5_a_string_stash_stops_is_an_error_naming_path_line_and_key() {
        let (got, path) = state_for(Some("# c\nstash_stops = \"x\"\n"));
        match got {
            StashState::Error(text) => {
                assert_eq!(
                    text,
                    format!("stash_stops: {path}:2 `stash_stops` must be an integer")
                );
            }
            other => panic!("{other:?}"),
        }
    }

    /// R-5: a read error is an error state too, naming the stash setting.
    #[test]
    fn r5_a_read_error_is_an_error_state_naming_the_setting() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("home.toml");
        fs::create_dir(&path).unwrap();
        let got = resolve(
            REGISTRY,
            &[ListedFile {
                name: DS1,
                path: Some(path.clone()),
            }],
        );
        match stash_state(&got) {
            StashState::Error(text) => {
                assert!(text.contains("stash_stops"), "{text}");
                assert!(text.contains(&path.display().to_string()), "{text}");
            }
            other => panic!("{other:?}"),
        }
    }

    /// W2: the stash state's message holds no control byte even when the key
    /// that failed carried one.
    #[test]
    fn r5_the_error_message_carries_escaped_text_only() {
        let (got, _) = state_for(Some("\"a\\u001b[2Jb\" = true\n"));
        match got {
            StashState::Error(text) => {
                assert!(text.starts_with("stash_stops: "), "{text:?}");
                assert!(!text.chars().any(char::is_control), "{text:?}");
                assert!(text.contains("a\\u{1b}[2Jb"), "{text:?}");
            }
            other => panic!("{other:?}"),
        }
    }

    /// The prefix names the setting that failed: `stash_disable` when that key
    /// is the one in error (R-5, "naming the setting that could not be read").
    #[test]
    fn r5_a_string_stash_disable_is_an_error_naming_stash_disable() {
        let (got, path) = state_for(Some("# c\nstash_disable = \"x\"\n"));
        assert_eq!(
            got,
            StashState::Error(format!(
                "stash_disable: {path}:2 `stash_disable` must be a boolean"
            ))
        );
    }
}
