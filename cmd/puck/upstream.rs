//! `puck upstream` — CLI-only wiring over `upstream_core` (R25): clap,
//! stdin, stdout, exit codes. All domain logic — the changelog reader,
//! version probe, stamp reader, source resolution, set selection, the
//! fetch orchestration, the notice builder and the delta writer — lives
//! in `upstream_core`; this file never parses a changelog, compares
//! versions, resolves a URL's allowlist status, or spawns anything itself
//! (S-HOME-2; reviewed at T12 over the finished file, per the plan's
//! CC-9).
//!
//! # Scope (`#3336` T8, T9, T10, T11)
//!
//! `ack` (T6) is unchanged. T8 added `docs` as clap's fourth variant (R25's
//! own `--help` criterion, D8): R12's sources-file embedding, R13's schema
//! validation, R16's URL allowlist, set-name validation (R11), and — past
//! all of that — `--check`'s real run against the production `ureq`
//! transport (R17), reporting R15's lines. T9 landed the writing run
//! (`--check` absent): the atomic write, the manifest, the git commit and
//! R19's advisory lock (plan CC-6). T10 adds `--index` (R11's other half):
//! fetches a set's own `index` URL and reports which upstream slugs are
//! absent from that set's `docs` list and its `aliases` — like `--check`,
//! it writes nothing. T11 adds R21's docs-health suffix: `drift` and
//! `delta` now also parse the compiled sources list (falling back to
//! `None` on a parse failure, never a crash — F14) and pass it and
//! `state_dir` through to `upstream_core::notice::build` and
//! `upstream_core::delta::run`, which compute the suffix and render it
//! themselves — the same parse-and-wire pattern `docs` already used, so
//! this file still does no health computation of its own.

use std::io::Read as _;
use std::path::PathBuf;

use clap::{Args, Subcommand};
use upstream_core::Version;

use crate::upstream_scope;

/// `puck upstream` — the folded-in verb group. One noun for the whole
/// feature (F15), never `puck hook`'s namespace: three of its four verbs
/// are run by hand from a shell, not fired as hooks.
#[derive(Args, Debug)]
pub struct UpstreamArgs {
    #[command(subcommand)]
    action: UpstreamAction,
}

#[derive(Subcommand, Debug)]
enum UpstreamAction {
    // R1, F14
    /// drift — the SessionStart hook entry point: reads one payload from
    /// stdin, and on a SessionStart event prints one bounded notice line
    /// naming why the session should run `delta`, `ack`, or neither.
    /// Always exits 0 — a notice, never a control.
    Drift(DriftArgs),
    // R7, R6
    /// delta — write the verbatim changelog range to a file under the
    /// state directory and print a bounded index of it. Never
    /// fetches.
    Delta(DeltaCliArgs),
    /// ack — record a version as reviewed. This clears the session-start
    /// notice for that version and everything below it; it records that
    /// a version was acknowledged, nothing about what was read. It also
    /// records which repository it ran in; review belongs to the puck source repository,
    /// and `drift` there flags an ack made anywhere else.
    Ack(AckCliArgs),
    // Ported; R11-R16 and R19.
    /// docs — the Anthropic docs cache refresher. `--check`
    /// validates, fetches through the real `ureq`
    /// transport, and reports without writing. A writing run
    /// (`--check` absent) validates the same way, then writes: the atomic
    /// body write, the manifest, the git commit and an advisory lock.
    /// `--index <set>` is a third mode, also writing nothing: it fetches
    /// the named set's own `index` URL and reports upstream slugs the
    /// set's `docs`/`aliases` don't track.
    Docs(DocsCliArgs),
}

/// R-19's class of each action, matched with no wildcard arm so a new action does not
/// compile until it is classed (`crate::gate`). `drift` is the registered hook; the other
/// three are commands a person runs.
pub(crate) fn gate_class(args: &UpstreamArgs) -> crate::gate::Class {
    match args.action {
        UpstreamAction::Drift(_) => crate::gate::Class::RefusedHook,
        UpstreamAction::Delta(_) | UpstreamAction::Ack(_) | UpstreamAction::Docs(_) => {
            crate::gate::Class::RefusedCommand
        }
    }
}

