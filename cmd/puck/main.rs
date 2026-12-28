use anyhow::Result;
use clap::{Parser, Subcommand};

mod brain_verdict;
mod canon;
mod config;
mod config_read;
mod config_registry;
mod config_resolver;
mod config_setup;
mod config_stash;
mod escape;
mod floor;
mod gate;
mod home;
mod hook;
mod hook_close;
mod hook_history;
mod hook_reclaim;
mod hook_resume;
mod hook_retired;
mod hook_review;
mod memory_carry;
mod merge;
mod plugin;
mod retro;
mod retro_analysis;
mod retro_brain;
mod retro_git;
mod retro_render;
mod retro_transcript;
mod retro_trig;
mod retro_types;
mod session_agent;
mod skill;
mod status;
mod status_facts;
mod tui;
mod upstream;
mod upstream_scope;

// `version` is the PLUGIN version `cmd/puck/build.rs` reads from
// `plugin-public/.claude-plugin/plugin.json` at compile time and exposes as
// `PUCK_PLUGIN_VERSION`, never the unpublished workspace crate version, so
// `--version` prints exactly `puck <v>` (R28, `#3336`/`#3660`). Plain comments:
// a doc comment here would become the `--help` text.
#[derive(Parser, Debug)]
#[command(
    author,
    version = env!("PUCK_PLUGIN_VERSION"),
    about = "puck — the command-line tool of the puck plugin for Claude Code"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

/// Top-level subcommands. Each imported repo's CLI folds in as one variant
/// here (D16) — never as a separate binary in this workspace.
#[derive(Subcommand, Debug)]
enum Command {
    // #3398
    /// canon — operations over this plugin's own canon corpus.
    Canon {
        #[command(subcommand)]
        action: canon::CanonAction,
    },
    // #3777
    /// skill — operations over this plugin's own skills.
    Skill {
        #[command(subcommand)]
        action: skill::SkillAction,
    },
    // #3946
    /// plugin — checks over this plugin's agent, skill and command
    /// definitions.
    Plugin {
        #[command(subcommand)]
        action: plugin::PluginAction,
    },
    // #3514
    /// merge — land a finished worktree branch on the trunk.
    Merge(merge::MergeArgs),
    // #3336
    /// upstream — CLI-version-drift detection and the docs cache
    /// refresher. `docs --check` reports without writing.
    Upstream(upstream::UpstreamArgs),
    // #3992, #4142, #4589
    /// hook — verbs that exist only to be fired by the harness as hooks.
    /// Every verb exits 0 on every input, except `resume-guard` and
    /// `review-model-guard`: a deny whose stdout write fails exits 2.
    Hook {
        #[command(subcommand)]
        action: hook::HookAction,
    },
    // #4545
    /// retro — draw an autonomous run's retro: a short READ FIRST, a keyed sample,
    /// recorded verdicts.
    Retro(retro::RetroArgs),
    // #4814
    /// config — puck's settings: what is in effect and where it came from.
    Config {
        #[command(subcommand)]
        action: config::ConfigAction,
    },
    // #3902
    /// home — launch `claude` in the primary checkout or a declared home
    /// worktree, and create or delete a home.
    Home(home::HomeArgs),
    // #4548
    /// floor — a repository's floor: `check` reports a missing `CLAUDE.md`, a hook
    /// git would skip and a missing smoke gate, and changes nothing.
    Floor {
        #[command(subcommand)]
        action: floor::FloorAction,
    },
    // #4183
    /// status — the status facts with no model turn: exceptions first, one labelled
    /// line each.
    Status(status::StatusArgs),
}

/// Exit code for an operational failure: the subcommand could not do its
/// job, as opposed to reaching a verdict about its input. It arrives here
/// as an `Err` from `run`, which `main` maps to this constant.
pub(crate) const OPERATIONAL_FAILURE_EXIT_CODE: i32 = 3;

fn main() {
    let cli = Cli::parse();
    if let Err(err) = refuse_newer_repository_formats() {
        eprintln!("Error: restricting libgit2's repository formats: {err}");
        std::process::exit(OPERATIONAL_FAILURE_EXIT_CODE);
    }
    // R-19: after parsing, so clap has already answered `--help` and `--version`.
    // A panic inside the verdict read is caught by the gate; the default hook would still
    // print its message, and R-19's refusal is one line.
    std::panic::set_hook(Box::new(|_| {}));
    let decision = gate::gate(&cli.command, brain_verdict::verdict);
    drop(std::panic::take_hook());
    if let gate::Decision::Refuse { hook, reason } = decision {
        std::process::exit(gate::refuse(hook, reason));
    }
    let exit_code = match run(cli.command) {
        Ok(code) => code,
        Err(err) => {
            // Mirrors Rust's default `Termination` formatting for a
            // `Result<(), E: Debug>` main (`Error: {err:?}` to stderr,
            // then exit) — same shape, but a code distinct from the
            // verdict codes. `{:?}` on `anyhow::Error` renders the full
            // `with_context` chain, so the diagnostic isn't lost.
            eprintln!("Error: {err:?}");
            OPERATIONAL_FAILURE_EXIT_CODE
        }
    };
    std::process::exit(exit_code);
}

/// libgit2 2.0 opens SHA-256 and reftable repositories; 1.9 refused both, and
/// nothing in `puck` was written for either (object ids are hashed and parsed as
/// SHA-1; refs are assumed to be the files backend). With the two extensions
/// disabled, opening a `repositoryformatversion = 1` repository that names
/// either is refused, an explicit `objectformat = sha1` included, which 1.9
/// accepted. Version 0 skips the extension check, as in 1.9.8.
fn refuse_newer_repository_formats() -> Result<(), git2::Error> {
    // SAFETY: `set_extensions` writes a libgit2 global without a lock. This is
    // `main`, before any thread is started and before any repository is opened.
    unsafe { git2::opts::set_extensions(&["!objectformat", "!refstorage"]) }
}

/// Runs the selected subcommand, returning the process exit code. `main`
/// is the sole `std::process::exit` call site (per `rust.md`'s guidance
/// against scattering exits) and the sole place that decides operational
/// vs. verdict codes — this function stays a plain `Result<i32>` and lets
/// `main` do the mapping.
fn run(command: Command) -> Result<i32> {
    match command {
        Command::Canon { action } => canon::run(action),
        Command::Skill { action } => skill::run(action),
        Command::Plugin { action } => plugin::run(action),
        Command::Merge(args) => merge::run(args),
        Command::Upstream(args) => Ok(upstream::run(args)),
        Command::Hook { action } => Ok(hook::run(action)),
        Command::Retro(args) => retro::run(args),
        Command::Config { action } => Ok(config::run(action)),
        Command::Home(args) => Ok(home::run(args)),
        Command::Floor { action } => floor::run(action),
        Command::Status(args) => status::run(&args),
    }
}

// Declared last: source scans in tests/ read a file only up to its first test-only item.
#[cfg(test)]
mod help_text_test;
