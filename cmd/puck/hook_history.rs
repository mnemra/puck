//! `puck hook history-guard` (`#5094`): a `PreToolUse` check on `Edit` and `Write` that
//! refuses an edit adding history to a file Claude loads at runtime.
//!
//! Why it exists: such files state the current rule only. `puck skill check-markers` holds
//! that in this repository's gate; no other repository has one, so the check travels with
//! the plugin and runs as the file is written.
//!
//! ⛔ A HYGIENE CHECK, NOT A SECURITY BOUNDARY, so it fails OPEN: a payload, a file, an
//! exceptions file or a panic it cannot get past lets the edit through with a
//! `systemMessage` saying it was not checked, never silently. Always exits 0, and the
//! registration carries no `onFailure`: a broken blocking hook would stop every edit in
//! every repository.
//!
//! Known holes: an edit made through a shell command (`Bash`, `sed`, a script) is never
//! seen; a hook the harness times out, or a `puck` that cannot start, lets the edit through;
//! it is silent while brain is not set up (R-19 of `docs/specs/2026-11-19-puck-config.md`).
//!
//! What it judges: the markers the resulting file holds that the file on disk did not,
//! counted per marker text (that date, that ref, that phrase), so keeping, moving within
//! one file or rewording around an existing one is no refusal. A move to another file is
//! an addition there. The scanner, the range table and the `skill-markers.toml` parser are
//! `check-markers`' own (`skill.rs`).
//!
//! Where this check ranges wider than the gate, and why:
//! - `.claude/` trees at any depth, not only the repository root's: Claude loads a nested
//!   one, and another repository's layout is not known here.
//! - untracked and not-yet-written files: the gate reads the index, this reads the edit.
//! - files outside any repository: the gate reads one repository.
//! - past a code fence that never closes, lines are read as prose (the gate fails the file
//!   and scans no further), or history could be written under an open fence.
//!
//! It never echoes `skill-markers.toml`: a line number and a fixed reason only. One that
//! resolves outside its repository is not followed. A target over [`TARGET_MAX`] is not
//! checked. A path that is not UTF-8 is not checked, with the notice.

use std::collections::HashMap;
use std::fs;
use std::io::{ErrorKind, Read as _, Write as _};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Component, Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::config_read::{READ_MAX, ReadFailure, read_text_capped};
use crate::escape::escaped;
use crate::skill::{
    Hit, Holds, MARKER_ROOTS, MarkerExclusion, PROJECT_FILES, Shape, in_marker_range,
    names_private_path, parse_marker_exclusions, scan_markers_in, scan_prose,
};

/// A repository's exceptions, at its root: the gate's file, format and meaning.
const EXCLUSIONS: &str = "skill-markers.toml";
/// Markers named in one refusal.
const SHOWN: usize = 10;
/// The largest file checked, before and after the edit: far above any instruction file.
const TARGET_MAX: u64 = 1024 * 1024;
/// Characters of a marker, a path and a notice in output.
const VALUE_CHARS: usize = 80;
const PATH_CHARS: usize = 300;
const NOTICE_CHARS: usize = 400;
/// Repo-relative directories whose copies of runtime trees are not loaded as such.
const NOT_RUNTIME: [&str; 2] = ["docs", "scratch"];

#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    /// Allow, stdout empty.
    Silent,
    /// Deny, with the reason the model reads.
    Refuse(String),
    /// Allow with a `systemMessage`: the check could not run.
    Unchecked(String),
}

/// One occurrence of a marker: the unit that is added, moved or removed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Item {
    shape: Shape,
    value: String,
    line: usize,
    excerpt: String,
}

/// Every occurrence in `text`. The lines past a fence that never closes are read once
/// more, as prose (module doc), so the work stays linear.
fn scan_all(text: &str) -> Vec<Item> {
    let mut hits = scan_markers_in(text);
    let unclosed = hits
        .iter()
        .find(|h| h.shape == Shape::UnclosedFence)
        .map(|h| h.line);
    if let Some(line) = unclosed {
        let tail: Vec<&str> = text.lines().skip(line).collect();
        hits.extend(scan_prose(&tail.join("\n")).into_iter().map(|mut hit| {
            hit.line += line;
            hit
        }));
    }
    hits.into_iter()
        .flat_map(|hit| {
            let Hit {
                line,
                shape,
                excerpt,
                found,
            } = hit;
            // An unclosed fence carries no occurrence, so it yields none.
            found.into_iter().map(move |value| Item {
                shape,
                value,
                line,
                excerpt: excerpt.clone(),
            })
        })
        .collect()
}

/// Whether `text` leaves a code fence open.
fn unclosed_fence(text: &str) -> bool {
    scan_markers_in(text)
        .iter()
        .any(|h| h.shape == Shape::UnclosedFence)
}