#[derive(Args, Debug)]
struct DriftArgs {
    // The state directory default is F10's, here and on the other verbs.
    /// Where the stamp and the fallback changelog cache live. Defaults
    /// to `~/.claude/puck/upstream`.
    #[arg(long)]
    state_dir: Option<PathBuf>,
    /// The harness changelog. Defaults to `~/.claude/cache/changelog.md`.
    #[arg(long)]
    changelog: Option<PathBuf>,
    // R2; `Command::new` does the lookup. `CLAUDE.md`: PATH is untrustworthy, so
    // the executable is a named, overridable option, never assumed.
    /// The `claude` executable to probe for the live version. Defaults
    /// to `claude`, resolved on `PATH`.
    #[arg(long, default_value = "claude")]
    claude_bin: PathBuf,
}

#[derive(Args, Debug)]
struct DeltaCliArgs {
    // R7
    /// Defaults to the stamp's `reviewed_version`. Required when no
    /// readable stamp exists.
    #[arg(long, value_parser = parse_version)]
    from: Option<Version>,
    // R2, R7
    /// Defaults to the live version. Given explicitly, the live
    /// version is never consulted.
    #[arg(long, value_parser = parse_version)]
    to: Option<Version>,
    /// Where the stamp, the delta files and the fallback changelog cache
    /// live. Defaults to `~/.claude/puck/upstream`.
    #[arg(long)]
    state_dir: Option<PathBuf>,
    /// The harness changelog. Defaults to `~/.claude/cache/changelog.md`.
    #[arg(long)]
    changelog: Option<PathBuf>,
    /// The `claude` executable to probe for the live version when `--to`
    /// is absent. Defaults to `claude`, resolved on `PATH`.
    #[arg(long, default_value = "claude")]
    claude_bin: PathBuf,
}

#[derive(Args, Debug)]
struct AckCliArgs {
    // R9
    /// The version to record as reviewed — a MAJOR.MINOR.PATCH triple.
    /// Taken as plain text, not through clap's typed parsing: an
    /// unparseable value is this verb's own `version-unparseable`,
    /// reported the same way every other refusal here is, rather than a
    /// generic clap usage error.
    version: String,
    /// Accept a version below the one currently recorded. Without this,
    /// a lower version is refused (`rewind-required`) so a typo can't
    /// silently move the reviewed baseline backwards.
    #[arg(long)]
    rewind: bool,
    /// What the reviewer did with the findings, e.g. "filed two
    /// tasks" — stored verbatim, at most 200 bytes. This records that a
    /// version was acknowledged; it is not a record of what was read.
    #[arg(long)]
    note: Option<String>,
    /// Where the stamp and the delta files live. Defaults to
    /// `~/.claude/puck/upstream`.
    #[arg(long)]
    state_dir: Option<PathBuf>,
    /// The `claude` executable to probe for the live version, which
    /// bounds how high a version this verb will accept. Defaults to
    /// `claude`, resolved on `PATH`.
    #[arg(long, default_value = "claude")]
    claude_bin: PathBuf,
}

#[derive(Args, Debug)]
struct DocsCliArgs {
    // R11, S-DOCS-2
    /// Which declared sets to act on; empty means every declared set.
    /// Validated against the sources file's own set names before
    /// `--check`/`--sources` are even consulted. Ignored when
    /// `--index` is given — `--index` names its own, single set.
    sets: Vec<String>,
    // R11
    /// Fetch and report, but write nothing.
    #[arg(long)]
    check: bool,
    // R11, R16
    /// Diffs the named set's upstream `index` against its own `docs` list
    /// and `aliases`, printing what is published but untracked. A
    /// set with no `index` declared is exit 2, `no-index`. Fetches
    /// exactly one URL (the `index` itself, checked against the URL allowlist
    /// before the fetch) and writes nothing — `--check`/positional sets/`--sources`
    /// are not consulted when this is given.
    #[arg(long, value_name = "SET")]
    index: Option<String>,
    // R12
    /// A sources file to use instead of the compiled default — accepted
    /// only together with `--check`: a runtime list can never
    /// drive a writing run.
    #[arg(long)]
    sources: Option<PathBuf>,
    /// Where the docs cache and its lock live. Defaults to
    /// `~/.claude/puck/upstream`.
    #[arg(long)]
    state_dir: Option<PathBuf>,
}

