//! Shared value types for `puck retro` (#4545): the refusal, the tracker row, the
//! tier ladder and the two row shapes the tool writes (`retro-run`, `retro-verdict`).
//!
//! Everything parsed from the tracker is converted here, once, into a type that cannot
//! hold the invalid state; the rest of `retro*` works with these.

use std::fmt;

use serde_json::Value;

/// A refusal: `<reason-id>: <message>` first on stderr, non-zero exit, no section
/// printed, no row written. Reason ids are this tool's own (the spec fixes the shape,
/// not the ids), kebab-case like `puck merge`'s.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub id: &'static str,
    pub message: String,
}

impl Refusal {
    pub fn new(id: &'static str, message: impl Into<String>) -> Self {
        let raw: String = message.into();
        Self {
            id,
            message: flatten(&raw),
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.id, self.message)
    }
}

/// The one predicate for a character that must not reach a terminal or a reader raw:
/// controls (C0, DEL, C1 including U+009B), bidirectional overrides and isolates
/// (U+202A-202E, U+2066-2069), zero-width and direction marks (U+200B-200F), the line and
/// paragraph separators (U+2028, U+2029), the byte-order mark (U+FEFF) and the tag block
/// (U+E0000-E007F), and the other characters that print as nothing: the soft hyphen
/// (U+00AD), the combining grapheme joiner (U+034F), the Arabic letter mark (U+061C), the
/// invisible operators and format controls (U+2060-2065, U+206A-206F), the Hangul filler
/// (U+3164), the interlinear annotation marks (U+FFF9-FFFB) and the variation selectors
/// (U+FE00-FE0F, U+E0100-E01EF). Every sanitizer in `retro*` and `status` goes through it.
pub fn is_hostile(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{00AD}'
                | '\u{034F}'
                | '\u{061C}'
                | '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{2060}'..='\u{2065}'
                | '\u{2066}'..='\u{2069}'
                | '\u{206A}'..='\u{206F}'
                | '\u{3164}'
                | '\u{FE00}'..='\u{FE0F}'
                | '\u{FEFF}'
                | '\u{FFF9}'..='\u{FFFB}'
                | '\u{E0000}'..='\u{E007F}'
                | '\u{E0100}'..='\u{E01EF}'
        )
}

/// One physical line: hostile characters (newlines and escapes among them) become
/// spaces. Tracker summaries, commit text and paths are untrusted; none reaches the
/// output raw.
pub fn flatten(s: &str) -> String {
    let spaced: String = s
        .chars()
        .map(|c| if is_hostile(c) { ' ' } else { c })
        .collect();
    spaced.trim().to_owned()
}

/// Multi-line untrusted text for `next`: each line flattened, newlines kept as line
/// breaks (`\r\n` and `\n` both split), tabs kept as spaces.
pub fn lines_of(s: &str) -> Vec<String> {
    s.lines()
        .map(|l| {
            l.chars()
                .map(|c| if is_hostile(c) || c == '\t' { ' ' } else { c })
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect()
}

/// First seven characters of a commit id, for headers.
pub fn short(sha: &str) -> String {
    sha.chars().take(7).collect()
}

/// `a:<digits>`.
pub fn is_activity_item(s: &str) -> bool {
    s.strip_prefix("a:")
        .is_some_and(|d| !d.is_empty() && d.len() <= 18 && d.bytes().all(|b| b.is_ascii_digit()))
}

/// `c:<9 lowercase hex>`.
pub fn is_commit_item(s: &str) -> bool {
    s.strip_prefix("c:").is_some_and(|h| is_hex(h, 9))
}

/// Exactly `len` lowercase hex digits.
pub fn is_hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The tiers, declared in TRIG's print order; the derived `Ord` is that order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    Parked,
    Incident,
    Deviation,
    Security,
    Dependency,
    Scope,
    Open,
    Control,
}

impl Tier {
    pub fn label(self) -> &'static str {
        match self {
            Self::Parked => "PARKED",
            Self::Incident => "INCIDENT",
            Self::Deviation => "DEVIATION",
            Self::Security => "SECURITY",
            Self::Dependency => "DEPENDENCY",
            Self::Scope => "SCOPE",
            Self::Open => "OPEN",
            Self::Control => "CONTROL",
        }
    }

    pub fn from_label(s: &str) -> Option<Self> {
        [
            Self::Parked,
            Self::Incident,
            Self::Deviation,
            Self::Security,
            Self::Dependency,
            Self::Scope,
            Self::Open,
            Self::Control,
        ]
        .into_iter()
        .find(|t| t.label() == s)
    }
}

/// One `activity list` row. Every key must be present (a present `null` is fine for the
/// nullable ones); an absent key is a bad read, never a default.
#[derive(Debug, Clone)]
pub struct Row {
    pub id: i64,
    pub action: String,
    pub task_id: Option<i64>,
    pub target_type: Option<String>,
    pub target_id: Option<i64>,
    pub summary: Option<String>,
    pub created_at: String,
}