/// The occurrences of `after` that `before` does not account for. An occurrence on a line
/// `before` already had is matched first, so the one reported is on a new or changed line.
fn added(before: &str, after: &str) -> Vec<Item> {
    let mut same_line: HashMap<(Shape, String, String), usize> = HashMap::new();
    let mut same_value: HashMap<(Shape, String), usize> = HashMap::new();
    for item in scan_all(before) {
        *same_line
            .entry((item.shape, item.value.clone(), item.excerpt))
            .or_default() += 1;
        *same_value.entry((item.shape, item.value)).or_default() += 1;
    }
    let take = |count: Option<&mut usize>| match count {
        Some(n) if *n > 0 => {
            *n -= 1;
            true
        }
        _ => false,
    };
    let mut changed = Vec::new();
    for item in scan_all(after) {
        let key = (item.shape, item.value.clone(), item.excerpt.clone());
        if take(same_line.get_mut(&key)) {
            take(same_value.get_mut(&(item.shape, item.value)));
        } else {
            changed.push(item);
        }
    }
    changed.retain(|item| !take(same_value.get_mut(&(item.shape, item.value.clone()))));
    changed
}

/// `path` with `.` and `..` removed by name, the way the model spelled it.
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// `path` with every symlink in its existing part followed; the part that does not exist yet
/// is appended as written.
fn resolved(path: &Path) -> PathBuf {
    for base in path.ancestors() {
        if let Ok(real) = fs::canonicalize(base) {
            return match path.strip_prefix(base) {
                Ok(rest) if !rest.as_os_str().is_empty() => lexical(&real.join(rest)),
                _ => real,
            };
        }
    }
    lexical(path)
}

/// The nearest ancestor holding `.git` (a directory, or a linked worktree's file).
fn repo_root(path: &Path) -> Option<&Path> {
    path.ancestors()
        .skip(1)
        .find(|dir| dir.join(".git").symlink_metadata().is_ok())
}

/// Whether `check-markers`' range covers this absolute path, in any repository: the two
/// project files at any depth; `.claude/` trees at any depth; the plugin source trees at
/// their repository's root; nothing under a repository's `docs/` or `scratch/`.
fn in_range(path: &Path) -> bool {
    // Lossy: a non-UTF-8 path in range must reach the notice, not pass as out of range.
    let parts: Vec<_> = path
        .components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect();
    let parts: Vec<&str> = parts.iter().map(AsRef::as_ref).collect();
    let Some(name) = parts.last() else {
        return false;
    };
    if PROJECT_FILES.contains(name) {
        return true;
    }
    if !name.ends_with(".md") {
        return false;
    }
    let root = repo_root(path);
    MARKER_ROOTS.iter().any(|(dir, holds, _)| {
        if *holds == Holds::TheFile {
            return false;
        }
        let dir: Vec<&str> = dir.split('/').collect();
        parts.windows(dir.len()).enumerate().any(|(at, window)| {
            let rest = parts.get(at + dir.len()..).unwrap_or_default();
            if window != dir || rest.is_empty() {
                return false;
            }
            if *holds == Holds::Skills && !in_marker_range(&rest.join("/")) {
                return false;
            }
            let Some(root) = root else {
                return true;
            };
            // Components of the repository root, the leading `/` included.
            let depth = root.components().count();
            let inside = parts.get(depth..at).unwrap_or_default();
            if inside.first().is_some_and(|d| NOT_RUNTIME.contains(d)) {
                return false;
            }
            dir.first() == Some(&".claude") || at <= depth
        })
    })
}

/// The file as it is: empty when it does not exist.
fn current(path: &Path, max: u64) -> Result<String, String> {
    match read_text_capped(path, max) {
        Ok(text) => Ok(text.unwrap_or_default()),
        Err(ReadFailure::Unreadable(cause)) => Err(format!("the file cannot be read ({cause})")),
        Err(ReadFailure::InvalidUtf8 { line }) => Err(format!(
            "the file cannot be read (line {line} is not UTF-8)"
        )),
    }
}

fn text_field<'a>(input: &'a Map<String, Value>, key: &str) -> Result<&'a str, String> {
    input
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("tool_input.{key} is not a string"))
}

/// The file as the call would leave it.
fn resulting(tool: &str, input: &Map<String, Value>, before: &str) -> Result<String, String> {
    if tool == "Write" {
        let content = text_field(input, "content")?;
        if content.len() as u64 > TARGET_MAX {
            return Err(too_large());
        }
        return Ok(content.replace("\r\n", "\n"));
    }
    let old = text_field(input, "old_string")?.replace("\r\n", "\n");
    let new = text_field(input, "new_string")?.replace("\r\n", "\n");
    let all = match input.get("replace_all") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("tool_input.replace_all is not a boolean".to_owned()),
    };
    if old.is_empty() && before.trim().is_empty() {
        return Ok(new);
    }
    if old.is_empty() || !before.contains(&old) {
        return Err("old_string could not be applied to the file as it is".to_owned());
    }
    // Sized before it is built: `replace_all` multiplies.
    let times = if all { before.matches(&old).count() } else { 1 };
    let size = times
        .saturating_mul(new.len())
        .saturating_add(before.len().saturating_sub(times.saturating_mul(old.len())));
    if size as u64 > TARGET_MAX {
        return Err(too_large());
    }
    Ok(before.replacen(&old, &new, times))
}

