//! canon — operations over this plugin's own canon corpus (#3398, #3403). A
//! namespace, not a single command wearing a subcommand's clothes: `render`
//! is the first verb (Peter, 2026-08-20: *"we can have a canon cmdline, but
//! i think `puck canon` is probably simpler"*), and more are expected to
//! fold in as siblings without restructuring this module — a future
//! runtime lookup verb over an installed plugin's own canon, in
//! particular, is exactly why `render`'s own resolution below never
//! assumes it is the only reason `canon/` gets read.
//!
//! ⚠ SELF-CONTAINED RESOLUTION. Peter, 2026-08-20: *"self contained as it
//! were"* — `puck canon` resolves the canon corpus from inside the plugin
//! it ships in, never from `$CWD`, an environment variable, or a path
//! compiled in at build time, and never from brain's file root (this repo's
//! standing rule for every plugin-shipped component). The default below is
//! derived from THIS BINARY'S OWN PATH: `bin/<exe>` and `canon/` are
//! siblings under the same plugin root by construction (`just
//! stage-plugin`), so two levels up from the running executable — provided
//! its immediate parent really is a directory named `bin` — is the plugin
//! root, wherever that root happens to be installed. `--decisions`/`--dest`
//! remain explicit overrides for the one caller that legitimately can't use
//! that default: this repo's OWN build pipeline, which runs `render`
//! against the pre-install SOURCE tree, before any installed copy exists to
//! resolve against.
//!
//! ⚠ `--decisions` NOW POINTS AT THE CANON ROOT, NOT JUST `canon/decisions/`
//! (#3403). `canon_decisions_core::collect` widened to walk every tier
//! subdirectory (`decisions/`, `values/`, `principles/`, ...) under
//! whatever root it is given, so the flag's target widened with it. The
//! flag's OWN NAME stayed `--decisions` — narrower than what it now points
//! at — because renaming it is out of this change's scope; see the crate's
//! module doc for the standing recommendation to rename both it and the
//! `Decision` type once a tier-neutral name is picked.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow};
use clap::Subcommand;

/// `puck canon <verb>` actions.
#[derive(Subcommand, Debug)]
pub enum CanonAction {
    // #3398, #3403
    /// Render every canon item's `statement` field — decisions, values and
    /// principles alike — into the generated, always-loaded
    /// rules file. Does no summarizing — copies each `statement` verbatim,
    /// and fails loudly (naming the file) on any item that does not carry
    /// one, or that has not yet been reviewed.
    Render {
        // `--decisions` is stale vocabulary and the default is resolved from the
        // running binary: the module doc covers both.
        /// Canon root directory holding every tier subdirectory
        /// (`decisions/`, `values/`, `principles/`, ...) to render.
        /// Despite the flag's name, this is `canon/` ITSELF, not
        /// `canon/decisions/`. Defaults to this running binary's own installed
        /// canon directory. Override only to point at a pre-install source
        /// tree (this repo's own build pipeline).
        #[arg(long)]
        decisions: Option<PathBuf>,

        /// Path to write the generated rules file to. Defaults to a fixed
        /// filename next to the resolved decisions directory's plugin
        /// root, resolved the same way.
        #[arg(long)]
        dest: Option<PathBuf>,
    },

    // #3716, R16
    /// check-records — resolve every path and anchor an implementation
    /// record names, and fail closed on any malformed record, dangling id,
    /// unresolved path, missing anchor or uncovered clause. The
    /// `just ci` gate (`ci-repo`) runs this against `plugin-public/canon`.
    CheckRecords {
        // R1; follows `check-payload-links`'s `--payload-root`.
        /// Canon root to scan for `*.md` files carrying a `toml
        /// implementation` block. Required — never derived from CWD.
        #[arg(long)]
        canon_root: PathBuf,

        // The branch read is R18's.
        /// Repository root every record's `path`/`step.path` resolves
        /// against, and the checkout whose branch is read. Required.
        #[arg(long)]
        repo_root: PathBuf,

        // R14, P-CheckCoversTheClaim.
        /// The positive-control floor: fewer
        /// records than this refuses (exit 2) rather than passing silently
        /// on a canon root that lost every record.
        #[arg(long)]
        min_records: usize,
    },

    // #3716, R19; the assumed actor is R11's.
    /// session-agent — the SessionStart hook entry point: reads
    /// one payload from stdin and, on a SessionStart event, prints one
    /// bounded notice line saying whether the session's agent is `Puck`, the
    /// session-level actor `check-records` assumes. Always exits 0 — a
    /// notice, never a control.
    SessionAgent,
}