impl Row {
    pub fn from_value(v: &Value) -> Result<Self, String> {
        let obj = v.as_object().ok_or("row is not an object")?;
        let key = |k: &str| obj.get(k).ok_or_else(|| format!("row lacks `{k}`"));
        let int = |k: &str| -> Result<i64, String> {
            key(k)?
                .as_i64()
                .ok_or_else(|| format!("`{k}` is not an integer"))
        };
        let text = |k: &str| -> Result<String, String> {
            key(k)?
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| format!("`{k}` is not a string"))
        };
        let opt_int = |k: &str| -> Result<Option<i64>, String> {
            let val = key(k)?;
            if val.is_null() {
                Ok(None)
            } else {
                val.as_i64()
                    .map(Some)
                    .ok_or_else(|| format!("`{k}` is not an integer or null"))
            }
        };
        let opt_text = |k: &str| -> Result<Option<String>, String> {
            let val = key(k)?;
            if val.is_null() {
                Ok(None)
            } else {
                val.as_str()
                    .map(|s| Some(s.to_owned()))
                    .ok_or_else(|| format!("`{k}` is not a string or null"))
            }
        };
        // `actor` must be present like every key, but nothing here reads it.
        text("actor")?;
        Ok(Self {
            id: int("id")?,
            action: text("action")?,
            task_id: opt_int("task_id")?,
            target_type: opt_text("target_type")?,
            target_id: opt_int("target_id")?,
            summary: opt_text("summary")?,
            created_at: text("created_at")?,
        })
    }
}

/// `retro-run` summary JSON: the closed shape of the spec's Data Model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRecord {
    /// The activity row id; a run is named by it.
    pub id: i64,
    pub repo: String,
    pub base: String,
    pub tip: String,
    pub seed: String,
    pub drawn_at: String,
    pub max_activity_id: i64,
    pub chain_broken: bool,
    pub must_read: Vec<(String, Tier)>,
    pub pool: Vec<String>,
    pub drawn: Vec<String>,
}

impl RunRecord {
    /// The `repo` a `retro-run` row names, read without judging the rest of the row:
    /// a bad row refuses only for its own repo (or when this is unreadable).
    pub fn repo_of(row: &Row) -> Option<String> {
        let v: Value = serde_json::from_str(row.summary.as_deref()?).ok()?;
        v.get("repo")?.as_str().map(str::to_owned)
    }

    pub fn parse(row: &Row) -> Result<Self, String> {
        let summary = row.summary.as_deref().ok_or("no summary")?;
        let v: Value = serde_json::from_str(summary).map_err(|e| format!("not JSON: {e}"))?;
        let text = |k: &str| -> Result<String, String> {
            v.get(k)
                .and_then(Value::as_str)
                .map(str::to_owned)
                .ok_or_else(|| format!("`{k}` missing or not a string"))
        };
        let strings = |val: &Value, what: &str| -> Result<Vec<String>, String> {
            val.as_array()
                .ok_or_else(|| format!("`{what}` is not an array"))?
                .iter()
                .map(|x| {
                    x.as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| format!("`{what}` holds a non-string"))
                })
                .collect()
        };
        let list = |k: &str| -> Result<Vec<String>, String> {
            strings(v.get(k).ok_or_else(|| format!("`{k}` missing"))?, k)
        };
        let sha = |k: &str| -> Result<String, String> {
            let s = text(k)?;
            if is_hex(&s, 40) {
                Ok(s)
            } else {
                Err(format!("`{k}` is not a 40-hex commit id"))
            }
        };
        let items = |k: &str| -> Result<Vec<String>, String> {
            let l = list(k)?;
            match l.iter().find(|i| !is_commit_item(i)) {
                Some(bad) => Err(format!("`{k}` holds `{}`, not c:<9 hex>", flatten(bad))),
                None => Ok(l),
            }
        };
        let must_read = v
            .get("must_read")
            .and_then(Value::as_array)
            .ok_or("`must_read` missing or not an array")?
            .iter()
            .map(|m| {
                let item = m
                    .get("item")
                    .and_then(Value::as_str)
                    .filter(|i| is_activity_item(i) || is_commit_item(i))
                    .ok_or("must_read item is neither a:<digits> nor c:<9 hex>")?;
                let tier = m
                    .get("tier")
                    .and_then(Value::as_str)
                    .and_then(Tier::from_label)
                    .ok_or("must_read tier")?;
                Ok((item.to_owned(), tier))
            })
            .collect::<Result<Vec<_>, &str>>()
            .map_err(str::to_owned)?;
        Ok(Self {
            id: row.id,
            repo: text("repo")?,
            base: sha("base")?,
            tip: sha("tip")?,
            seed: text("seed")?,
            drawn_at: text("drawn_at")?,
            max_activity_id: v
                .get("max_activity_id")
                .and_then(Value::as_i64)
                .ok_or("`max_activity_id` missing or not an integer")?,
            chain_broken: v
                .get("chain_broken")
                .and_then(Value::as_bool)
                .ok_or("`chain_broken` missing or not a bool")?,
            must_read,
            pool: items("pool")?,
            drawn: items("drawn")?,
        })
    }

    pub fn to_summary_json(&self) -> String {
        let must_read: Vec<Value> = self
            .must_read
            .iter()
            .map(|(item, tier)| serde_json::json!({"item": item, "tier": tier.label()}))
            .collect();
        serde_json::json!({
            "repo": self.repo,
            "base": self.base,
            "tip": self.tip,
            "seed": self.seed,
            "drawn_at": self.drawn_at,
            "max_activity_id": self.max_activity_id,
            "chain_broken": self.chain_broken,
            "must_read": must_read,
            "pool": self.pool,
            "drawn": self.drawn,
        })
        .to_string()
    }

    /// READ FIRST items in print order, then the draw in rank order: the order `next`
    /// serves them.
    pub fn served_items(&self) -> impl Iterator<Item = &str> {
        self.must_read
            .iter()
            .map(|(i, _)| i.as_str())
            .chain(self.drawn.iter().map(String::as_str))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Upheld,
    Overturned,
}

