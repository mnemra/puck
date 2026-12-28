//! R-1 (`docs/specs/2026-11-19-puck-config.md`): puck's closed settings registry.
//!
//! One row per setting, compiled in. The value type is closed at two variants,
//! with no string variant: a registry value can therefore never be spliced into
//! an argv or an environment as text (R-1). This module reads no environment
//! variable and no file.

use std::fmt;

/// The listed-file identity DS-1 carries: the file name under
/// `$HOME/.config/<plugin>/`. A row names the one file its key may appear in.
pub(crate) const DS1: &str = "home.toml";

/// R-5: `stash_stops` unset means this many stops between auto-stashes.
/// An admitted heuristic: twelve is a judgement about how much unstashed context is
/// tolerable, not a measurement, and just as movable.
pub(crate) const DEFAULT_STOPS: i64 = 12;

/// What a row admits. Closed: a third variant must fail to compile where
/// [`Value`] and this type are matched (the R-1 in-crate test matches each with
/// no wildcard arm).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Boolean,
    /// Inclusive bounds.
    Integer {
        min: i64,
        max: i64,
    },
}

/// A registry value. Same closure as [`Kind`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Value {
    Boolean(bool),
    Integer(i64),
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Boolean(b) => write!(f, "{b}"),
            Self::Integer(n) => write!(f, "{n}"),
        }
    }
}

/// One setting: key, value type, built-in default (or none), and the one listed
/// file the key may appear in.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Row {
    pub(crate) key: &'static str,
    pub(crate) kind: Kind,
    pub(crate) default: Option<Value>,
    pub(crate) file: &'static str,
}

/// The registry: the Data Model's rows, in its order.
pub(crate) const REGISTRY: &[Row] = &[
    Row {
        key: "maintain_project_working_dir",
        kind: Kind::Boolean,
        default: None,
        file: DS1,
    },
    Row {
        key: "stash_stops",
        kind: Kind::Integer {
            min: i64::MIN,
            max: i64::MAX,
        },
        default: Some(Value::Integer(DEFAULT_STOPS)),
        file: DS1,
    },
    Row {
        key: "stash_disable",
        kind: Kind::Boolean,
        default: Some(Value::Boolean(false)),
        file: DS1,
    },
    Row {
        key: "resume_guard_disable",
        kind: Kind::Boolean,
        default: Some(Value::Boolean(false)),
        file: DS1,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    /// R-1 criterion 1 (registry half): exactly the four Data Model rows, no
    /// other key, each with its type, bounds, default and file.
    #[test]
    fn r1_registry_is_exactly_the_four_data_model_rows() {
        let got: Vec<_> = REGISTRY
            .iter()
            .map(|r| (r.key, r.kind, r.default, r.file))
            .collect();
        let want = vec![
            ("maintain_project_working_dir", Kind::Boolean, None, DS1),
            (
                "stash_stops",
                Kind::Integer {
                    min: i64::MIN,
                    max: i64::MAX,
                },
                Some(Value::Integer(12)),
                DS1,
            ),
            (
                "stash_disable",
                Kind::Boolean,
                Some(Value::Boolean(false)),
                DS1,
            ),
            (
                "resume_guard_disable",
                Kind::Boolean,
                Some(Value::Boolean(false)),
                DS1,
            ),
        ];
        assert_eq!(got, want);
    }

    /// R-1 criterion 3: every variant of the value type and of its kind is
    /// matched with no wildcard arm, so a third variant fails to compile here
    /// until this test is changed.
    #[test]
    fn r1_value_type_has_exactly_two_variants_matched_without_a_wildcard() {
        fn value_tag(v: Value) -> &'static str {
            match v {
                Value::Boolean(_) => "boolean",
                Value::Integer(_) => "integer",
            }
        }
        fn kind_tag(k: Kind) -> &'static str {
            match k {
                Kind::Boolean => "boolean",
                Kind::Integer { .. } => "integer",
            }
        }
        assert_eq!(value_tag(Value::Boolean(true)), "boolean");
        assert_eq!(value_tag(Value::Integer(1)), "integer");
        assert_eq!(kind_tag(Kind::Boolean), "boolean");
        assert_eq!(kind_tag(Kind::Integer { min: 0, max: 1 }), "integer");
    }
}