/// Returns the process exit code directly — `CheckRecords` owns 0/1/2
/// itself (R13/R14/R15) rather than propagating an `Err` up to `main`'s
/// blanket operational-failure code, which would collapse a refusal (2)
/// and a finding (1) into the same "something went wrong" bucket.
pub fn run(action: CanonAction) -> Result<i32> {
    match action {
        CanonAction::Render { decisions, dest } => {
            render(decisions, dest)?;
            Ok(0)
        }
        CanonAction::SessionAgent => Ok(crate::session_agent::run()),
        CanonAction::CheckRecords {
            canon_root,
            repo_root,
            min_records,
        } => {
            let outcome = canon_record_check_core::run(&canon_root, &repo_root, min_records);
            print!("{}", outcome.render());
            Ok(outcome.exit_code())
        }
    }
}

fn render(decisions: Option<PathBuf>, dest: Option<PathBuf>) -> Result<()> {
    let decisions = match decisions {
        Some(dir) => dir,
        None => default_decisions_dir()?,
    };
    let dest = match dest {
        Some(path) => path,
        None => default_dest_path()?,
    };

    let parsed = canon_decisions_core::collect(&decisions)
        .with_context(|| format!("rendering canon items from {}", decisions.display()))?;
    let rendered = canon_decisions_core::render(&parsed);
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    std::fs::write(&dest, rendered).with_context(|| format!("writing {}", dest.display()))?;
    println!(
        "canon render: {} canon item(s) rendered to {}",
        parsed.len(),
        dest.display()
    );
    Ok(())
}

/// The installed plugin's own root, derived from where THIS binary is
/// actually running. Fails loudly rather than falling back to `$CWD` or a
/// compiled-in path when the structure doesn't match — see
/// `plugin_root_from_exe` for the check itself, kept as a separate, pure,
/// unit-testable function since `current_exe()` is the one part of this
/// that a test cannot inject.
fn plugin_root() -> Result<PathBuf> {
    let exe = std::env::current_exe().context("resolving this binary's own path")?;
    plugin_root_from_exe(&exe).ok_or_else(|| {
        anyhow!(
            "cannot resolve the installed plugin root from this binary's own path ({}) — its \
             parent directory is not named `bin`, so this does not look like an installed \
             plugin layout. Pass --decisions/--dest explicitly instead of relying on the \
             default (this repo's own build pipeline does exactly that).",
            exe.display()
        )
    })
}

/// Pure path arithmetic: `None` unless `exe_path`'s immediate parent is
/// literally named `bin`, in which case the plugin root is that parent's
/// own parent. Injectable with a synthetic path, so the resolution rule
/// itself is tested without needing a real executable anywhere.
fn plugin_root_from_exe(exe_path: &Path) -> Option<PathBuf> {
    let bin_dir = exe_path.parent()?;
    if bin_dir.file_name()?.to_str()? != "bin" {
        return None;
    }
    Some(bin_dir.parent()?.to_path_buf())
}

/// The canon ROOT (`canon/` itself, holding `decisions/`, `values/`,
/// `principles/`, ...) — despite this function backing the `--decisions`
/// flag, it no longer resolves to `canon/decisions/` alone:
/// `canon_decisions_core::collect` walks every tier subdirectory under
/// whatever it is given (#3403).
fn default_decisions_dir() -> Result<PathBuf> {
    let root = plugin_root()?;
    let dir = root.join("canon");
    if !dir.is_dir() {
        return Err(anyhow!(
            "resolved plugin root {} from this binary's own path, but {} does not exist — is \
             this really an installed plugin, with canon staged alongside its own binary?",
            root.display(),
            dir.display()
        ));
    }
    Ok(dir)
}

fn default_dest_path() -> Result<PathBuf> {
    let root = plugin_root()?;
    Ok(root.join("rules").join("puck-canon-decisions.md"))
}

#[cfg(test)]
mod tests {
    use super::plugin_root_from_exe;
    use std::path::{Path, PathBuf};

    #[test]
    fn resolves_the_root_two_levels_above_a_bin_directory() {
        let exe = Path::new("/opt/deploy/plugin/bin/puck");
        assert_eq!(
            plugin_root_from_exe(exe),
            Some(PathBuf::from("/opt/deploy/plugin"))
        );
    }

    #[test]
    fn refuses_when_the_immediate_parent_is_not_named_bin() {
        // The shape a plain dev build actually has — `cargo build --release`
        // puts the binary in `target/release/`, not `plugin/bin/`.
        let exe = Path::new("/repo/target/release/puck");
        assert_eq!(plugin_root_from_exe(exe), None);
    }

    #[test]
    fn refuses_a_bare_relative_filename_with_no_real_parent() {
        let exe = Path::new("puck");
        assert_eq!(plugin_root_from_exe(exe), None);
    }
}