/// A `--from`/`--to` value must be exactly a `MAJOR.MINOR.PATCH` triple —
/// clap surfaces a rejection here as its own usage error (exit 2).
fn parse_version(s: &str) -> Result<Version, String> {
    Version::parse_exact(s).ok_or_else(|| format!("'{s}' is not a MAJOR.MINOR.PATCH version"))
}

/// Runs the selected `upstream` action, returning the process exit code.
pub fn run(args: UpstreamArgs) -> i32 {
    match args.action {
        UpstreamAction::Drift(drift_args) => drift(&drift_args),
        UpstreamAction::Delta(delta_args) => delta(&delta_args),
        UpstreamAction::Ack(ack_args) => ack(&ack_args),
        UpstreamAction::Docs(docs_args) => docs(&docs_args),
    }
}

/// R12: the compiled default sources list, embedded at compile time from
/// the sibling file. `--sources` overrides this for a `--check` run only
/// — see [`docs`].
const COMPILED_SOURCES_TOML: &str = include_str!("upstream-sources.toml");

/// R11/R12/R13/R15/R16: resolves the sources text (the compiled default,
/// or a `--sources` fixture given together with `--check`), parses it —
/// `upstream_core::sources::parse` applies every R13 schema rule and the
/// R16 URL allowlist internally and returns nothing that has not already
/// passed both, so there is no separate allowlist call to remember here —
/// then validates the requested set names against it. All of this runs
/// before any fetch is even conceivable: a `SourcesFile` cannot exist
/// without having cleared R13/R16 (revision 5, Gap B), and set-name
/// validation runs on that value, not on anything a `Fetcher` has touched.
///
/// Past validation, `--index` (`#3336` T10) diffs one set's own `index`
/// against its `docs`/`aliases` — see [`docs_index`] — and returns without
/// consulting `--check`, the positional set list or `--sources`. Otherwise
/// `--check` runs the read-only orchestration (`upstream_core::docs::run`)
/// against the production `ureq` transport and reports its `Outcome`
/// (R15's exit 0/1 judgment); a writing run (`--check` absent, `#3336` T9)
/// runs `upstream_core::docs::run_writing` instead — the atomic write, the
/// manifest, R20's provenance line, the docs cache's own git repository,
/// the commit-every-run rule and R19's advisory lock.
fn docs(args: &DocsCliArgs) -> i32 {
    if args.sources.is_some() && !args.check {
        let err = upstream_core::sources::SourcesError::RequiresCheck;
        eprintln!("{}", err.stderr_line());
        return err.exit_code();
    }

    let sources_text: std::borrow::Cow<'_, str> = match &args.sources {
        Some(path) => match std::fs::read_to_string(path) {
            Ok(text) => std::borrow::Cow::Owned(text),
            Err(err) => {
                eprintln!("upstream-sources.toml at {}: {err}", path.display());
                return 2;
            }
        },
        None => std::borrow::Cow::Borrowed(COMPILED_SOURCES_TOML),
    };

    let parsed = match upstream_core::sources::parse(&sources_text) {
        Ok(parsed) => parsed,
        Err(err) => {
            eprintln!("{}", err.stderr_line());
            return err.exit_code();
        }
    };

    if let Some(set_name) = &args.index {
        return docs_index(&parsed, set_name);
    }

    if let Err(unknown) = upstream_core::docs::validate_selection(&parsed, &args.sets) {
        eprintln!("{}", unknown.message());
        return 2;
    }

    let state_dir = args.state_dir.clone().unwrap_or_else(default_state_dir);
    let fetcher: std::sync::Arc<dyn upstream_core::fetch::Fetcher> =
        std::sync::Arc::new(upstream_core::fetch::UreqFetcher::new());
    let inputs = upstream_core::docs::Inputs {
        sources: &parsed,
        selected: &args.sets,
        fetcher,
        clock: &upstream_core::fetch::SystemClock,
        state_dir: &state_dir,
        check: args.check,
    };

    if args.check {
        let outcome = upstream_core::docs::run(&inputs);
        print!("{}", outcome.stdout);
        return i32::from(outcome.any_failed);
    }

    // R28 (`#3336`/`#3660`): the plugin version `cmd/puck/build.rs` reads
    // at compile time — never the frozen, unpublished workspace crate
    // version.
    let binary_version = env!("PUCK_PLUGIN_VERSION");
    match upstream_core::docs::run_writing(&inputs, binary_version) {
        Ok(outcome) => {
            print!("{}", outcome.stdout);
            i32::from(outcome.any_failed)
        }
        Err(err) => {
            eprintln!("{}", err.stderr_line());
            err.exit_code()
        }
    }
}