impl Verdict {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "upheld" => Some(Self::Upheld),
            "overturned" => Some(Self::Overturned),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Upheld => "upheld",
            Self::Overturned => "overturned",
        }
    }
}

/// A `retro-verdict` row that parses. One that does not is `None` and counts as no
/// verdict (R8).
#[derive(Debug, Clone)]
pub struct VerdictRecord {
    pub row_id: i64,
    pub run_id: i64,
    pub item: String,
    pub verdict: Verdict,
}

impl VerdictRecord {
    pub fn parse(row: &Row) -> Option<Self> {
        let run_id = row.target_id?;
        let v: Value = serde_json::from_str(row.summary.as_deref()?).ok()?;
        let item = v.get("item")?.as_str()?.to_owned();
        let verdict = Verdict::parse(v.get("verdict")?.as_str()?)?;
        v.get("by")?.as_str()?;
        match v.get("note")? {
            Value::Null | Value::String(_) => {}
            _ => return None,
        }
        Some(Self {
            row_id: row.id,
            run_id,
            item,
            verdict,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(summary: Option<&str>, target_id: Option<i64>) -> Row {
        Row {
            id: 7,
            action: "retro-verdict".into(),
            task_id: None,
            target_type: Some("retro-verdict".into()),
            target_id,
            summary: summary.map(str::to_owned),
            created_at: "2026-01-01 00:00:00".into(),
        }
    }

    #[test]
    fn tier_order_is_trig_order() {
        assert!(Tier::Parked < Tier::Incident);
        assert!(Tier::Dependency < Tier::Scope);
        assert!(Tier::Open < Tier::Control);
    }

    #[test]
    fn a_verdict_row_needs_every_key_a_run_and_a_known_verdict() {
        let ok = r#"{"item":"c:abc","verdict":"upheld","by":"L","note":null}"#;
        assert!(VerdictRecord::parse(&row(Some(ok), Some(3))).is_some());
        assert!(VerdictRecord::parse(&row(Some(ok), None)).is_none());
        assert!(VerdictRecord::parse(&row(Some("not json"), Some(3))).is_none());
        let bad = r#"{"item":"c:abc","verdict":"maybe","by":"L","note":null}"#;
        assert!(VerdictRecord::parse(&row(Some(bad), Some(3))).is_none());
        let nonote = r#"{"item":"c:abc","verdict":"upheld","by":"L"}"#;
        assert!(VerdictRecord::parse(&row(Some(nonote), Some(3))).is_none());
    }

    #[test]
    fn a_row_with_an_absent_key_is_rejected_and_a_null_is_not() {
        let absent = serde_json::json!({"id": 5});
        Row::from_value(&absent).unwrap_err();
        let full = serde_json::json!({"id":5,"actor":"a","action":"x","task_id":null,
            "target_type":null,"target_id":null,"summary":null,"created_at":"2020-01-01 00:00:00"});
        Row::from_value(&full).unwrap();
    }

    #[test]
    fn every_invisible_character_is_hostile_by_name() {
        for c in [
            '\u{ad}',
            '\u{34f}',
            '\u{61c}',
            '\u{2060}',
            '\u{2065}',
            '\u{206a}',
            '\u{206f}',
            '\u{3164}',
            '\u{fff9}',
            '\u{fffb}',
            '\u{fe00}',
            '\u{fe0f}',
            '\u{e0100}',
            '\u{e01ef}',
        ] {
            assert!(is_hostile(c), "U+{:04X}", u32::from(c));
        }
        // The neighbours just outside each range stay visible.
        for c in [
            '\u{ac}', '\u{ae}', '\u{34e}', '\u{350}', '\u{3165}', '\u{fffc}',
        ] {
            assert!(!is_hostile(c), "U+{:04X}", u32::from(c));
        }
    }

    #[test]
    fn flatten_removes_control_characters() {
        assert_eq!(flatten("a\nb\u{1b}[31mc"), "a b [31mc");
    }
}