fn too_large() -> String {
    format!("the resulting file would be larger than {TARGET_MAX} bytes")
}

/// The repository's exceptions for its file at `rel`; none when it has no exceptions file.
/// An error names a line and a fixed reason, never the file's content.
fn exclusions(root: &Path, rel: &str) -> Result<Vec<MarkerExclusion>, String> {
    let file = root.join(EXCLUSIONS);
    let real = match fs::canonicalize(&file) {
        Ok(real) => real,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{EXCLUSIONS} cannot be resolved ({e})")),
    };
    if !real.starts_with(root) {
        return Err(format!("{EXCLUSIONS} resolves outside its repository"));
    }
    let text = current(&real, READ_MAX).map_err(|e| format!("{EXCLUSIONS}: {e}"))?;
    let all = parse_marker_exclusions(&text)
        .map_err(|e| format!("{EXCLUSIONS}:{}: {}", e.line, e.reason))?;
    // An entry with no reason is a violation in the gate, so it excuses nothing here.
    Ok(all
        .into_iter()
        .filter(|e| e.file == rel && !e.reason.trim().is_empty())
        .collect())
}

/// `text` safe to echo: control characters escaped, at most `max` characters.
fn shown(text: &str, max: usize) -> String {
    let safe = escaped(text);
    match safe.char_indices().nth(max) {
        Some((cut, _)) => format!("{}...", safe.get(..cut).unwrap_or_default()),
        None => safe,
    }
}

fn refusal(path: &Path, root: Option<&Path>, items: &[Item], unclosed: bool) -> String {
    let file = shown(&path.display().to_string(), PATH_CHARS);
    let mut text =
        "puck history-guard: refused. This edit adds history to a file Claude loads at runtime."
            .to_owned();
    for item in items.iter().take(SHOWN) {
        text.push_str(&format!(
            "\n{file}:{}: {} `{}`: {}",
            item.line,
            item.shape.rule(),
            shown(&item.value, VALUE_CHARS),
            // Already cut by the scanner.
            escaped(&item.excerpt)
        ));
    }
    if items.len() > SHOWN {
        text.push_str(&format!("\n(+{} more)", items.len() - SHOWN));
    }
    if unclosed {
        text.push_str(
            "\nA code fence in the resulting file never closes, so the lines after it are read \
             as prose.",
        );
    }
    let provenance = if root.is_some_and(|r| r.join("docs/provenance").is_dir()) {
        ", or in this repository's docs/provenance/"
    } else {
        ""
    };
    text.push_str(&format!(
        "\nState the current rule only, and put the reason in the commit message{provenance}. \
         If a match is not history, reword it"
    ));
    match root {
        Some(root) => {
            text.push_str(&format!(
                "; an exception goes in {}.",
                shown(&root.join(EXCLUSIONS).display().to_string(), PATH_CHARS)
            ));
            let rel = path.strip_prefix(root).ok().and_then(Path::to_str);
            if rel.is_some_and(names_private_path) {
                text.push_str(
                    " Where this repository's gate runs `puck skill check-markers`, it refuses \
                     that entry for a path under .claude/ or plugin-private/: reword instead.",
                );
            }
        }
        None => text.push('.'),
    }
    text
}

/// A path the output and the exceptions can name.
fn utf8(path: &Path) -> Result<&str, String> {
    path.to_str()
        .ok_or_else(|| "the path is not UTF-8".to_owned())
}

fn check(tool: &str, input: &Map<String, Value>, cwd: Option<&str>) -> Result<Outcome, String> {
    let file_path = text_field(input, "file_path")?;
    if file_path.is_empty() {
        return Err("tool_input.file_path is empty".to_owned());
    }
    let mut path = PathBuf::from(file_path);
    if path.is_relative() {
        let base = match cwd {
            Some(cwd) => PathBuf::from(cwd),
            None => std::env::current_dir()
                .map_err(|e| format!("a relative path and no working directory ({e})"))?,
        };
        path = base.join(path);
    }
    // Both spellings: a symlink can lead into the range, or out of a tree that is in it.
    let real = resolved(&path);
    if !in_range(&lexical(&path)) && !in_range(&real) {
        return Ok(Outcome::Silent);
    }
    let name = shown(&real.display().to_string(), PATH_CHARS);
    let named = |why: String| format!("{name}: {why}");
    utf8(&real).map_err(named)?;
    let before = current(&real, TARGET_MAX)
        .map_err(named)?
        .replace("\r\n", "\n");
    let after = resulting(tool, input, &before).map_err(named)?;
    let mut items = added(&before, &after);
    if items.is_empty() {
        return Ok(Outcome::Silent);
    }
    let root = repo_root(&real);
    if let Some(root) = root {
        let rel = real
            .strip_prefix(root)
            .map_err(|e| named(e.to_string()))
            .and_then(|rel| utf8(rel).map_err(named))?;
        let excused = exclusions(root, rel).map_err(named)?;
        items.retain(|item| !excused.iter().any(|e| e.shapes.contains(&item.shape)));
    }
    Ok(if items.is_empty() {
        Outcome::Silent
    } else {
        Outcome::Refuse(refusal(&real, root, &items, unclosed_fence(&after)))
    })
}