/// `#3336` T10, R11's `--index` half: resolves `set_name` to a set known
/// to carry an `index` URL (`upstream_core::docs::resolve_indexed_set`) —
/// which reports an unknown name (the same message
/// `validate_selection`'s own caller prints) and `no-index` (R11,
/// S-DOCS-4) as its own distinct outcomes — before a `Fetcher` is ever
/// constructed (R26: S-DOCS-4 is kind `t` for exactly this reason). No
/// separate `validate_selection` call here: `resolve_indexed_set` checks
/// existence and index-presence together now, so a second, earlier check
/// would only duplicate the first without changing what either could
/// report (see that function's own doc for the review finding that
/// caught the version of this code where the two checks disagreed and
/// weren't actually redundant). Past that, fetches through the production
/// `ureq` transport and prints `upstream_core::docs::run_index`'s report.
fn docs_index(parsed: &upstream_core::sources::SourcesFile, set_name: &str) -> i32 {
    let indexed = match upstream_core::docs::resolve_indexed_set(parsed, set_name) {
        Ok(indexed) => indexed,
        Err(err) => {
            eprintln!("{}", err.stderr_line());
            return err.exit_code();
        }
    };

    let fetcher: std::sync::Arc<dyn upstream_core::fetch::Fetcher> =
        std::sync::Arc::new(upstream_core::fetch::UreqFetcher::new());
    let inputs = upstream_core::docs::IndexInputs {
        indexed,
        fetcher,
        clock: &upstream_core::fetch::SystemClock,
    };

    match upstream_core::docs::run_index(inputs) {
        Ok(outcome) => {
            print!("{}", outcome.stdout);
            0
        }
        Err(err) => {
            eprintln!("{}", err.stderr_line());
            err.exit_code()
        }
    }
}

/// R1: installs the exit-zero panic hook first, then reads stdin. Every
/// path through this function returns `0` — that is R1's whole
/// guarantee, enforced by this function's return type (it never produces
/// an `Err` for `main` to map to `OPERATIONAL_FAILURE_EXIT_CODE`) rather
/// than by convention.
fn drift(args: &DriftArgs) -> i32 {
    upstream_core::install_exit_zero_panic_hook("puck upstream drift");

    let mut payload = String::new();
    if std::io::stdin().read_to_string(&mut payload).is_err() {
        return 0;
    }
    if !is_session_start(&payload) {
        return 0;
    }

    // #3994: registered by the plugin so the binary resolves, so this verb
    // decides whether the session is in puck-plugin. Elsewhere is silent;
    // an inability to decide is NOT (see `upstream_scope`).
    // #4132: only the main checkout speaks; a lane gets a pointer line. A lane
    // check that errors still speaks as the main checkout, plus its own line.
    let mut detection_failure = None;
    match decide_scope(&payload) {
        upstream_scope::Scope::InPuckPlugin => {}
        upstream_scope::Scope::InLane(lane) => {
            println!("{}", lane_notice(&lane));
            return 0;
        }
        upstream_scope::Scope::LaneUndetectable(why) => {
            detection_failure = Some(lane_undetectable_line(&why));
        }
        upstream_scope::Scope::Elsewhere => return 0,
        upstream_scope::Scope::Undecidable(why) => {
            println!("{}", undecidable_notice(&why));
            return 0;
        }
    }
    // In scope: a panic from here on must be HEARD, not just exit 0 on
    // stderr (the hook installed above) — replace it with one that prints
    // the visible notice. Still exits 0 (R1).
    std::panic::set_hook(Box::new(|info| {
        eprintln!("puck upstream drift: {info}");
        println!("{}", visible_notice(CRASH_LINE));
        std::process::exit(0);
    }));

    let state_dir = args.state_dir.clone().unwrap_or_else(default_state_dir);
    let changelog_path = args
        .changelog
        .clone()
        .unwrap_or_else(default_changelog_path);
    let fallback_path = state_dir.join("docs/claude-code/CHANGELOG.md");
    let stamp_path = state_dir.join("reviewed.json");
    // R21 (`#3336` T11): a parse failure of the compiled default is a
    // build/deploy defect, never a reason for this hook to jam or crash
    // (F14) — `notice::build` treats `None` as "no health suffix".
    let sources = upstream_core::sources::parse(COMPILED_SOURCES_TOML).ok();

    let inputs = upstream_core::notice::Inputs {
        stamp_path: &stamp_path,
        harness_changelog_path: &changelog_path,
        fallback_changelog_path: &fallback_path,
        claude_bin: &args.claude_bin,
        probe_timeout: upstream_core::version_probe::probe_timeout(),
        state_dir: &state_dir,
        sources: sources.as_ref(),
    };
    let notice = upstream_core::notice::build(&inputs);
    let rendered = notice.render_json();
    let rendered = if rendered.trim().is_empty() {
        visible_notice(CRASH_LINE)
    } else {
        rendered
    };
    match detection_failure {
        Some(line) => println!("{}", prefix_notice(&rendered, &line)),
        None => println!("{rendered}"),
    }
    0
}

