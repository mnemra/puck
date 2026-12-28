# Contributing to puck

This file covers building, testing, the repository's layout and how a change reaches `main`. For what puck is, see [README.md](README.md). To report a vulnerability, see [SECURITY.md](SECURITY.md).

One repository holds one Claude Code plugin, which ships the `puck` and `brain` binaries alongside the agents and skills that run on them.

- **`puck`** is the plugin's CLI. Its subcommands include `canon`, `plugin`, `merge` and `hook`.
- **`brain`** is the task tracker's CLI. It is built in its own repository, [prmanahan/brain](https://github.com/prmanahan/brain), and copied into the plugin by `just stage-plugin`. It reads `~/.config/puck/brain.toml`; the plugin's `brain-cli` skill covers it.

## Quick start

```sh
cargo build
./target/debug/puck --help
```

`cargo build` needs the Rust toolchain that `rust-toolchain.toml` pins and a C compiler (for the vendored libgit2 and `ring`); on x86_64 it also needs `lld` (and `clang` on Linux), per `.cargo/config.toml`.

Running the plugin needs more than building it. The guards' `onFailure: "block"` in `plugin-public/hooks/hooks.json` needs Claude Code 2.1.295 or later, and the SessionStart, SessionEnd and Stop hooks in `plugin-public/hooks/` need `python3`. On an older version a guard that fails to run lets the action through.

`puck --help` lists the working subcommands, and `puck <subcommand> --help` the verbs under it. They are the authority, not this file. While `brain` is not set up, most subcommands exit 1 with `brain-not-set-up: <reason>`; `--help`, `status`, `floor check`, `home` and `config show` still run.

## Secret hooks

Run this once per clone:

```sh
just install-hooks
```