fn evaluate(stdin: &[u8]) -> Outcome {
    let unchecked = |why: &str| Outcome::Unchecked(why.to_owned());
    let Ok(Value::Object(top)) = serde_json::from_slice::<Value>(stdin) else {
        return unchecked("the hook payload is not a JSON object");
    };
    let Some(tool) = top.get("tool_name").and_then(Value::as_str) else {
        return unchecked("the hook payload has no string tool_name");
    };
    if tool != "Edit" && tool != "Write" {
        return Outcome::Silent;
    }
    let Some(input) = top.get("tool_input").and_then(Value::as_object) else {
        return unchecked("the hook payload has no tool_input object");
    };
    check(tool, input, top.get("cwd").and_then(Value::as_str)).unwrap_or_else(Outcome::Unchecked)
}

/// Runs `body`, turning a panic into the notice (never a silent exit).
fn guarded(body: impl FnOnce() -> Outcome) -> Outcome {
    catch_unwind(AssertUnwindSafe(body))
        .unwrap_or_else(|_| Outcome::Unchecked("the check panicked".to_owned()))
}

fn output(outcome: Outcome) -> Option<Value> {
    match outcome {
        Outcome::Silent => None,
        Outcome::Refuse(reason) => Some(json!({
            "hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "deny",
                "permissionDecisionReason": reason,
            },
        })),
        Outcome::Unchecked(why) => Some(json!({
            "systemMessage": format!(
                "puck history-guard could not check this edit, which goes through unchecked: {}",
                shown(&why, NOTICE_CHARS)
            ),
        })),
    }
}