/// Prepends `line` to both channels of an already-rendered notice, adding
/// `systemMessage` where the reason omits it, so the failure line is seen even
/// on an `up-to-date` notice. Falls back to the line alone if `rendered` is
/// not the object `render_json` produces.
fn prefix_notice(rendered: &str, line: &str) -> String {
    let Ok(serde_json::Value::Object(mut top)) = serde_json::from_str(rendered) else {
        return visible_notice(line);
    };
    let join = |existing: Option<&serde_json::Value>| match existing.and_then(|v| v.as_str()) {
        Some(text) => format!("{line} {text}"),
        None => line.to_string(),
    };
    let message = join(top.get("systemMessage"));
    top.insert("systemMessage".to_string(), message.into());
    if let Some(serde_json::Value::Object(specific)) = top.get_mut("hookSpecificOutput") {
        let context = join(specific.get("additionalContext"));
        specific.insert("additionalContext".to_string(), context.into());
    }
    serde_json::Value::Object(top).to_string()
}

/// The one line a lane gets in place of the drift notice (#4132).
fn lane_notice(lane: &str) -> String {
    visible_notice(&format!(
        "puck upstream drift: this is the lane worktree '{lane}'; the Claude Code upstream-changelog review belongs to the main checkout's session."
    ))
}

fn lane_undetectable_line(why: &str) -> String {
    format!(
        "puck upstream drift could not tell whether this is the main checkout or a lane ({why}), so it is reporting as the main checkout."
    )
}

/// R7: resolves the same default paths `drift` does, calls into
/// `upstream_core::delta::run`, and maps its `Result` onto stdout (the
/// bounded index, on success) or stderr plus the matching exit code (on
/// failure) — the `<reason-id>: <message>` shape `merge-core` already
/// establishes, reused via `DeltaError::stderr_line`.
fn delta(args: &DeltaCliArgs) -> i32 {
    let state_dir = args.state_dir.clone().unwrap_or_else(default_state_dir);
    let changelog_path = args
        .changelog
        .clone()
        .unwrap_or_else(default_changelog_path);
    let fallback_path = state_dir.join("docs/claude-code/CHANGELOG.md");
    let stamp_path = state_dir.join("reviewed.json");
    let delta_dir = state_dir.join("delta");
    // R21 (`#3336` T11): see `drift`'s own comment on this same call.
    let sources = upstream_core::sources::parse(COMPILED_SOURCES_TOML).ok();

    let inputs = upstream_core::delta::Inputs {
        delta_dir: &delta_dir,
        stamp_path: &stamp_path,
        harness_changelog_path: &changelog_path,
        fallback_changelog_path: &fallback_path,
        claude_bin: &args.claude_bin,
        probe_timeout: upstream_core::version_probe::probe_timeout(),
        from: args.from,
        to: args.to,
        state_dir: &state_dir,
        sources: sources.as_ref(),
    };

    match upstream_core::delta::run(&inputs) {
        Ok(outcome) => {
            print!("{}", outcome.stdout);
            0
        }
        Err(err) => {
            eprintln!("{}", err.stderr_line());
            err.exit_code()
        }
    }
}