It turns on the `pre-commit` and `commit-msg` hooks in `.githooks/`, which refuse a commit that adds a credential from a [closed list of families](SECURITY.md#secret-detection) to a file or the message. There is no entropy scan, `--no-verify` skips them and `puck merge land` does not run them. A `just ci` run that is not `SKIPPED` fails while they are not installed. The only exemption is AWS's documented example key; do not add another.

## Platform

Developed on macOS. Rust is portable and the Docker testbed builds and runs a Linux binary, but plugin staging and the packaging recipes assume a macOS workstation. There is no Windows support.

## The `brain` checkout

The plugin staging step needs a checkout of [prmanahan/brain](https://github.com/prmanahan/brain) with a `dist/` in it. A clone does not come with one: only `just ci` on a clean `main` in brain's primary checkout writes `dist/`, and `just check` does not. The checkout is looked for at `~/work/projects/brain`; set `PUCK_BRAIN_DIR` to the checkout's absolute path to put it elsewhere. A `PUCK_BRAIN_DIR` that is set but empty, relative or not a directory is an error, not a fall back to the default.

Brain's `just ci` also needs inputs a clone does not come with: `DISCLOSURE_TERMS` naming a terms file you supply, `puck` on `PATH`, and brain's git hooks, installed with `just install-hooks`. Without a `dist/`, `just stage-plugin`, `just ci`, `just ci-rust` and `just package` stop, so if you cannot supply those inputs, treat them as maintainer recipes; [Building and testing](#building-and-testing) says what to run instead. `just ci-rust` is among them because some tests in `cmd/puck/tests/floor.rs` and `cmd/puck/tests/retro.rs` run the real `brain`. `just ci-rust-hosted` leaves those tests out. `cargo build --release -p puck` needs no `brain` checkout.

## Layout

| Path | What it is |
|---|---|
| `cmd/puck` | The `puck` binary, one module per subcommand |
| `cmd/check-payload-links`, `cmd/check-scratch-clean` | Build-time check tools the gate runs |
| `libs/` | The library crates behind `puck`'s subcommands (`merge-core`, `upstream-core` and others) |
| `plugin-public/` | The plugin's source: agents, skills, commands, rules, canon, hooks |
| `plugin/` | Build output: the staged plugin, with the `puck` and `brain` binaries. Gitignored |
| `scripts/` | Plugin validation and the gate's helper scripts |
| `docs/` | Specs, harness notes and the risk register |
| `tests/` | Black-box edge tests |
| `docker/` | The Linux build image and the plugin testbed |

**This workspace does not use standard Cargo layout: there is no `src/` directory in any crate.** Binaries are `cmd/<binary>/main.rs`; libraries are `libs/<crate>/<crate_name>.rs`. Each crate's `Cargo.toml` declares the path explicitly. See [CLAUDE.md](CLAUDE.md) for the full rule.

## The plugin build

`just stage-plugin` builds `plugin/`, a single Claude Code plugin named `puck`, from `plugin-public/` plus the two binaries. Agents are definitions in `plugin-public/agents/` (orchestrator, security and code review, backend, frontend, research and others); skills are in `plugin-public/skills/`. Edit `plugin-public/`, never `plugin/`, which the next build replaces.

The `package`, `deploy` and `activate` recipes are the maintainer's own release chain, not an install path: they write under `~/work/releases` and `~/work/deploy` and expect a marketplace named `mnemra` already registered there. `activate` also replaces the `puck-*.md` files in `~/.claude/rules/`.

## Building and testing

`just` is the entry point. The complete gate is:

```sh
just ci          # skip-list check, then ci-full, `puck floor check` and the hook install check
```

`just ci` is the full gate where a `brain` `dist/` exists ([The `brain` checkout](#the-brain-checkout)); run it there before opening a pull request. Everyone else runs `just ci-rust-hosted`, `just ci-repo` and `cargo deny check`, and says in the pull request that `just ci` did not run.

`just ci` first runs `scripts/ci_skip.py`: when every changed path is on `.ci-skip-paths` it prints `SKIPPED` naming the paths and stops; otherwise it prints `RUN` and runs `ci-full`, which chains four recipes, then `puck floor check` and `scripts/check-hooks-installed.sh`:

```sh
just ci-rust       # cargo fmt --check, cargo clippy -- -D warnings, cargo test, cargo deny check
just ci-repo       # repo-state checks: scratch-clean, canon records, the plugin check-* verbs, the secret-hook tests
just ci-plugin     # stages the plugin, then validates it
just verify-smoke  # runs the shipped puck and brain binaries on realistic input
```

Do not treat a green `ci-rust` as "the repo is green"; run `ci`. `ci-full` must never enforce less than any recipe it depends on.

The full gate needs `just`, `uv`, `python3`, `cargo-deny`, `cargo-cyclonedx`, the `claude` CLI, 6 GB of free disk and the `brain` checkout described above.

### What the checks cover

`just ci` also runs the plugin's own validation: frontmatter, agent and skill structure, hook registration, and the `puck floor check` verb that reports a missing `CLAUDE.md`, a hook git would skip, or a gate with no smoke test. Those checks read `plugin-public/`, `docs/` and `scripts/`; the recipes in the [`justfile`](justfile) are the current list.

### What runs on GitHub

**`just ci` is the only full gate, and it only runs if you run it.** The GitHub Actions workflows in `.github/workflows/` run part of it.

`ci.yml` runs five jobs on every pull request to `main` and on every push to it:

- `rust (just ci-rust)` runs `just ci-rust-hosted`: `ci-rust` without the tests that need a real `brain`, which it lists as ignored and counts, and without `cargo deny check`. It runs on Linux, which also ignores the tests that need a case-insensitive filesystem.
- `case-insensitive (macos)` runs `just ci-case-insensitive`: those tests, and one macOS-only test. It fails unless each of them runs and passes.
- `repo (just ci-repo)` runs `just ci-repo`.
- `audit` runs `cargo audit`.
- `deny` runs `cargo deny check`.

None of them runs `ci-plugin`, `verify-smoke`, `puck floor check`, the hook install check or the tests that need a real `brain`.

`codeql.yml` runs CodeQL analysis separately.

## Merging

Changes reach `main` through a pull request. From outside, fork the repository, push your branch to your fork and open a pull request against `main`. CI on it waits for the maintainer's approval, and the maintainer merges it.

The five required checks, `rust (just ci-rust)`, `repo (just ci-repo)`, `case-insensitive (macos)`, `audit` and `deny`, must pass, and the pull request is merged with a rebase merge. Nothing lands on `main` directly, and `main` is never force-pushed. A landed change is undone by a revert pull request.

Work in a worktree, not the main checkout. Squash each delivery before you open the pull request: one delivery, one commit. A rebase merge keeps your commits as they are, so what you push is what `main` gets.

The commit message carries a task number, as `#` followed by the number, and says why. Without a `brain` tracker, use the GitHub issue number the change answers; with no issue, open one. Nothing enforces this on GitHub.

The `#NNNN` numbers already in the docs and code are tasks in the maintainer's private tracker, not GitHub issues. `D16` or "activity 1234" are references of the same kind.

`puck merge land` refuses a repository with a GitHub remote, this one included, so its task-number check does not run here. The maintainer's procedure is [the merge skill's GitHub case](plugin-public/skills/merge/references/case-2-github.md), and the working rules for agents are in [CLAUDE.md](CLAUDE.md).

## Dependency policy

Licenses and advisories are gated by [`deny.toml`](deny.toml) via `cargo-deny`, on an allowlist-only model: any license not named in `allow` is rejected. `.github/dependabot.yml` configures Dependabot to check the Cargo dependencies and the GitHub Actions weekly.

## License

puck is MIT licensed; see [LICENSE](LICENSE). Adapted material keeps its own licence:

- `plugin-public/skills/security/`: CC-BY-SA-4.0 (OWASP) and CC-BY-4.0 (CoSAI CodeGuard).
- `plugin-public/skills/security-ai-llm/`: CC-BY-SA-4.0, Apache-2.0, CC-BY-4.0, and MIT from its upstream.
- `plugin-public/skills/design-quality/`: Apache-2.0.
- Named blocks of the `review-core` and `rust-review` skills, and the confidence scoring in the `Cerberus` and `Warden` agents: Apache-2.0.

[ATTRIBUTION.md](ATTRIBUTION.md) names the sources, including the MIT material adapted from others.

### Importing adapted material

Record it in [ATTRIBUTION.md](ATTRIBUTION.md). Name the upstream, its licence, the paths it lands in, and any NOTICE file that must ship unmodified alongside it. Apache-2.0 material in particular requires its NOTICE, where it has one, to travel with it.