/// `puck hook history-guard`. Always returns 0.
pub fn history_guard() -> i32 {
    let mut stdin = Vec::new();
    let outcome = match std::io::stdin().lock().read_to_end(&mut stdin) {
        Ok(_) => guarded(|| evaluate(&stdin)),
        Err(e) => Outcome::Unchecked(format!("the hook payload could not be read ({e})")),
    };
    if let Some(value) = output(outcome) {
        // A closed stdout cannot be reported anywhere, and the check fails open.
        drop(writeln!(std::io::stdout(), "{value}"));
    }
    0
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::{Path, PathBuf};

    use serde_json::{Value, json};
    use tempfile::TempDir;

    use super::{Outcome, TARGET_MAX, evaluate, guarded, in_range, output, scan_all, utf8};
    use crate::config_read::READ_MAX;
    use crate::skill::LINES_SCANNED;

    const DATED: &str = "ruled 2031-01-01 here\n";

    /// A repository root (a bare `.git` directory is all `repo_root` reads).
    fn repo() -> (TempDir, PathBuf) {
        let tmp = TempDir::new().unwrap();
        let root = fs::canonicalize(tmp.path()).unwrap().join("repo");
        fs::create_dir_all(root.join(".git")).unwrap();
        (tmp, root)
    }

    fn put(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn call(tool: &str, input: &Value) -> Outcome {
        evaluate(
            json!({"tool_name": tool, "tool_input": input})
                .to_string()
                .as_bytes(),
        )
    }

    fn write(path: &Path, content: &str) -> Outcome {
        call("Write", &json!({"file_path": path, "content": content}))
    }

    fn edit(path: &Path, old: &str, new: &str, all: bool) -> Outcome {
        call(
            "Edit",
            &json!({"file_path": path, "old_string": old, "new_string": new, "replace_all": all}),
        )
    }

    fn reason(outcome: Outcome) -> String {
        let Outcome::Refuse(reason) = outcome else {
            panic!("expected a refusal, got {outcome:?}");
        };
        reason
    }

    fn unchecked(outcome: Outcome) -> String {
        let Outcome::Unchecked(why) = outcome else {
            panic!("expected the unchecked notice, got {outcome:?}");
        };
        why
    }

    #[test]
    fn each_range_root_refuses_and_its_neighbour_does_not() {
        let (_tmp, root) = repo();
        for inside in [
            "CLAUDE.md",
            "CLAUDE.local.md",
            "a/b/CLAUDE.md",
            "docs/CLAUDE.md",
            ".claude/rules/r.md",
            ".claude/rules/deep/r.md",
            ".claude/agents/a.md",
            ".claude/commands/c.md",
            ".claude/skills/s/SKILL.md",
            ".claude/skills/s/references/x.md",
            "sub/.claude/rules/r.md",
            "plugin-public/rules/core/r.md",
            "plugin-public/agents/a.md",
            "plugin-public/commands/c.md",
            "plugin-public/skills/s/SKILL.md",
            "plugin-public/skills/s/references/d/x.md",
            "plugin-private/rules/r.md",
            "plugin-private/agents/a.md",
            "plugin-private/commands/c.md",
            "plugin-private/skills/s/SKILL.md",
        ] {
            let got = write(&root.join(inside), DATED);
            assert!(matches!(got, Outcome::Refuse(_)), "{inside}: {got:?}");
        }
        for outside in [
            "README.md",
            "claude.txt",
            "a/CLAUDE.md.bak",
            ".claude/agent-memory/x/MEMORY.md",
            ".claude/stash/s.md",
            ".claude/notes.md",
            ".claude/rules/r.txt",
            ".claude/skills/s/notes.md",
            ".claude/worktrees/w/docs/d.md",
            "plugin-public/canon/c.md",
            "plugin-public/skills/s/notes.md",
            "plugin-public/hooks/h.md",
            "plugin-publicx/rules/r.md",
            "docs/plugin-public/agents/a.md",
            "docs/.claude/rules/r.md",
            "scratch/.claude/rules/r.md",
            "tests/fixtures/plugin-public/agents/a.md",
            "docs/d.md",
            "scratch/s.md",
            "src/lib.rs",
        ] {
            assert_eq!(
                write(&root.join(outside), DATED),
                Outcome::Silent,
                "{outside}"
            );
        }
    }

    #[test]
    fn a_tree_outside_any_repository_is_in_range_the_same_way() {
        let tmp = TempDir::new().unwrap();
        let home = fs::canonicalize(tmp.path()).unwrap().join("home");
        for inside in [
            ".claude/CLAUDE.md",
            ".claude/rules/r.md",
            ".claude/skills/s/SKILL.md",
        ] {
            let got = write(&home.join(inside), DATED);
            assert!(matches!(got, Outcome::Refuse(_)), "{inside}: {got:?}");
        }
        assert_eq!(
            write(&home.join(".claude/projects/p/memory/m.md"), DATED),
            Outcome::Silent
        );
    }

    #[test]
    fn the_refusal_names_file_line_marker_and_remedy() {
        let (_tmp, root) = repo();
        let file = root.join("CLAUDE.md");
        let got = reason(write(&file, "a\nfiled as #3518 here\n"));
        assert!(
            got.contains(&format!("{}:2: marker-task-ref `#3518`", file.display())),
            "{got}"
        );
        assert!(got.contains("State the current rule only"), "{got}");
        assert!(got.contains("commit message"), "{got}");
        assert!(!got.contains("docs/provenance"), "{got}");
        fs::create_dir_all(root.join("docs/provenance")).unwrap();
        let got = reason(write(&file, DATED));
        assert!(got.contains("docs/provenance/"), "{got}");
    }

    #[test]
    fn pre_existing_history_may_be_kept_moved_and_reworded_around() {
        let (_tmp, root) = repo();
        let file = root.join("CLAUDE.md");
        put(&file, "one\nruled 2031-01-01 here\ntwo\n");
        for (old, new) in [
            ("one", "uno"),
            ("here", "there"),
            (
                "one\nruled 2031-01-01 here\n",
                "ruled 2031-01-01 here\none\n",
            ),
            ("ruled 2031-01-01 here\n", ""),
        ] {
            assert_eq!(
                edit(&file, old, new, false),
                Outcome::Silent,
                "{old} -> {new}"
            );
        }
        assert_eq!(
            write(&file, "two\nruled 2031-01-01 here\n"),
            Outcome::Silent
        );
    }

    #[test]
    fn a_further_marker_is_refused_on_its_own_line() {
        let (_tmp, root) = repo();
        let file = root.join("CLAUDE.md");
        put(&file, "one\nruled 2031-01-01 here\ntwo\n");
        // A different date, and a second copy of the one already there.
        for new in ["2032-02-02", "2031-01-01"] {
            let got = reason(edit(&file, "two", new, false));
            assert!(
                got.contains(&format!(":3: marker-iso-date `{new}`")),
                "{got}"
            );
        }
        // Appended to the line that already holds one.
        let got = reason(edit(&file, "here", "here, see #3518", false));
        assert!(got.contains("marker-task-ref `#3518`"), "{got}");
        assert!(!got.contains("marker-iso-date"), "{got}");
        // Changing the date is adding one.
        let got = reason(edit(&file, "2031-01-01", "2033-03-03", false));
        assert!(got.contains("`2033-03-03`"), "{got}");
    }

    #[test]
    fn the_line_reported_is_the_new_one_not_the_one_already_there() {
        let (_tmp, root) = repo();
        let file = root.join("CLAUDE.md");
        put(&file, "one\nruled 2031-01-01 here\ntwo\n");
        let got = reason(edit(&file, "one", "2031-01-01", false));
        assert!(got.contains("CLAUDE.md:1: marker-iso-date"), "{got}");
        assert!(!got.contains("CLAUDE.md:2:"), "{got}");
    }

    #[test]
    fn punctuation_after_a_phrase_does_not_make_it_new() {
        let (_tmp, root) = repo();
        let file = root.join("CLAUDE.md");
        put(&file, "It used to work.\n");
        assert_eq!(
            edit(&file, "work.", "work, on Linux.", false),
            Outcome::Silent
        );
        reason(edit(&file, "work.", "fail.", false));
    }

    #[test]
    fn the_refusal_says_how_to_answer_a_false_match() {
        let (_tmp, root) = repo();
        let got = reason(write(
            &root.join("CLAUDE.md"),
            "It is used to be read.\nx used to read\n",
        ));
        assert!(
            got.contains("If a match is not history, reword it"),
            "{got}"
        );
        assert!(
            got.contains(&format!("{}", root.join("skill-markers.toml").display())),
            "{got}"
        );
        assert!(!got.contains("reword instead"), "{got}");
        for private in [".claude/rules/r.md", "plugin-private/rules/r.md"] {
            let got = reason(write(&root.join(private), DATED));
            assert!(got.contains("reword instead"), "{private}: {got}");
        }
    }

    #[test]
    fn a_long_list_is_cut_and_counted_and_the_excerpt_is_escaped() {
        let (_tmp, root) = repo();
        let got = reason(write(
            &root.join("CLAUDE.md"),
            &"2031-01-01 \u{1b}[31m\n".repeat(13),
        ));
        assert_eq!(got.matches("marker-iso-date").count(), 10, "{got}");
        assert!(got.contains("(+3 more)"), "{got}");
        assert!(!got.contains('\u{1b}'), "{got}");
        assert!(got.contains("\\u{1b}[31m"), "{got}");
    }

    #[test]
    fn a_linked_worktree_is_a_repository_with_its_own_exceptions() {
        let tmp = TempDir::new().unwrap();
        let lane = fs::canonicalize(tmp.path()).unwrap().join("lane");
        put(&lane.join(".git"), "gitdir: /nonexistent\n");
        exceptions(&lane, "plugin-public/agents/a.md", "marker-iso-date", "why");
        assert_eq!(
            write(&lane.join("plugin-public/agents/a.md"), DATED),
            Outcome::Silent
        );
        reason(write(&lane.join("plugin-public/agents/b.md"), DATED));
        assert_eq!(write(&lane.join("docs/a.md"), DATED), Outcome::Silent);
    }

    #[test]
    fn a_plugin_tree_outside_any_repository_is_in_range() {
        let tmp = TempDir::new().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        reason(write(&base.join("x/plugin-public/agents/a.md"), DATED));
        reason(write(&base.join("plugin-private/skills/s/SKILL.md"), DATED));
    }

    #[test]
    fn replace_all_applies_every_occurrence_and_a_single_edit_only_the_first() {
        let (_tmp, root) = repo();
        let file = root.join("CLAUDE.md");
        put(&file, "X\nX\n");
        let got = reason(edit(&file, "X", "#3518", true));
        assert!(got.contains(":1:") && got.contains(":2:"), "{got}");
        let got = reason(edit(&file, "X", "#3518", false));
        assert!(got.contains(":1:") && !got.contains(":2:"), "{got}");
        // Repeating an existing marker through `replace_all` is adding it.
        put(&file, "#3518\nY\nY\n");
        reason(edit(&file, "Y", "#3518", true));
    }

    #[test]
    fn a_fence_is_judged_on_the_resulting_file() {
        let (_tmp, root) = repo();
        let file = root.join("CLAUDE.md");
        put(&file, "a\n```\nPLACE\n```\n");
        // Inside an existing fence: the fragment alone would look like prose.
        assert_eq!(edit(&file, "PLACE", "2031-01-01", false), Outcome::Silent);
        // Unwrapping a fence turns its content into prose.
        put(&file, "a\n```\n2031-01-01\n```\n");
        reason(write(&file, "a\n2031-01-01\n"));
        // History written under a fence that never closes is still seen.
        put(&file, "a\n");
        let got = reason(write(&file, "a\n```\n2031-01-01\n"));
        assert!(got.contains(":3:"), "{got}");
        // Closing a fence that was open adds nothing.
        put(&file, "```\n2031-01-01\n");
        assert_eq!(write(&file, "```\n2031-01-01\n```\n"), Outcome::Silent);
    }

    #[test]
    fn a_refusal_under_an_unclosed_fence_says_so() {
        let (_tmp, root) = repo();
        let got = reason(write(&root.join("CLAUDE.md"), "```\n2031-01-01\n"));
        assert!(got.contains("never closes"), "{got}");
        let got = reason(write(&root.join("CLAUDE.md"), DATED));
        assert!(!got.contains("never closes"), "{got}");
    }

    #[test]
    fn unclosed_fences_cost_two_passes_however_many_there_are() {
        let lines = 18_000;
        let text = "~~~a\n".repeat(lines);
        LINES_SCANNED.set(0);
        assert!(scan_all(&text).is_empty());
        // The first pass reads the opener's info string; the second reads the rest.
        assert!(LINES_SCANNED.get() <= 2 * lines, "{}", LINES_SCANNED.get());
        assert!(LINES_SCANNED.get() >= lines - 1, "{}", LINES_SCANNED.get());
    }

    #[test]
    fn scan_all_numbers_lines_past_every_unclosed_fence() {
        let items = scan_all("````\n~~~\n#3518\n");
        assert_eq!(items.len(), 1, "{items:?}");
        assert_eq!(items.first().map(|i| i.line), Some(3));
    }

    #[test]
    fn crlf_files_are_compared_on_their_lines() {
        let (_tmp, root) = repo();
        let file = root.join("CLAUDE.md");
        put(&file, "ruled 2031-01-01\r\none\r\ntwo\r\n");
        assert_eq!(edit(&file, "one\ntwo", "uno\ndos", false), Outcome::Silent);
        reason(edit(&file, "one\ntwo", "one\n#3518", false));
    }

    #[test]
    fn an_edit_with_an_empty_old_string_creates_the_file() {
        let (_tmp, root) = repo();
        reason(edit(&root.join("CLAUDE.md"), "", DATED, false));
    }

    fn exceptions(root: &Path, file: &str, shape: &str, why: &str) {
        put(
            &root.join("skill-markers.toml"),
            &format!(
                "[[exclude]]\nfile = \"{file}\"\nshapes = [\"{shape}\"]\nreason = \"{why}\"\n"
            ),
        );
    }

    #[test]
    fn the_repositorys_exceptions_excuse_their_file_and_shape_only() {
        let (_tmp, root) = repo();
        let file = root.join("plugin-public/skills/s/SKILL.md");
        exceptions(
            &root,
            "plugin-public/skills/s/SKILL.md",
            "marker-iso-date",
            "licence",
        );
        assert_eq!(write(&file, DATED), Outcome::Silent);
        let got = reason(write(&file, "2031-01-01 #3518\n"));
        assert!(
            got.contains("marker-task-ref") && !got.contains("marker-iso-date"),
            "{got}"
        );
        reason(write(&root.join("CLAUDE.md"), DATED));
        exceptions(
            &root,
            "plugin-public/skills/s/SKILL.md",
            "marker-iso-date",
            " ",
        );
        reason(write(&file, DATED));
    }

    #[test]
    fn a_private_path_may_be_excepted_and_one_bad_entry_voids_the_file() {
        let (_tmp, root) = repo();
        let file = root.join(".claude/rules/r.md");
        exceptions(&root, ".claude/rules/r.md", "marker-iso-date", "why");
        assert_eq!(write(&file, DATED), Outcome::Silent);
        let good = fs::read_to_string(root.join("skill-markers.toml")).unwrap();
        put(
            &root.join("skill-markers.toml"),
            &format!("{good}[[exclude]]\nfile = 3\n"),
        );
        let why = unchecked(write(&file, DATED));
        assert!(
            why.ends_with("skill-markers.toml:5: an entry's `file` is not a string"),
            "{why}"
        );
    }

    #[test]
    fn a_broken_exceptions_file_is_never_echoed() {
        let (_tmp, root) = repo();
        for (text, at) in [
            (
                "password = hunter2-secret\n",
                "skill-markers.toml:1: not valid TOML",
            ),
            (
                "a = 1\n\"\\u001bhunter2-secret\" = 1\n",
                "an unknown top-level key",
            ),
            (
                "[[exclude]]\n\"\\u001bhunter2-secret\" = 1\n",
                "an entry has an unknown key",
            ),
            (
                "[[exclude]]\nfile = \"hunter2-secret\"\nshapes = [\"\\u001bhunter2-secret\"]\n",
                "an unknown or non-excusable shape",
            ),
        ] {
            put(&root.join("skill-markers.toml"), text);
            let outcome = write(&root.join("CLAUDE.md"), DATED);
            let why = unchecked(outcome);
            assert!(why.contains(at), "{why}");
            assert!(!why.contains("hunter2"), "{why}");
            assert!(!why.contains('\u{1b}'), "{why}");
        }
    }

    #[test]
    fn an_exceptions_file_outside_the_repository_is_not_followed() {
        let (tmp, root) = repo();
        let outside = fs::canonicalize(tmp.path()).unwrap().join("outside.toml");
        put(
            &outside,
            "[[exclude]]\nfile = \"CLAUDE.md\"\nshapes = [\"marker-iso-date\"]\nreason = \"r\"\n",
        );
        symlink(&outside, root.join("skill-markers.toml")).unwrap();
        let why = unchecked(write(&root.join("CLAUDE.md"), DATED));
        assert!(why.contains("outside its repository"), "{why}");
    }

    #[test]
    fn a_file_over_the_cap_is_not_checked() {
        let (_tmp, root) = repo();
        let file = root.join("CLAUDE.md");
        let big = "x".repeat(usize::try_from(TARGET_MAX).unwrap() + 1);
        assert!(unchecked(write(&file, &big)).contains("larger than"));
        put(&file, &big);
        assert!(unchecked(write(&file, DATED)).contains("larger than"));
        put(&file, &"a\n".repeat(1000));
        let why = unchecked(edit(&file, "a", &"y".repeat(2000), true));
        assert!(why.contains("larger than"), "{why}");
        put(&file, "a\n");
        put(
            &root.join("skill-markers.toml"),
            &"#".repeat(usize::try_from(READ_MAX).unwrap() + 1),
        );
        assert!(unchecked(write(&file, DATED)).contains("skill-markers.toml"));
    }

    #[test]
    fn a_non_utf8_path_is_in_range_and_then_reported() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt as _;
        let path = Path::new(OsStr::from_bytes(b"/n\xff/CLAUDE.md"));
        assert!(in_range(path));
        assert!(utf8(path).unwrap_err().contains("not UTF-8"));
    }

    #[test]
    fn a_symlinked_path_is_judged_and_excused_by_what_it_points_at() {
        let (_tmp, root) = repo();
        let target = root.join("CLAUDE.md");
        put(&target, "a\n");
        symlink(&target, root.join("alias.txt")).unwrap();
        let got = reason(write(&root.join("alias.txt"), DATED));
        assert!(got.contains("CLAUDE.md:1:"), "{got}");
        // A linked rules directory: in range by the name it is loaded under.
        fs::create_dir_all(root.join("elsewhere")).unwrap();
        fs::create_dir_all(root.join(".claude")).unwrap();
        symlink(root.join("elsewhere"), root.join(".claude/rules")).unwrap();
        reason(write(&root.join(".claude/rules/new.md"), DATED));
        exceptions(&root, "CLAUDE.md", "marker-iso-date", "why");
        assert_eq!(write(&root.join("alias.txt"), DATED), Outcome::Silent);
    }

    #[test]
    fn a_relative_path_is_read_from_the_payload_cwd() {
        let (_tmp, root) = repo();
        put(&root.join("sub/CLAUDE.md"), DATED);
        let payload = |path: &str, content: &str| {
            json!({"tool_name": "Write", "cwd": root.join("sub"),
                   "tool_input": {"file_path": path, "content": content}})
            .to_string()
        };
        // The file on disk was found: its own history is not new.
        assert_eq!(
            evaluate(payload("./CLAUDE.md", DATED).as_bytes()),
            Outcome::Silent
        );
        reason(evaluate(payload("../CLAUDE.md", DATED).as_bytes()));
    }

    #[test]
    fn another_tool_is_not_its_business() {
        assert_eq!(
            call("Read", &json!({"file_path": "/x/CLAUDE.md"})),
            Outcome::Silent
        );
    }

    #[test]
    fn every_payload_it_cannot_use_is_reported() {
        for bad in [
            "",
            "not json",
            "[1]",
            "{}",
            r#"{"tool_name":"Edit"}"#,
            r#"{"tool_name":"Write","tool_input":{}}"#,
            r#"{"tool_name":"Write","tool_input":{"file_path":""}}"#,
            r#"{"tool_name":"Write","tool_input":{"file_path":"/n/CLAUDE.md"}}"#,
            r#"{"tool_name":"Edit","tool_input":{"file_path":"/n/CLAUDE.md","new_string":"a"}}"#,
            r#"{"tool_name":"Edit","tool_input":{"file_path":"/n/CLAUDE.md","old_string":"","new_string":"a","replace_all":1}}"#,
        ] {
            unchecked(evaluate(bad.as_bytes()));
        }
    }

    #[test]
    fn a_file_or_exceptions_file_it_cannot_use_is_reported_and_allowed() {
        let (_tmp, root) = repo();
        let file = root.join("CLAUDE.md");
        put(&file, "a\n");
        let why = unchecked(edit(&file, "absent", "#3518", false));
        assert!(why.contains("old_string"), "{why}");
        fs::write(&file, [0xff, 0xfe]).unwrap();
        let why = unchecked(write(&file, DATED));
        assert!(why.contains("cannot be read"), "{why}");
        fs::remove_file(&file).unwrap();
        fs::create_dir(&file).unwrap();
        let why = unchecked(write(&file, DATED));
        assert!(why.contains("not a regular file"), "{why}");
        fs::remove_dir(&file).unwrap();
        put(&root.join("skill-markers.toml"), "not toml [");
        let why = unchecked(write(&file, DATED));
        assert!(why.contains("skill-markers.toml"), "{why}");
        // Nothing to excuse: the exceptions file is not consulted.
        assert_eq!(write(&file, "clean\n"), Outcome::Silent);
    }

    #[test]
    fn the_notice_and_the_deny_have_the_harness_shapes() {
        assert_eq!(output(Outcome::Silent), None);
        let note = output(Outcome::Unchecked("why".to_owned())).unwrap();
        assert!(
            note["systemMessage"]
                .as_str()
                .is_some_and(|m| m.contains("unchecked: why")),
            "{note}"
        );
        assert_eq!(note.get("hookSpecificOutput"), None);
        let deny = output(Outcome::Refuse("no".to_owned())).unwrap();
        assert_eq!(deny["hookSpecificOutput"]["permissionDecision"], "deny");
        assert_eq!(deny["hookSpecificOutput"]["permissionDecisionReason"], "no");
    }

    #[test]
    fn a_panic_becomes_the_notice() {
        let why = unchecked(guarded(|| panic!("seeded")));
        assert!(why.contains("panicked"), "{why}");
    }
}