/// R9: resolves the same `state_dir`-relative paths `delta` does, reads
/// the two environment values R9's stamp fields need (`CARGO_PKG_NAME`
/// plus `PUCK_PLUGIN_VERSION` for `binary_version` — R9's `puck --version`
/// verbatim, matching clap's own `<name> <version>` rendering and R28's
/// plugin-version requirement, never the frozen workspace crate version;
/// `CLAUDE_CODE_SESSION_ID` for `session_id`), calls into
/// `upstream_core::ack::run`, and maps its `Result` onto stdout/stderr
/// plus the matching exit code, the same shape `delta` uses.
fn ack(args: &AckCliArgs) -> i32 {
    let state_dir = args.state_dir.clone().unwrap_or_else(default_state_dir);
    let stamp_path = state_dir.join("reviewed.json");
    let delta_dir = state_dir.join("delta");
    let session_id = std::env::var("CLAUDE_CODE_SESSION_ID").ok();
    // R28 (`#3336`/`#3660`): the plugin version, never the frozen
    // workspace crate version.
    let binary_version = format!("{} {}", env!("CARGO_PKG_NAME"), env!("PUCK_PLUGIN_VERSION"));

    // A3 (#3971): record where this ack ran. Never refuses — the stamp
    // records and `drift` in puck-plugin surfaces; a refusal is Peter's call.
    let (acked_from, origin_warning) = upstream_scope::ack_origin(std::env::current_dir());
    if let Some(warning) = origin_warning {
        eprintln!("{warning}");
    }

    let inputs = upstream_core::ack::Inputs {
        stamp_path: &stamp_path,
        delta_dir: &delta_dir,
        claude_bin: &args.claude_bin,
        probe_timeout: upstream_core::version_probe::probe_timeout(),
        version: &args.version,
        rewind: args.rewind,
        note: args.note.as_deref(),
        session_id: session_id.as_deref(),
        binary_version: &binary_version,
        acked_from,
    };

    match upstream_core::ack::run(&inputs) {
        Ok(outcome) => {
            if let Some(moved) = &outcome.moved_unreadable_stamp {
                eprintln!("stamp unreadable, moved aside to {}", moved.display());
            }
            match outcome.previous_version {
                Some(previous) => println!(
                    "acknowledged {} (previous {previous})",
                    outcome.reviewed_version
                ),
                None => println!("acknowledged {}", outcome.reviewed_version),
            }
            0
        }
        Err(err) => {
            eprintln!("{}", err.stderr_line());
            err.exit_code()
        }
    }
}

/// The session's working directory: the payload's `cwd` when it is a
/// string, else this process's own (a hook runs in the session's cwd).
fn decide_scope(payload: &str) -> upstream_scope::Scope {
    let from_payload = serde_json::from_str::<serde_json::Value>(payload)
        .ok()
        .and_then(|v| {
            v.get("cwd")
                .and_then(serde_json::Value::as_str)
                .map(PathBuf::from)
        });
    match from_payload.map_or_else(std::env::current_dir, Ok) {
        Ok(cwd) => upstream_scope::decide(&cwd),
        Err(err) => upstream_scope::Scope::Undecidable(format!("no usable cwd: {err}")),
    }
}

/// A SessionStart notice in the same envelope as R3's, for the case where
/// the check could not tell whether it belongs in this repository.
fn undecidable_notice(why: &str) -> String {
    visible_notice(&format!(
        "puck upstream drift could not decide whether this repository is the puck source repository ({why}), so the Claude Code upstream-changelog check is blind this session."
    ))
}

/// The notice for a crash or empty output once the scope is `InPuckPlugin`:
/// the check would otherwise be blind with nothing saying so (#3994).
const CRASH_LINE: &str =
    "puck upstream drift crashed; the Claude Code upstream-changelog check is blind this session.";

fn visible_notice(line: &str) -> String {
    serde_json::json!({
        "systemMessage": line,
        "hookSpecificOutput": {"hookEventName": "SessionStart", "additionalContext": line},
    })
    .to_string()
}

/// R1: emit nothing and exit 0 unless the payload parses as a JSON
/// object whose `hook_event_name` is exactly `"SessionStart"` — covers
/// "not JSON", `{}`, another event, and (via `serde_json::from_str`
/// failing on invalid input) a read error alike.
fn is_session_start(payload: &str) -> bool {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(payload) else {
        return false;
    };
    let Some(object) = value.as_object() else {
        return false;
    };
    matches!(
        object
            .get("hook_event_name")
            .and_then(serde_json::Value::as_str),
        Some("SessionStart")
    )
}

/// F10: `~/.claude/puck/upstream/`, resolved through `$HOME`.
///
/// `$HOME` unset or empty resolves to a path that can never exist on
/// disk. Reading the stamp under it then fails `NotFound`, which the
/// stamp reader already treats as "no stamp yet" — so an unset `$HOME`
/// collapses into R4 rule 3 (`baseline-missing`) rather than needing a
/// reason §6.5's closed vocabulary does not name.
fn default_state_dir() -> PathBuf {
    home_dir().join(".claude/puck/upstream")
}

/// F10 / §6.1: `~/.claude/cache/changelog.md`, resolved through `$HOME`.
fn default_changelog_path() -> PathBuf {
    home_dir().join(".claude/cache/changelog.md")
}

fn home_dir() -> PathBuf {
    match std::env::var("HOME") {
        Ok(home) if !home.is_empty() => PathBuf::from(home),
        _ => PathBuf::from("/nonexistent-puck-upstream-home-unset"),
    }
}

#[cfg(test)]
mod tests {
    use super::{is_session_start, prefix_notice};

    /// #4132: the lane-detection failure line rides on the real notice in both
    /// channels, and reaches the user even when the reason omits `systemMessage`.
    #[test]
    fn prefix_notice_puts_the_failure_line_first_in_both_channels() {
        let both = r#"{"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":"drift"},"systemMessage":"drift"}"#;
        let v: serde_json::Value = serde_json::from_str(&prefix_notice(both, "FAILED")).unwrap();
        assert_eq!(v["systemMessage"], "FAILED drift");
        assert_eq!(v["hookSpecificOutput"]["additionalContext"], "FAILED drift");

        let context_only = r#"{"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":"drift"}}"#;
        let v: serde_json::Value =
            serde_json::from_str(&prefix_notice(context_only, "FAILED")).unwrap();
        assert_eq!(v["systemMessage"], "FAILED");
        assert_eq!(v["hookSpecificOutput"]["additionalContext"], "FAILED drift");
    }

    #[test]
    fn prefix_notice_on_unparseable_input_still_speaks_the_failure_line() {
        let v: serde_json::Value =
            serde_json::from_str(&prefix_notice("not json", "FAILED")).unwrap();
        assert_eq!(v["systemMessage"], "FAILED");
    }

    /// R1, S-HOOK-1/2/3: "not JSON", `{}`, and another event all read as
    /// not-SessionStart.
    #[test]
    fn is_session_start_rejects_non_session_start_payloads() {
        assert!(!is_session_start("not json at all"));
        assert!(!is_session_start("{}"));
        assert!(!is_session_start(r#"{"hook_event_name":"Stop"}"#));
    }

    /// R1: a SessionStart payload is recognised regardless of what other
    /// fields it carries (S-HOOK-4's `cwd` is irrelevant to this check).
    #[test]
    fn is_session_start_accepts_session_start_payloads() {
        assert!(is_session_start(r#"{"hook_event_name":"SessionStart"}"#));
        assert!(is_session_start(
            r#"{"hook_event_name":"SessionStart","cwd":"/nonexistent/nope"}"#
        ));
    }

    /// R1: a JSON value that parses but isn't an object (an array, a bare
    /// string) is not a SessionStart payload either.
    #[test]
    fn is_session_start_rejects_non_object_json() {
        assert!(!is_session_start("[]"));
        assert!(!is_session_start(r#""SessionStart""#));
        assert!(!is_session_start("42"));
    }
}
