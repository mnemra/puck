# Justfile for puck — the consolidated home for Puck's harness tooling.
# Run `just --list` to see available recipes.

# Default recipe — show help
default:
    @just --list

# ─── The complete gate ──────────────────────────────────────────────────────
# `ci` is what a developer or agent runs before pushing; GitHub's CI runs only
# part of it. It must never enforce strictly less than any other recipe here —
# that gap is the class of defect this justfile exists to prevent (a short
# memorable recipe going green while a longer chain catches something it
# didn't).
#
# A new check chain gets its own `ci-<lang>` recipe in `ci-full`'s dependency
# list — never fold one in only at the CI-config layer, where a local run can't
# see it.
# `verify-smoke` is listed AFTER `ci-plugin` on purpose (#4548, D-9): it spawns the
# shipped `plugin/bin` binaries, which `ci-plugin` stages, and it takes no
# `stage-plugin` dependency itself. `puck floor check` is the repository-floor line
# and sits in this body, since `puck floor check` reads the gate from the recipe that
# holds it (docs/specs/2026-11-03-repo-floor.md, "The smoke read").
# #4574: `ci` is the entry point and asks scripts/ci_skip.py first. SKIPPED (exit 0)
# prints its line and stops; RUN (exit 1, or any failure of the check) falls through to
# `ci-full`, today's whole gate, unchanged. just runs dependencies BEFORE a body, so the
# check cannot sit in front of a dependency list: the list lives in `ci-full`, which
# `ci` calls and `puck floor check` follows through this body's `just ci-full` call.
# The floor line stays here, after `ci-full`, so a gate that skipped never claims it ran.
# scripts/check-hooks-installed.sh follows it: the gate runs the secret-hook suites with
# --no-install-check, so this is the one check that they are installed (`just install-hooks`)
# at exactly this repository's `.githooks`. `FLOOR secret-scan HELD` is unaffected: that
# probe is not built, and the hooks do not feed it.
ci:
    #!/usr/bin/env bash
    set -euo pipefail
    if python3 scripts/ci_skip.py; then
        exit 0
    fi
    just ci-full
    ./plugin/bin/puck floor check
    sh scripts/check-hooks-installed.sh
    echo "just ci: gates green; secret-scan HELD"

# Today's whole gate (what `ci` was before #4574). Run it directly to bypass the skip
# check. It must never enforce less than any recipe it chains.
ci-full: ci-preflight ci-rust ci-repo ci-plugin verify-smoke

# ─── Disk preflight (#3976) ──────────────────────────────────────────────────
# Fails FIRST, before any build step, when the volume holding the cargo target
# dir has less than `min_free_gb` free — "N GB free, need M GB" — so a full disk
# says what it is instead of surfacing as an unrelated test failure (the
# 2026-10-14 incident: ENOSPC under 4-5 concurrent agent builds). Also a PRIOR
# dependency of each build chain below, so running one alone is covered too;
# `just` runs a recipe once per invocation however many depend on it. Fails
# CLOSED on a measurement error (exit 2). The threshold's measured basis is in
# scripts/disk_preflight.py; scripts/test-disk-preflight.py seeds a low reading
# and pins this wiring. ⛔ THE THRESHOLD IS A LITERAL ON THE RECIPE LINE, NOT A
# `just` VARIABLE: a variable can be overridden from the command line
# (`just min_free_gb=1e-9 ci` skipped the check — measured), and a full disk
# should block, with no escape hatch. The test pins the literal. 6 GB is
# per-build and point-in-time — see the docstring for what that does not cover.
# EVERY recipe whose body runs cargo or docker takes this as a prior
# dependency; scripts/test-disk-preflight.py reconciles that against the
# justfile itself (opt-out polarity: an unlisted new recipe fails the gate).
ci-preflight:
    python3 scripts/disk_preflight.py --repo-root . --min-free-gb 6

# ─── Rust chain ──────────────────────────────────────────────────────────────
# Do not treat a green `ci-rust` as "the repo is green" — run `ci`. Kept as
# its own recipe so it composes cleanly as more language chains join `ci`.
ci-rust: ci-preflight (_ci-rust "full")

# For a runner with no brain checkout: `ci-rust`'s own lines, less `cargo deny check`
# (the CI `deny` job runs it) and the tests that need a real `brain`.
# The GitHub `rust` job's recipe. Weaker than `ci-rust`, and `ci` never reaches it.
ci-rust-hosted: ci-preflight (_ci-rust "hosted")

# The shared lines. `form` comes only from the two recipes above, as a literal.
_ci-rust $form: ci-preflight
    #!/usr/bin/env bash
    set -euo pipefail
    # How many tests `hosted` must see ignored for want of a real `brain`. A test that joins
    # or leaves that set changes this number in the same change.
    case "$form" in
        full) features="" ;;
        hosted) features="--features puck/no-real-brain"; declared=171 ;;
        *) echo "_ci-rust: unknown form '$form'" >&2; exit 2 ;;
    esac
    # R-20 (#4814, T8): the gate's result does not depend on whether the runner's brain is
    # set up. The fixture HOME is a directory this recipe makes and removes on every exit,
    # a failing line included; it holds a DS-2 (`.config/puck/brain.toml`) whose
    # `[database].path` names an empty regular file there. HOME is set to it on the line of
    # each command that spawns the built `puck` and nowhere else, so `cargo build` keeps the
    # runner's HOME. scripts/test-ci-plugin-deps.py pins this shape.
    fixture=$(mktemp -d)
    trap 'rm -rf "$fixture"' EXIT
    mkdir -p "$fixture/.config/puck"
    : > "$fixture/brain.db"
    printf '[database]\npath = "%s/brain.db"\n' "$fixture" > "$fixture/.config/puck/brain.toml"
    # `cargo test` runs under the fixture HOME, so cargo and rustup are pointed back at the
    # runner's own homes (`.cargo` and `.rustup` under the runner's HOME when unset), and the
    # dist-`brain` fixtures read the runner's home from PUCK_RUNNER_HOME. The fixture holds no
    # git configuration: a test that spawns `git` sets the identity it needs itself. The two
    # BRAIN_ variables a runner may export are unset for it (brain reads them ahead of DS-2).
    cargo_home="${CARGO_HOME:-$HOME/.cargo}"
    rustup_home="${RUSTUP_HOME:-$HOME/.rustup}"
    runner_home="$HOME"
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    env -u BRAIN_DB_PATH -u BRAIN_DOCS_ROOT HOME="$fixture" CARGO_HOME="$cargo_home" RUSTUP_HOME="$rustup_home" PUCK_RUNNER_HOME="$runner_home" cargo test --workspace $features 2>&1 | tee "$fixture/test.log"
    if [ "$form" = full ]; then
        cargo deny check
    else
        ignored=$(awk '/ \.\.\. ignored, needs a real brain$/ { n++ } END { print n+0 }' "$fixture/test.log")
        echo "NOT RUN: $ignored tests that need a real brain, which is built from its own repository and a hosted runner has no checkout of. Each is listed above as ignored."
        echo "NOT RUN: cargo deny check (the CI deny job runs it)."
        if [ "$ignored" != "$declared" ]; then
            echo "ci-rust-hosted: $ignored tests ignored for want of a real brain, declared $declared" >&2
            exit 1
        fi
    fi

# The case-variant tests Linux ignores, run where the filesystem folds case, and the
# one macOS-only test no other CI job compiles: the CI job `case-insensitive (macos)`
# calls this. Not in `ci`, because `ci-rust` on macOS already runs them all. It fails
# unless every listed name reports `ok`, so a renamed test cannot drop out; unless the
# functions carrying the Linux ignore marker are the same set as `names`, so a new or
# swapped one cannot go unrun; and on any Linux ignore worded differently.
ci-case-insensitive: ci-preflight
    #!/usr/bin/env bash
    set -euo pipefail
    names=(
        refs::tests::case_variant_of_trunk_is_branch_not_found_never_branch_is_trunk
        refs::tests::enumeration_reports_the_canonical_name_not_the_requested_one
        s_trunk_2_only_branch_is_main_case_variant_is_trunk_missing
        case_variant_delete_branch_main_should_refuse_branch_not_found
        case_variant_land_main_should_refuse_branch_not_found
        case_variant_delete_branch_checked_out_in_primary_should_refuse_branch_not_found
        case_variant_feat_with_worktree_should_refuse_branch_not_found_leaving_worktree_registered
    )
    # `cfg(target_os = "macos")`, so it has no ignore marker and is not in `names`.
    macos_only=r31_an_unremovable_temporary_file_is_written_and_exit_4
    # The `fn` under each marker. An attribute is joined up to its `)]` and compared
    # without whitespace, so one that rustfmt wrapped is still read.
    marked=$(find cmd libs -name '*.rs' -exec awk '
        FNR == 1 { marker = 0 }
        /^[[:space:]]*#\[cfg_attr\(/ {
            attr = $0
            while (attr !~ /\)\][[:space:]]*$/ && (getline line) > 0) attr = attr line
            gsub(/[[:space:]]/, "", attr)
            sub(/,\)\]$/, ")]", attr)
            if (index(attr, "cfg_attr(target_os=\"linux\",ignore")) {
                if (attr == "#[cfg_attr(target_os=\"linux\",ignore=\"needsacase-insensitivefilesystem\")]") marker = 1
                else print "OTHER-REASON:" FILENAME
            }
            next
        }
        marker && /^[[:space:]]*(#\[|\/\/)/ { next }
        marker {
            if (match($0, /fn [A-Za-z0-9_]+/)) print substr($0, RSTART + 3, RLENGTH - 3)
            else print "NO-FN:" FILENAME
            marker = 0
        }
    ' {} + | LC_ALL=C sort)
    listed=$(printf '%s\n' "${names[@]}" | sed 's/.*:://' | LC_ALL=C sort -u)
    if grep -E '^(OTHER-REASON|NO-FN):' <<<"$marked" >&2; then
        echo "ci-case-insensitive: a Linux-conditional ignore above is not the case-insensitive marker on a test" >&2
        exit 1
    fi
    if [ "${#names[@]}" -lt 7 ] || [ "$(wc -l <<<"$listed")" -ne "${#names[@]}" ] || [ "$marked" != "$listed" ]; then
        echo "ci-case-insensitive: the marked tests and the listed ones differ (at least 7, each listed once)" >&2
        diff <(echo "$marked") <(echo "$listed") >&2 || true
        exit 1
    fi
    # An empty HOME, so no git configuration of the runner's applies.
    fixture=$(mktemp -d)
    trap 'rm -rf "$fixture"' EXIT
    cargo_home="${CARGO_HOME:-$HOME/.cargo}"
    rustup_home="${RUSTUP_HOME:-$HOME/.rustup}"
    run() { # target arguments..., `--`, test names...
        local target=()
        while [ "$1" != -- ]; do target+=("$1"); shift; done
        shift
        env HOME="$fixture" CARGO_HOME="$cargo_home" RUSTUP_HOME="$rustup_home" \
            cargo test "${target[@]}" -- --color never --exact "$@" 2>&1 | tee -a "$fixture/test.log"
    }
    run -p merge-core --lib -- "${names[@]}"
    run -p puck --test merge_acceptance -- "${names[@]}"
    run -p puck --test memory_carry -- "$macos_only"
    ran=0
    required=("${names[@]}" "$macos_only")
    for name in "${required[@]}"; do
        if grep -qxF "test $name ... ok" "$fixture/test.log"; then
            ran=$((ran + 1))
        else
            echo "ci-case-insensitive: did not run and pass: $name" >&2
        fi
    done
    echo "ci-case-insensitive: $ran of ${#required[@]} ran and passed"
    [ "$ran" -eq "${#required[@]}" ]

# `check` is the historical name for the Rust chain above, and MUST keep
# resolving as a recipe — it is not a convenience alias. A dispatch envelope
# may name the scope "check", and spawning that scope runs `just check`. That
# caller lives outside this repository and a rename here does not update it, so
# renaming this away breaks dispatches silently. Delegates to `ci-rust` rather
# than duplicating the commands, so the two cannot drift.
check: ci-rust

# ─── Repo-hygiene chain ──────────────────────────────────────────────────────
# Checks about THIS REPOSITORY'S git state — not the Rust build (`ci-rust`,
# above) and not the staged plugin payload (`ci-plugin`, below). Kept OUT of
# `ci-plugin`: a pure-git predicate has no use for a staged `plugin/` tree and
# gets its own chain member instead, so it stays cheap to run alone and does
# not pay `stage-plugin`'s build cost. ⛔ UNTIL #3291 LANDED, `ci-plugin`
# genuinely COULD NOT execute at all in a fresh worktree — every step there
# read the gitignored `plugin/`, which existed only after `just stage-plugin`
# had run in that tree, and this comment used to say so as the reason this
# check lived here instead. `ci-plugin` now depends on `stage-plugin` itself
# (see that recipe, below) and can run standalone in a fresh worktree; this
# check stays split out anyway, on the narrower "no use for it, stays cheap"
# reason above. `source_path_check.py` is a repo-hygiene check that DOES live
# in `ci-plugin` — it reads the git index the same way this one does, but sits
# next to the plugin-specific checks because its subject matter (build-output
# paths written as if they were source) is about the plugin, not the branch.
#   1. `cmd/check-scratch-clean` (#3379) — fails when the branch checked out
#      here is `main` and `git ls-files` reports any tracked file under
#      `scratch/`. `D-ScratchFileHandling` rules `scratch/` a per-session temp
#      directory that a worktree branch may legitimately commit interim files
#      into before they are promoted or removed; `main` must carry none. See
#      the crate's own module doc for the mechanism and why branch state,
#      never assumed, is what the predicate reads.
#   2. `puck canon check-records` (#3716, R16) — resolves every path and
#      anchor an implementation record names under `plugin-public/canon`,
#      and fails closed on a malformed record, a dangling id, an unresolved
#      path, a missing anchor, an unpreloaded skill, or an uncovered clause.
#      `--min-records 1` is the positive control: a canon root that lost
#      every record refuses (exit 2) rather than passing on an empty range.
#   3. `puck skill check-limits` (#3777) — fails any skill over the 5,000
#      est-token post-compaction cap or 500 lines, and any >100-line
#      reference file without a contents heading, unless `skill-limits.toml`
#      excuses it with a reason. The exclusions reconcile both ways (a gone
#      path or a no-longer-exceeded limit fails), and zero SKILL.md found is
#      an error, not a pass.
#   4. `puck skill check-markers` (#3784, #4219) — fails history written into
#      markdown an agent loads (ISO date, `#NNN` task ref, `Measured 20NN`,
#      `Ruled by`, `Origin:`, `Validated:`, history phrases) in CLAUDE.md,
#      SKILL.md and references/** under .claude/skills and both plugin skill
#      roots, every *.md under both trees' rules, agents and commands and the
#      .claude ones, and nested CLAUDE.md files. A tracked markdown directory
#      under .claude/ or a plugin tree that is on neither MARKER_ROOTS nor
#      OUT_OF_RANGE (cmd/puck/skill.rs) fails; `skill-markers.toml` excuses
#      shapes in one file and cannot excuse a directory. A FLOOR: prose
#      provenance is not caught. A stale exclusion, or a required root that is
#      absent or empty, fails. plugin-private/ and .claude/skills may be absent
#      only when plugin-private/ is (the public copy).
#   5. `puck plugin check-frontmatter` (#3946; replaces
#      `scripts/check-frontmatter.py`) — every agent, skill and command in both
#      source trees opens and closes a `---` fence, holds only `key: value`
#      lines, and carries a non-empty `name` and `description`. Takes no
#      exclusions. `--min-agents/--min-skills/--min-commands 1` are the
#      positive-control floors: zero in range is exit 2, never a pass, except
#      that an absent `plugin-private/agents/` and that root's agent floor are
#      waived (#4769); an existing one keeps every requirement.
#   6. `puck plugin check-skeleton` (#3946) — an agent's top-level blocks follow
#      `agent-design`'s seven-name skeleton in order; `command-scope` where
#      `Bash` is held (an absent `tools:` is every tool), `memory` where
#      `memory:` is declared, extras only before `push-back-when`. The launched
#      session actor is exempt: exactly one agent whose file stem AND `name:`
#      are `SESSION_AGENT_STEM` (`Puck`); with none or several the exemption
#      fails.
#   7. `puck plugin check-roster` (#3946) — every agent has a row in
#      `team/ROSTER.md` (the roster index, where present), and every
#      `puck:<name>` / `subagent_type` string in the source trees and the index
#      resolves to a definition. Where `plugin-private/` and the index are both
#      absent (a public copy), only the strings are checked and the ok line says
#      the rows were not.
#   8. `puck plugin check-preload` (#3946) — no agent's `skills:` lists a skill
#      declaring `agent-preload: never`. `--expect-refusing canon-review` is the
#      call-site floor, and the set of skills carrying the key must EQUAL the
#      `--expect-refusing` set, so losing the key and gaining one both fail.
#      Reads no exclusions.
#   9. `puck plugin check-collisions` (#4230) — no command shares an invoked name
#      with a skill across both source trees (a command shadows the skill, whose
#      body then never loads). Names compared: command file stem and `name:`;
#      skill directory and `name:`. Reads no exclusions; prints the population
#      (`N command(s), M skill(s), 0 collision(s)`), and the floors apply.
#  10. `puck plugin check-readonly-agents` (#4529) — the mail reader stays
#      read-only: `plugin-public/agents/Sift.md` exists with `tools:` EXACTLY the
#      four Gmail read tools and keys within {name, description, model, color,
#      tools}; no other agent names a Gmail connector tool; no agent but the
#      launched actor omits `tools:` (an absent list grants everything). Keyed on
#      the permitted names, reads no exclusions, and reads agents through R11's
#      layers 1 and 2 (`canon_record_check_core::agent_block`), exiting 2 on any
#      agent they refuse, so it does not depend on `check-records`. Cannot pin
#      `advisor` (every subagent holds it): prose.
#      The check covers `tools:` in `plugin-public/agents/*.md` and
#      `plugin-private/agents/*.md` only. It does not stop `general-purpose` or
#      other built-ins, a `--agents` definition, a user or project agent, or a
#      dispatched `puck:Puck` from reading mail. It proves a property of the
#      definition tree, not that only Sift reads mail. For every verb, two
#      absences are allowed: `plugin-private/` itself with its floors (a public
#      copy), and `plugin-private/agents/` with its agent floor (#4769; an
#      existing one keeps every requirement). A file, a dangling link or an
#      empty directory there is exit 2.
#  11. The secret-hook suites: `.githooks/test-pre-commit.sh` and
#      `.githooks/test-commit-msg.sh` with `--no-install-check`, and
#      `scripts/test-hook-edge.py`, then `scripts/test-check-hooks-installed.py`
#      (the install check `ci` runs). All work in scratch repositories only, so
#      they pass on a clone where the hooks are not installed. The first also
#      fails when SECURITY.md's list of covered families differs from
#      `.githooks/secret-patterns.sh`.
#   `check-roster` alone reads `plugin-checks.toml`: one
#   `[[exclude]]` per rule and file, with a reason; empty/stale/duplicate/
#   gone-path entries fail. Only roster-no-entry and roster-dangling-dispatch
#   are excusable; every skeleton rule and preload-refused are absolute.
ci-repo: ci-preflight
    #!/usr/bin/env bash
    set -euo pipefail
    # R-20 (#4814, T8): the gate's result does not depend on whether the runner's brain is
    # set up. The fixture HOME is a directory this recipe makes and removes on every exit,
    # a failing line included; it holds a DS-2 (`.config/puck/brain.toml`) whose
    # `[database].path` names an empty regular file there. HOME is set to it on the line of
    # each command that spawns the built `puck` and nowhere else, so `cargo build` keeps the
    # runner's HOME. scripts/test-ci-plugin-deps.py pins this shape.
    fixture=$(mktemp -d)
    trap 'rm -rf "$fixture"' EXIT
    mkdir -p "$fixture/.config/puck"
    : > "$fixture/brain.db"
    printf '[database]\npath = "%s/brain.db"\n' "$fixture" > "$fixture/.config/puck/brain.toml"
    cargo build --release -p check-scratch-clean
    ./target/release/check-scratch-clean --repo-root .
    cargo build --release -p puck
    HOME="$fixture" ./target/release/puck canon check-records --canon-root plugin-public/canon --repo-root . --min-records 1
    HOME="$fixture" ./target/release/puck skill check-limits --repo-root . --min-skills-per-root 1
    HOME="$fixture" ./target/release/puck skill check-markers --repo-root . --min-skills-per-root 1
    HOME="$fixture" ./target/release/puck plugin check-frontmatter --repo-root . --min-agents 1 --min-skills 1 --min-commands 1
    HOME="$fixture" ./target/release/puck plugin check-skeleton --repo-root . --min-agents 1 --min-skills 1 --min-commands 1
    HOME="$fixture" ./target/release/puck plugin check-roster --repo-root . --min-agents 1 --min-skills 1 --min-commands 1
    HOME="$fixture" ./target/release/puck plugin check-preload --repo-root . --min-agents 1 --min-skills 1 --min-commands 1 --expect-refusing canon-review
    HOME="$fixture" ./target/release/puck plugin check-collisions --repo-root . --min-agents 1 --min-skills 1 --min-commands 1
    HOME="$fixture" ./target/release/puck plugin check-readonly-agents --repo-root . --min-agents 1 --min-skills 1 --min-commands 1
    sh .githooks/test-pre-commit.sh --no-install-check
    sh .githooks/test-commit-msg.sh --no-install-check
    python3 scripts/test-hook-edge.py
    python3 scripts/test-check-hooks-installed.py

# ─── Plugin manifest + component validation ─────────────────────────────────
# Adopted on the 2026-08-11 absorb (#3203). This repo had NO
# plugin validation at all before it, so its agents and skills shipped
# unchecked; the absorb roughly doubled the component count, which is what
# makes adding it now rather than later worth the line.
#
# ⛔ DEPENDS ON `stage-plugin` (#3291) — every check below reads `plugin/`,
# and a stale or absent staged tree used to make this recipe check the wrong
# thing rather than fail: (1) edit a source SKILL.md, don't restage, and
# every check here happily validated the OLD staged copy — a false GREEN over
# an unchecked change, the shape #3291 was opened for; (3) land a change that
# rewrites a hook or its tests, and the MAIN checkout's stale `plugin/` made
# `test-stash.py`/`test-task-load.py` run the OLD code against the NEW
# expectations — a false RED on a good merge. Making `ci-plugin` stage first
# removes the ordering dependency structurally: nobody has to remember to
# restage before running this, because it always happens. Costs a rebuild on
# every run (measured ~2m cold, seconds warm with cargo's cache) — accepted,
# because the alternative is a check that can silently range over the wrong
# tree. `validate` below carries the same dependency for the
# same reason: they are "what ci-plugin runs, split out" and inherited the
# same staleness exposure standalone.
# ⚠ NOT ALSO GIVEN A STANDALONE MTIME/FRESHNESS ASSERTION (#3291's option
# (c)): once staging is unconditional here, `plugin/` is rebuilt from
# scratch on every invocation, so it postdates source by construction and a
# staleness check could never fire. `stage-plugin`'s own `set -euo pipefail`
# plus `stage_from_index.py`'s existing refusals already make a BROKEN stage
# fail the whole recipe loudly, which is what option (c) was for.
#
# Checks, because they cover different failure classes:
#   1. `scripts/validate-plugin.sh` — wraps TWO `claude plugin validate --strict`
#      calls: the repo-root MARKETPLACE manifest (`.claude-plugin/marketplace.json`)
#      and the staged PLUGIN manifest (`plugin/.claude-plugin/plugin.json`). It
#      carries NO exceptions: every warning and error from either call fails it
#      loud. A masking carve-out was deliberately removed from it; the reason is
#      in the script's header. ⛔ The marketplace half is #3701 (2026-09-27): a
#      `plugins[].source` field missing from `.claude-plugin/marketplace.json`
#      is well-formed JSON but schema-invalid, and it passed `just ci-plugin`
#      clean before this — `claude plugin validate plugin --strict` never reads
#      marketplace.json. ⚠ Nothing validated THIS FILE directly before this
#      change: `just activate` validates a DERIVED copy (the deploy-root
#      pointer under `~/work/deploy`, whose `source` field `deploy` always
#      rewrites via `deploy_prune.py`'s `write_pointer` — verified 2026-09-28,
#      Warden review) and WITHOUT `--strict` (`claude plugin validate "$target"`
#      in the `activate` recipe below carries no `--strict` flag). So a bad
#      `source` was caught nowhere at all, and other schema errors in this
#      file were caught only at `activate`, and only if they rose to an ERROR
#      — a warning was never surfaced there either. Seeded-violation positive
#      control (missing `source`, restored after): run by hand once.
#   2. (moved) frontmatter validity is `puck plugin check-frontmatter`, run by
#      `ci-repo` (#3946), and no longer reads the staged `plugin/`. RANGE:
#      staging takes its file list from the git index and each file's content
#      from the working tree; these verbs read the source trees on disk, so
#      what they check is a SUPERSET of what ships (an untracked or ignored
#      file is checked too). The guards for that gap are
#      `check_untracked_plugin_sources.py` (item 11) and `package`'s
#      clean-tree refusal; no `stage-plugin` prerequisite is needed. The
#      number stays so the cross-references below keep resolving. The measured
#      boundary that justified a frontmatter check at all (#3701, CC 2.1.283,
#      one mutation per case on a skill, an agent and a command, via
#      `claude plugin validate --strict`): a missing opening fence, malformed
#      YAML and a missing `description` are caught by `validate --strict`; a
#      missing `name` is NOT caught on any of the three, and an unclosed fence
#      is a hard error on a SKILL.md but only the generic "no frontmatter
#      block" warning on the agent and command measured. Not a claim about
#      every file or about the validator's internals.
#   3. `scripts/check-brain-cli-skill.py` (#3321) — every file of the brain-cli
#      skill (SKILL.md + references/, read fail-closed since #3784) documents a CLI surface that ships in a DIFFERENT binary (`plugin/bin/brain`)
#      and drifts from it with no error: task groups (#3319) landed as a whole
#      new top-level subcommand and nothing noticed until Peter caught it by
#      hand. This diffs the skill's fenced examples against the freshly-staged
#      binary's own `--help`, in both directions — a flag the skill claims that
#      the binary doesn't have, AND a top-level subcommand the binary has that
#      the skill neither documents nor lists as a stated omission.
#   4. `scripts/test-deploy-prune.py` (#3322, split #3538) — hermetic tests
#      for `scripts/deploy_prune.py`'s pointer-write (used by `deploy`) and
#      retention/reclaim (used by the separate `deploy-prune` recipe) logic.
#      No `claude` CLI, no ~/.claude config, a throwaway tempdir stands in
#      for ~/work/deploy — safe to run here.
#   5. `scripts/test-activate-verify.py` (#3322) — hermetic tests for
#      `activate`'s guard and postcheck logic (scripts/activate_verify.py).
#      Every function under test takes an injectable path parameter, so this
#      runs against throwaway JSON fixtures rather than real
#      ~/.claude/plugins/*.json — no `claude` CLI, no live marketplace.
#      The sandbox end-to-end test for `activate`
#      (scripts/test-activate-sandbox.py) is deliberately NOT wired in
#      below: it registers a real, disposable marketplace with the live
#      `claude` CLI, which no other member of this recipe does.
#   6. `scripts/test-marketplace-source.py` (#3322) — hermetic tests for the
#      shared `source`-field validator both #4 and #5's modules route
#      through. MEASURED (independent review): gutting BOTH its limbs (the
#      `..` string check and the post-resolve containment check) left every
#      other suite here fully green, because the fixtures used elsewhere
#      let the two limbs mask each other AND let a downstream
#      existence-only check mask a gutted resolve_source entirely. This
#      file pins each limb independently, including the symlink-escape case
#      no other test anywhere exercised.
#   7. `scripts/test-stage-from-index.py` (#3366) — hermetic tests for
#      `stage-plugin`'s copy step (scripts/stage_from_index.py). Seeds a
#      throwaway `git init` repo with the two untracked classes measured in
#      the shipped 0.6.0 zip and asserts they do NOT reach the staged tree.
#      A clean-tree run proves nothing about that claim; only a seeded
#      violation does.
#   8. `scripts/source_path_check.py` (#3365) — fails the gate when a
#      TRACKED document names a SOURCE path as a build-output path
#      (`plugin/skills/...`, `plugin/agents/...`). `plugin/` is gitignored
#      and `rm -rf`'d by `stage-plugin`, so a reader following such a path
#      edits a file the next build destroys with no error. `plugin/bin` is
#      permitted — the marketplace contributes it to PATH, so a document
#      describing RUNTIME correctly names it.
#   9. `scripts/test-source-path-check.py` (#3365) — hermetic tests for #8,
#      seeding a violation in a scanned file, in an EXCLUDED file, and a
#      permitted `plugin/bin` reference. A gate that scanned nothing would
#      pass the allow-half trivially, so the exclusion wiring is pinned too.
#  10. `cmd/check-payload-links` (#3450, #3451) — fails when a skill or agent
#      IN THE STAGED PAYLOAD (`plugin/`) references a file the payload does
#      not have. A file present in
#      SOURCE but absent from the CUT ships with no error, so a source-side
#      check would stay green over it. A Rust binary rather than a
#      Python script (unlike 1–9 above): V-RustEcosystem, and its
#      seeded-violation positive control is a normal `cargo test` that
#      `ci-rust` already runs — see the crate's own module doc for the
#      heuristics and their false-positive tradeoffs. ⛔ BUILT EXPLICITLY
#      HERE (`-p`) rather than relying on `stage-plugin`'s bare `cargo build
#      --release` to have produced it: the crate is a build-time tool and
#      never lands in `plugin/bin` (see root Cargo.toml's comment on the
#      workspace-member/SBOM tension this crate's membership carries).
#  11. `scripts/check_untracked_plugin_sources.py` (#3291, face 4) — fails
#      when `plugin-public/` or `plugin-private/` carries a file git does not
#      know about. `stage_from_index.py` (#7) stages only what `git ls-files`
#      reports, by design (#3366) — but that means a brand-new SKILL.md or
#      agent written and never `git add`ed is silently SKIPPED by staging and
#      never reaches any check here either. `just package` already refuses
#      on any untracked file anywhere before it will cut a release; this is
#      that same refusal's `ci`-time counterpart, scoped to the two source
#      trees that actually reach the plugin. Named error, listing every
#      offending path, same shape as `package`'s own dirty-tree refusal.
#  12. `scripts/test-untracked-plugin-sources.py` — hermetic tests for #11,
#      seeded-violation positive controls same as #7/#9: an untracked file
#      under either source tree must be flagged, an ignored one (the same two
#      classes #7 seeds) must not, and neither may leak outside the two
#      scanned trees.
#  13. `scripts/test-ci-plugin-deps.py` (#3291, faces 1 and 3) — a structural
#      pin, not a behavioural test: parses THIS justfile's own dependency
#      graph (`just --dump --dump-format json`, no build) and asserts
#      `ci-plugin` and `validate` both depend on `stage-plugin`.
#      See that script's own docstring for why the full stale-source ->
#      false-green behavioural loop was checked by hand
#      rather than wired in here.
#  14. `scripts/test-validate-plugin-scoping.py` (#3291, face 2) — a
#      regression PIN, not a fix for a defect found in today's source: proves
#      `validate-plugin.sh`, copied verbatim into a fixture "main checkout"
#      and into a nested `.claude/worktrees/fake/` inside it, resolves each
#      copy's `$PLUGIN_ROOT` to its OWN `plugin/`, never a sibling's. See
#      that script's own docstring for the empirical re-test (did not
#      reproduce today) and the positive-control measurement against a
#      deliberately mutated copy (did fail, as expected).
#  16. `scripts/check-uv-no-config.py` (#4831) — a BEST-EFFORT lint, not a guarantee: each
#      prescribed `uv run`/`lock`/`python install`/`python find`/`tool install` in plugin
#      prose carries `--no-config` (and `python install` carries `--no-bin`). The shapes
#      it lets through are listed in its docstring; its allowance list is exact and a
#      stale entry fails.
#  17. `scripts/test-check-uv-no-config.py` (#4831) — seeds a violation of each rule and
#      asserts the lint reports exactly those lines, so a green run on the live tree
#      means the lint can fail.
ci-plugin: ci-preflight stage-plugin
    python3 scripts/check_untracked_plugin_sources.py
    python3 scripts/test-untracked-plugin-sources.py
    bash scripts/validate-plugin.sh
    python3 scripts/check-hooks.py
    python3 scripts/test-check-hooks.py
    python3 scripts/check-project-hooks.py
    python3 scripts/test-check-project-hooks.py
    python3 scripts/test-end-session.py
    python3 scripts/check-brain-cli-skill.py
    python3 scripts/test-check-brain-cli-skill.py
    python3 scripts/check-uv-no-config.py
    python3 scripts/test-check-uv-no-config.py
    python3 scripts/test-stash.py
    python3 scripts/test-task-load.py
    python3 scripts/test-deploy-prune.py
    python3 scripts/test-activate-verify.py
    python3 scripts/test-marketplace-source.py
    python3 scripts/test-stage-from-index.py
    python3 scripts/source_path_check.py
    python3 scripts/test-source-path-check.py
    python3 scripts/test-ci-plugin-deps.py
    python3 scripts/test-package-brain-pin.py
    python3 scripts/test-ci-skip.py
    python3 scripts/test-disk-preflight.py
    python3 scripts/test-validate-plugin-scoping.py
    python3 scripts/test-verify-smoke.py
    cargo build --release -p check-payload-links
    ./target/release/check-payload-links --payload-root plugin --repo-root .

# ─── Smoke gate (#4548, R8) ──────────────────────────────────────────────────
# Spawns the SHIPPED `puck` and `brain` (default: `plugin/bin`, what a user runs) on
# realistic input and asserts a success exit AND one output fact from each, so a stub
# that exits 0 silently fails here. Positional `puck` then `brain`, so the standing
# test (scripts/test-verify-smoke.py) can put a stub in either seat.
#   puck:  `plugin check-frontmatter`, as `ci-repo` calls it, prints
#          `plugin check-frontmatter: ok`; and its main command, `merge land`, lands a
#          branch in a temp repo (`main` moves, `landed:` prints).
#   brain: `init` creates a temp database, `task create` with a marker title, `task get`
#          prints the marker. No existing database is upgraded here: `migrate` on one
#          `init` just made would apply nothing, so it is not run.
# `BRAIN_DB_PATH` is unset and `HOME` holds only the fixture DS-2 (R-20), whose database is
# an empty file. The control, a `brain task list` that omits `--db`, runs under a SEPARATE
# empty `HOME`, so it errors instead of resolving the fixture or a real database; the recipe
# asserts that error as the control for everything after it.
# No `stage-plugin` dependency (D-9): a stub run would restage `plugin/` mid-`ci`.
# Its failure names this recipe: `just`'s own "Recipe `verify-smoke` failed" line.
verify-smoke puck="plugin/bin/puck" brain="plugin/bin/brain":
    #!/usr/bin/env bash
    set -euo pipefail
    puck={{quote(puck)}}
    brain={{quote(brain)}}
    fail() { echo "verify-smoke: $*" >&2; exit 1; }
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    mkdir "$tmp/home"
    export HOME="$tmp/home"
    # R-20: the fixture DS-2, `[database].path` naming an empty regular file in HOME. Written
    # through literal "$tmp/home" paths, never through $HOME, so a dropped `export` above
    # cannot send these writes into the runner's real home; scripts/test-verify-smoke.py pins
    # both the export and these paths.
    mkdir -p "$tmp/home/.config/puck"
    : > "$tmp/home/brain.db"
    printf '[database]\npath = "%s/brain.db"\n' "$tmp/home" > "$tmp/home/.config/puck/brain.toml"
    unset BRAIN_DB_PATH
    fm=$("$puck" plugin check-frontmatter --repo-root . --min-agents 1 --min-skills 1 --min-commands 1) \
        || fail "$puck plugin check-frontmatter exited non-zero: $fm"
    case "$fm" in
        *"plugin check-frontmatter: ok"*) ;;
        *) fail "$puck plugin check-frontmatter printed no 'plugin check-frontmatter: ok': $fm" ;;
    esac
    # puck's main command is `merge land`: lint output alone would stay green over a
    # puck whose real commands are dead. A temp repo, a branch carrying `#1`, then land
    # it and assert both facts: `main` moved to the branch tip and `landed:` printed.
    export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
    export GIT_AUTHOR_NAME=Smoke GIT_AUTHOR_EMAIL=smoke@example.invalid
    export GIT_COMMITTER_NAME=Smoke GIT_COMMITTER_EMAIL=smoke@example.invalid
    repo="$tmp/repo"
    git init -q -b main "$repo" || fail "git init failed"
    git -C "$repo" commit -q --allow-empty -m "base #1" || fail "git commit failed"
    git -C "$repo" switch -q -c lane || fail "git switch failed"
    echo smoke > "$repo/smoke.txt"
    git -C "$repo" add smoke.txt || fail "git add failed"
    git -C "$repo" commit -q -m "feat: add smoke.txt #1" || fail "git commit failed"
    git -C "$repo" switch -q main || fail "git switch main failed"
    before=$(git -C "$repo" rev-parse main)
    landed=$(env -u GIT_CONFIG_GLOBAL -u GIT_CONFIG_SYSTEM "$puck" merge land --repo "$repo" --branch lane --as-is) \
        || fail "$puck merge land exited non-zero: $landed"
    case "$landed" in
        *"landed: lane -> main"*) ;;
        *) fail "$puck merge land printed no 'landed: lane -> main': $landed" ;;
    esac
    after=$(git -C "$repo" rev-parse main)
    [ "$after" != "$before" ] || fail "$puck merge land left main at $before"
    [ "$after" = "$(git -C "$repo" rev-parse lane)" ] || fail "$puck merge land did not move main to the branch tip"
    mkdir "$tmp/empty-home"
    if HOME="$tmp/empty-home" "$brain" task list >/dev/null 2>&1; then
        fail "$brain task list with no --db exited 0; the isolation this gate relies on is gone"
    fi
    db="$tmp/smoke.db"
    marker="verify-smoke-marker-$$"
    # `--db` outranks `BRAIN_DB_PATH` and `brain.toml`; `$tmp`, the parent, already exists.
    "$brain" --db "$db" init >/dev/null || fail "$brain init exited non-zero"
    created=$("$brain" --db "$db" task create --title "$marker") \
        || fail "$brain task create exited non-zero"
    id=$(printf '%s\n' "$created" | sed -n 's/^task_id: *//p' | head -1)
    [ -n "$id" ] || fail "$brain task create printed no id: $created"
    got=$("$brain" --db "$db" task get "$id") || fail "$brain task get $id exited non-zero"
    case "$got" in
        *"$marker"*) ;;
        *) fail "$brain task get $id did not print the marker $marker: $got" ;;
    esac
    echo "verify-smoke: ok"

# What `ci-plugin` runs, split out so it can be run alone. Same `stage-plugin`
# dependency as `ci-plugin` itself (#3291) — without it this could validate a
# stale or wholly absent `plugin/`.
# Validate the repo-root marketplace manifest AND plugin/ against the plugin
# manifest schema (`--strict`, both — #3701).
validate: stage-plugin
    bash scripts/validate-plugin.sh

# ─── Plugin staging ──────────────────────────────────────────────────────────
# `plugin/` is a staging area: everything the plugin ships sits physically inside
# it, build output included. The CLI is compiled from this workspace and COPIED
# in, rather than reached for at runtime — so a plugin that gets copied on
# install carries a working binary with it, instead of depending on a Cargo
# workspace happening to sit above it.
#
# plugin/bin/* is gitignored build output; everything else under plugin/ is
# committed. `ci-plugin` now declares this recipe a `just` dependency (#3291);
# `package`'s own body already called `just stage-plugin` directly, before
# #3291 existed (#3449). Different mechanisms, same effect — both chains
# always restage before they run or cut anything, so a stale `plugin/` cannot
# pass `just ci` or reach a release artifact. Outside those two chains,
# though, nothing else re-runs this for you: `just test-plugin` and any
# manual poking at `plugin/` still read whatever was staged last, so re-run
# this by hand after a CLI change before either of those.
# plugin/sbom/* is the same kind of build output: a CycloneDX SBOM per binary
# in plugin/bin/, regenerated by this recipe every run (#3414) — see the
# comment at the bottom of this recipe for why it lives here and not as a
# separate step.
#
# ⛔ TWO binaries since the 2026-08-11 absorb (#3203), and missing
# the second is not a cosmetic gap: `plugin/skills/brain-cli/SKILL.md` tells
# agents "Invoke as `brain` (on PATH)" — the binary this plugin ships in
# `bin/`, which the harness puts on PATH. A staged tree without `bin/brain` makes
# that shipped instruction false, and the agent following it gets a command-not-
# found from a skill the plugin itself installed.
stage-plugin: ci-preflight
    #!/usr/bin/env bash
    set -euo pipefail
    # ⛔ FIRST, before anything below including the `rm -rf plugin` (#4642, R-10):
    # `brain` is no longer built here. It is COPIED from the brain checkout's `dist/`
    # (in the checkout `scripts/brain_dir.py` names, written only by a green `just ci` on
    # main there), and this step verifies that pair — an absolute checkout path, `brain` executable with
    # a `--version` SHA, a CycloneDX SBOM naming brain — and prints the SHA. A refusal
    # exits here, so an existing `plugin/` survives it. It never takes `brain` from
    # PATH, `~/.cargo/bin` or an earlier `plugin/bin`, runs no cargo and writes nothing.
    scripts/brain-dist-check
    # ⛔ `plugin/` IS BUILD OUTPUT — rebuilt from scratch here, gitignored in full,
    # never edited by hand. One source tree is staged: plugin-public/.
    # Private components belong in the user-level repo, not in this tree. A file's
    # DIRECTORY decides that it is staged. That is the whole mechanism: there is
    # no manifest to keep in sync, so nothing can drift out of sync, and a component
    # added to either tree is staged by the act of putting it there. The rejected
    # alternative was a manifest listing each component's side, dropped because keeping
    # it current depends on recall — the exact failure a mechanism has to remove.
    # ⚠ `rm -rf` rather than copy-over: a component DELETED from a source tree must
    # disappear from the build. Copying onto a surviving tree leaves it behind, and a
    # retired skill that keeps installing is the worst version of that bug.
    # ⛔ THE COPY READS THE GIT INDEX, NOT THE DISK (#3366). It was
    # `cp -R plugin-public/. plugin/` until 2026-08-18, which staged whatever
    # happened to be sitting in the source tree — so untracked, gitignored,
    # machine-local bytes reached the zip that `package`'s clean-tree guard
    # exists to keep reproducible from a commit. MEASURED: 3 `.pyc` files in
    # puck-0.6.0.zip, and `.claude/agent-memory/` directory entries in all five
    # zips. An exclusion list was rejected — `puck-security-layered`: where an
    # omission means something gets through, enumerate the PERMITTED. Reasoning
    # and the mode/content split are in scripts/stage_from_index.py's docstring;
    # scripts/test-stage-from-index.py pins it with seeded untracked files.
    cargo build --release
    rm -rf plugin
    mkdir -p plugin
    python3 scripts/stage_from_index.py --dest plugin plugin-public
    # ⚠ THE BINARIES ARE THE ONE EXCEPTION TO "everything staged is tracked",
    # kept as its own visible step rather than blended into the copy above: `puck`
    # is COMPILED from this workspace, so the build that just ran is the only
    # correct source for it, and `brain` is COPIED from the brain checkout's `dist/`
    # (#4642), verified by `scripts/brain-dist-check` above.
    # `plugin-public/bin/{puck,brain}` are UNTRACKED and gitignored (#3261) — until
    # then they were 5.8MB of build output committed into a SOURCE tree,
    # and this step had to run after the index copy to overwrite those committed
    # blobs with a real build. That constraint is gone: the step above no longer
    # stages anything under `bin/`, so these two steps now touch disjoint paths and
    # their relative order here is convention, not correctness — what actually
    # keeps the tree correct is the `rm -rf plugin` above, which clears any stale
    # content before either step runs.
    mkdir -p plugin/bin
    cp target/release/puck plugin/bin/puck
    # The pair verified by `scripts/brain-dist-check` above, from the same resolver,
    # which yields an absolute path or fails this recipe.
    brain_repo=$(scripts/brain_dir.py)
    brain_dist="$brain_repo/dist"
    cp "$brain_dist/brain" plugin/bin/brain
    echo "staged: plugin/bin <- target/release/puck (built), $brain_dist/brain (copied, untracked by design)"
    # ─── SBOM: one CycloneDX inventory per shipped binary (#3414) ────────────
    # cargo-cyclonedx has NO output-directory flag (measured, 0.5.9) — it
    # always writes <manifest-dir>/<pkg-name>_bin.cdx.json, i.e. INTO THE
    # SOURCE TREE (cmd/puck/), which is tracked and NOT
    # gitignored. Left there it strands untracked files in a tracked
    # directory, which trips `package`'s dirty-tree guard on the very next
    # run — the exact hazard #3414 named. Generated HERE, in the same script
    # as the build above, right after the binaries it describes are copied,
    # so nothing runs between "the build that produced plugin/bin/*" and "the
    # SBOM describing it" that could change Cargo.lock or the source tree —
    # P-TrustworthySignal: an SBOM computed against a different lockfile
    # state than what shipped is worse than no SBOM, because it is trusted.
    # An EXIT trap removes any stray `*_bin.cdx.json` cargo-cyclonedx drops
    # in cmd/*/ regardless of how this recipe exits, so a FAILED run cannot
    # leave build output stranded in the source tree either.
    trap 'find cmd -maxdepth 2 -name "*_bin.cdx.json" -delete' EXIT
    # No `rm -rf plugin/sbom` needed here — the `rm -rf plugin` above already
    # cleared the whole tree this run, same reasoning as that line's own
    # comment for why it, not a narrower rm, is what keeps this correct.
    mkdir -p plugin/sbom
    # brain's SBOM is the one the brain checkout's `just ci` wrote beside its binary; the
    # copy pairs with the `cp` above and is verified by `scripts/brain-dist-check`.
    cp "$brain_dist/brain_bin.cdx.json" plugin/sbom/brain_bin.cdx.json
    cargo cyclonedx --describe binaries --format json -q
    # NAME-KEYED, NOT COUNT-KEYED (#3451, 2026-08-24 — AUTHORIZED rewrite of
    # the original count check). cargo-cyclonedx enumerates EVERY workspace
    # `[[bin]]` target with no way to scope it down — MEASURED: no CLI flag,
    # `default-members` does not reach this call the way it scopes a bare
    # `cargo build`, and `--manifest-path` pointed at one member still
    # resolves the whole workspace. `cmd/check-payload-links` (a build-time
    # tool, never staged into `plugin/bin` — see root Cargo.toml's comment)
    # is exactly such a target, so cargo-cyclonedx now always writes a third
    # file this step must not ship. A COUNT check can only say "something is
    # wrong," never WHICH file — it passes just as happily if the right SBOM
    # goes missing and a wrong one appears in the same run. SHIPPED_SBOMS
    # names the SBOM this workspace generates that belongs in `plugin/sbom/` (puck's;
    # brain's was copied from `dist/` above), because a binary of
    # that name is actually staged in `plugin/bin/` by the `cp` lines above;
    # anything cargo-cyclonedx wrote that ISN'T on this list is left where it
    # landed and swept by the EXIT trap set above it, never moved into the
    # payload. One generated SBOM is CURRENT REALITY, not a permanent property —
    # shipping another workspace binary means adding its `<pkg-name>_bin.cdx.json`
    # path here, a one-line edit at a named list, not a number nobody could
    # interpret.
    SHIPPED_SBOMS="cmd/puck/puck_bin.cdx.json"
    for src in $SHIPPED_SBOMS; do
      if [ ! -f "$src" ]; then
        echo "FAILED: expected SBOM at $src — cargo-cyclonedx did not produce it." >&2
        exit 1
      fi
      mv "$src" plugin/sbom/
    done
    # Keyed on the claim itself, not just the count that produced it
    # (puck-check-covers-the-claim): every binary actually staged in
    # plugin/bin/ must have its own SBOM in plugin/sbom/, by name — not
    # merely "two files landed somewhere". The `<bin>_bin.cdx.json` name is what
    # cargo-cyclonedx gives a workspace crate whose package name equals its bin
    # name (puck; true today, asserted by this loop rather than assumed), and what
    # the brain checkout's `dist/` carries for brain. Ranges over `brain` too: it is in
    # plugin/bin/ and its SBOM was copied into plugin/sbom/ above.
    for b in plugin/bin/*; do
      bin_name=$(basename "$b")
      sbom="plugin/sbom/${bin_name}_bin.cdx.json"
      [ -f "$sbom" ] || { echo "FAILED: plugin/bin/$bin_name shipped with no matching SBOM at $sbom" >&2; exit 1; }
    done
    echo "staged: plugin/sbom <- cargo cyclonedx --describe binaries (puck_bin.cdx.json), $brain_dist/brain_bin.cdx.json"

# ─── Zip-artifact deploy (#3199, versioned under #3322) ──────────────────────
# Peter, verbatim: "i want the separation that the live executable updates
# aren't immediately available and that deploying is a choice" and "in my
# head i was thinking we build a zip and we unzip it in the deployed
# directory." THREE recipes at #3322 — Peter split `deploy` again on
# being asked where it should stop: "add a deploy justfile command that
# unzips into a new directory on work/deploy and fixes up the marketplace
# file to point to the new one. have it allow two directories before it
# cleans up the oldest." ⛔ DEPLOY ALONE SWITCHES NEW SESSIONS (#5019): a session
# started after it loads the agents, skills, hooks and binaries of the version
# the pointer names. Only the rules wait for ACTIVATE.
# ⛔ **"have it allow two directories before it cleans up the oldest" is
# SUPERSEDED (#3538, measured 2026-09-09) — recorded, not erased, per
# puck-preserve-decision-space.** `deploy` pruning synchronously on every
# call deleted a live Claude session's binaries out from under it (PATH is
# pinned per-session to a versioned directory that pruning could remove).
# Peter's ruling: `deploy` stops pruning entirely; the FOURTH recipe,
# `deploy-prune`, reclaims disk on a retention count instead, run only when
# an operator judges it safe. `package` produces the artifact from a commit
# on `main`. `deploy` unpacks it into its own versioned directory under
# ~/work/deploy and rewrites the STABLE root manifest to point at it —
# writing ONLY under ~/work/deploy, same as `deploy-prune`. `activate` is the
# only one of the four that writes under ~/.claude: it re-reads the
# `mnemra` marketplace's registered location, and only if that already
# resolves to ~/work/deploy, uninstalls and reinstalls the plugin from it,
# which refreshes the cache, and copies the rules into ~/.claude/rules.
# None of these recipes repoints the `mnemra` registration itself.

# Build `~/work/releases/puck-<version>.zip` (+ `.sha256`) from a commit on
# `main`. Bumps `plugin-public/.claude-plugin/plugin.json` (the SOURCE
# manifest, never `plugin/` — `plugin/` is build output rebuilt from scratch
# by `stage-plugin`, so a bump written there is erased by the next stage and
# never reaches version control), stages, and zips the staged payload plus
# the top-level `.claude-plugin/marketplace.json` that makes it a valid
# marketplace root. Old zips are NEVER deleted here — keeping them is the
# rollback mechanism.
package bump="patch":
    #!/usr/bin/env bash
    set -euo pipefail
    # Guarded once, up front, and every path below is derived from this rather
    # than re-expanding $HOME — an empty HOME must not silently resolve to
    # "/work/releases" at the filesystem root instead of refusing.
    home="${HOME:?HOME is not set — refusing to resolve a release path}"
    # ⛔ FIRST (#4642, R-11): the `brain` this zip carries is copied from the brain checkout's
    # `dist/`, which no commit here pins. `scripts/brain-source-check` refuses unless
    # that repo's primary checkout has HEAD at its `main` tip, a clean tree, and a
    # `dist/brain --version` SHA that is a prefix (7+ hex) of the tip, and prints the
    # full tip SHA. It is recorded in the zip as `plugin/sbom/brain-source-sha` below.
    brain_tip=$(scripts/brain-source-check)
    # ⛔ MAIN-ONLY AND CLEAN-TREE GUARDS: an artifact built off a branch or a
    # dirty tree is not reproducible from a commit, and this recipe exists so
    # the deploy artifact is a function of one specific commit on main plus the
    # brain commit `plugin/sbom/brain-source-sha` names (#4642: `brain` is
    # copied from that repo, so a zip is no longer a function of one commit here).
    branch=$(git rev-parse --abbrev-ref HEAD)
    if [ "$branch" != "main" ]; then
      echo "REFUSING: on branch '$branch', not main." >&2
      echo "  Packages come off main so the artifact can always be rebuilt from a commit." >&2
      echo "  A branch-built package can carry files main does not have, and the next" >&2
      echo "  package from main would silently differ from it." >&2
      echo "  Land the work on main first, then package." >&2
      exit 1
    fi
    if [ -n "$(git status --porcelain)" ]; then
      echo "REFUSING: working tree is dirty on main." >&2
      echo "  A package built from an uncommitted tree is not reproducible from any commit," >&2
      echo "  which defeats the point of packaging off main at all. Commit first." >&2
      git status --short >&2
      exit 1
    fi
    # ⛔ THE MANIFEST NAMES THE VERSION BEING CUT RIGHT NOW, NOT THE LAST ONE.
    # Peter, 2026-08-24 (#3449): "any change we make will then naturally be the
    # new version vs thinking it was the old one and then updating after."
    # Work in flight has an identity WHILE it is in flight — every commit that
    # lands while the manifest reads X is X's work by construction, instead of
    # being un-numbered until a package run retroactively tells it what it was.
    # So this recipe PACKAGES the declared version and bumps AFTERWARDS.
    manifest=plugin-public/.claude-plugin/plugin.json
    ver=$(grep -m1 '"version"' "$manifest" | sed -E 's/.*"version": *"([^"]+)".*/\1/')
    # Validate the bump argument up front. It is not consumed until after the
    # zip, and discovering it is garbage at that point would mean a cut
    # artifact with no way to advance past it.
    case "{{bump}}" in
      major|minor|patch) ;;
      *) echo "bump must be major, minor or patch — got '{{bump}}'" >&2; exit 1 ;;
    esac
    releases="$home/work/releases"
    zip_path="$releases/puck-$ver.zip"
    # ⛔ REFUSE TO RE-CUT A VERSION THAT ALREADY EXISTS. Pre-bump ordering made
    # every run target a fresh version for free, which is what made the
    # `rm -f "$zip_path"` below safe. Post-bump it is not: a run whose bump did
    # not complete leaves the manifest on an already-packaged version, and the
    # next run would overwrite a RELEASED artifact. Released zips ARE the
    # rollback mechanism (see the `deploy` skill, `.claude/skills/deploy/SKILL.md`), so a silent
    # overwrite destroys the recovery path for that version. Fail loud instead.
    if [ -e "$zip_path" ]; then
      echo "REFUSING: $zip_path already exists — version $ver has already been cut." >&2
      echo "  The manifest names the version being cut NOW, so this means a prior" >&2
      echo "  package's bump did not land, or the manifest was hand-edited backwards." >&2
      echo "  Released zips are the rollback mechanism; this would overwrite one." >&2
      echo "  Set plugin-public/.claude-plugin/plugin.json to an uncut version first." >&2
      exit 1
    fi
    # ⛔ STAGE BEFORE THE BUMP AT THE BOTTOM. plugin/ COPIES the manifest, and
    # the deployed payload's own plugin.json is the version authority for
    # `deploy` (see its "PAYLOAD'S OWN plugin.json" note below). Bumping first
    # would put the NEXT version inside THIS artifact and that mismatch would
    # be consumed as truth rather than caught.
    just stage-plugin
    # ⛔ RE-CHECK THE STAGED COPY (#4642, R-11): a new `dist/` can land during the
    # release build above, between `scripts/brain-source-check` and the copy. Refuse
    # unless the SHA the STAGED `plugin/bin/brain` reports is a prefix (7+ lowercase
    # hex) of `$brain_tip`. The logic is `scripts/brain-staged-check`, run by the
    # `brain_dist` tests; a failure stops this recipe (`set -e`).
    scripts/brain-staged-check "$brain_tip"
    printf '%s\n' "$brain_tip" > plugin/sbom/brain-source-sha
    # ⛔ VALIDATE THE STAGED PAYLOAD BEFORE ZIPPING IT (#3450, #3451). A skill
    # or agent that references a file the payload does not have shipped
    # undetected for two releases because the only check ran against SOURCE,
    # where the file existed — the CUT was what dropped it. Runs here, right
    # after staging and before anything below reads `plugin/` again, so a
    # broken reference refuses the artifact rather than getting zipped.
    # Built explicitly (`-p`) rather than relying on `stage-plugin`'s bare
    # `cargo build --release` to have produced it: this crate is a build-time
    # tool and never lands in `plugin/bin` (see root Cargo.toml's comment on
    # the workspace-member/SBOM tension this crate's membership carries).
    cargo build --release -p check-payload-links
    ./target/release/check-payload-links --payload-root plugin --repo-root .
    mkdir -p "$releases"
    # `zip -r` is ADDITIVE to an existing archive — the same silent-failure
    # shape the deploy step below guards against on unpack, just on the way
    # in. The existence guard above already refused a cut version, so this
    # only clears a partial artifact left by an interrupted run.
    rm -f "$zip_path"
    # Zip root carries BOTH .claude-plugin/ (marketplace.json, declaring
    # plugin "puck" at source "./plugin") AND plugin/ (the staged payload).
    # Measured 2026-08-16: without the marketplace manifest at the zip
    # root the artifact has no plugin to resolve "./plugin" against.
    zip -rq "$zip_path" .claude-plugin plugin
    ( cd "$releases" && shasum -a 256 "$(basename "$zip_path")" > "$(basename "$zip_path").sha256" )
    n=$(unzip -Z1 "$zip_path" | grep -vc '/$')
    # ⛔ NOW advance the manifest to the NEXT in-flight version. Everything
    # committed from here until the next package belongs to that version.
    # ⚠ THIS ARGUMENT IS A DEFAULT GUESS ABOUT WORK THAT HAS NOT HAPPENED YET,
    # which is why patch is the default and why it is not the real lever.
    # Peter, 2026-08-24: "we can adjust the version before packaging in case it
    # warrants a change from patch" — when a change turns out to deserve minor
    # or major, EDIT THE MANIFEST DURING DEVELOPMENT, before the next package
    # run. That edit is made with the change in hand; this one is made blind.
    IFS=. read -r maj min pat <<< "$ver"
    case "{{bump}}" in
      major) maj=$((maj + 1)); min=0; pat=0 ;;
      minor) min=$((min + 1)); pat=0 ;;
      patch) pat=$((pat + 1)) ;;
    esac
    next="$maj.$min.$pat"
    sed -i '' "s/\"version\": *\"$ver\"/\"version\": \"$next\"/" "$manifest"
    echo "packaged: $ver"
    echo "  $zip_path ($n files)"
    echo "  brain built from brain checkout tip $brain_tip (plugin/sbom/brain-source-sha)"
    echo "  $zip_path.sha256"
    echo "manifest now at $next — commit it; everything landed from here is $next"

# Unpack a chosen artifact (`latest` by default) into its OWN versioned
# directory under the STABLE marketplace root ~/work/deploy, and rewrite that
# root's `.claude-plugin/marketplace.json` pointer to name it:
#
#   ~/work/deploy/
#     .claude-plugin/marketplace.json    <- the pointer; rewritten here
#     puck-<version>/plugin/             <- this deploy's payload
#     puck-<older>/plugin/               <- untouched; NOT reclaimed by this recipe
#
# Writes ONLY under ~/work/deploy. ⛔ REWRITING THE POINTER IS LIVE FOR NEW
# SESSIONS (#5019): a directory marketplace is read in place, so a session
# started after this recipe loads the agents, skills, hooks and binaries of
# the version the pointer names, activated or not. The rules in
# ~/.claude/rules and the plugin cache stay on the old version until
# `activate` below, so "deployed, not activated" is a mixed state, not a safe
# hold: `activate` is still required, straight after this recipe. A session
# already running keeps the version it started with, except the rules, which
# Claude Code reloads from ~/.claude/rules when a session compacts (from its
# docs, not tested here).
#
# ⛔ DOES NOT PRUNE (#3538, measured 2026-09-09) — it used to, synchronously,
# keeping exactly {new, previous}. A Claude session's PATH is pinned at
# session start to its then-current versioned directory
# (~/work/deploy/puck-<version>/plugin/bin), which holds BOTH shipped
# binaries; pruning on every deploy deletes that directory out from under
# any session that survives two more deploys, silently — a 127 the session
# has no way to notice happened. Peter's ruling: deploy stops pruning
# entirely, full stop — no notification substitute either, that was
# considered and deferred. Disk is reclaimed only by the separate,
# DELIBERATE `just deploy-prune` recipe below, run when an operator has
# judged it safe (nothing here can detect a live session — a detector that
# silently found none would prune everything, which is worse). The pointer
# write itself is scripts/deploy_prune.py's write_pointer(), which is
# unconditional and never reads or refuses on the OLD manifest — it never
# deletes anything, so there is nothing left for a stale prior state to
# endanger.
deploy version="latest":
    #!/usr/bin/env bash
    set -euo pipefail
    # ⛔ GUARDED ONCE, UP FRONT — every path below is derived from this rather
    # than re-expanding $HOME. An empty HOME must not silently resolve to
    # "/work/releases" or "/work/deploy" at the filesystem root instead of
    # refusing; measured 2026-08-16 that an unguarded `"$HOME/work/releases"`
    # does exactly that (falls back to a real, if unrelated, path and reports
    # "no artifact found" rather than naming the actual cause).
    home="${HOME:?HOME is not set — refusing to resolve release/deploy paths}"
    # ⛔ CAPTURED INTO A BASH VARIABLE AT EXACTLY ONE INTERPOLATION SITE, VIA
    # `{{{{quote(version)}}` — NOT `{{{{version}}` used directly below. MEASURED
    # 2026-08-16 (independent review, just 1.58.0): `{{{{version}}` is
    # substituted TEXTUALLY, once PER OCCURRENCE, before bash parses
    # anything — so a prior version of this guard that tested `{{{{version}}`
    # directly (`[ "{{{{version}}" != "latest" ] && ! [[ "{{{{version}}" =~ ... ]]`)
    # was itself a second, third, ... interpolation site: with
    # version='$(echo SIDE-EFFECT-RAN >&2; echo 0.5.42)', the command
    # substitution ran at EACH occurrence (three times, once per site) before
    # the guard's own comparison ever executed, and the guard then compared
    # the SUBSTITUTION'S OUTPUT ("0.5.42") against the regex — which passed,
    # printing "GUARD PASSED" with the side effect already having run. A
    # control that validates its own already-expanded value is not a control.
    # `quote()` shell-escapes the raw argument into a single-quoted bash
    # string literal, so command substitution inside it is never evaluated;
    # every use below reads `$v`, a real bash variable, never `{{{{version}}`
    # again. (Escaped as `{{{{` above so THIS COMMENT survives `just`'s own
    # textual substitution unmangled — it is substituted even inside
    # comments and quoted heredocs, verified separately.)
    v={{quote(version)}}
    if [ "$v" != "latest" ] && ! [[ "$v" =~ ^[A-Za-z0-9._-]+$ ]]; then
      echo "REFUSING: version '$v' contains characters outside [A-Za-z0-9._-]." >&2
      exit 1
    fi
    releases="$home/work/releases"
    shopt -s nullglob
    if [ "$v" = "latest" ]; then
      candidates=("$releases"/puck-*.zip)
      if [ ${#candidates[@]} -eq 0 ]; then
        echo "REFUSING: no packaged artifact found in $releases — run 'just package' first." >&2
        exit 1
      fi
      # Apple's BSD sort (2.3) supports -V; verified 2026-08-16.
      zip_path=$(printf '%s\n' "${candidates[@]}" | sort -V | tail -1)
    else
      zip_path="$releases/puck-$v.zip"
      if [ ! -f "$zip_path" ]; then
        echo "REFUSING: $zip_path does not exist." >&2
        exit 1
      fi
    fi
    # Integrity check before touching the deploy target at all — package
    # emits the sha256 precisely so a corrupt or tampered artifact can be
    # caught here rather than discovered after it is already live.
    sha_path="$zip_path.sha256"
    if [ ! -f "$sha_path" ]; then
      echo "REFUSING: $sha_path missing — cannot verify artifact integrity before deploy." >&2
      exit 1
    fi
    if ! ( cd "$releases" && shasum -a 256 -c "$(basename "$sha_path")" >/dev/null ); then
      echo "REFUSING: $zip_path failed its own sha256 check — corrupt or tampered artifact." >&2
      exit 1
    fi
    # ⛔ THE MOST DANGEROUS LINES IN THIS RECIPE. $target is a fixed literal,
    # not user input, and today $target and $expected are computed by the
    # identical expression — this comparison cannot fail as the recipe reads
    # right now. It stays as an explicit assertion rather than an implicit
    # trust, because the failure mode it guards is a FUTURE edit (a
    # parameterized target, a refactor that computes the path differently)
    # silently turning the prune step into `rm -rf` of something unrelated.
    # RENAMED from ~/work/deployed to ~/work/deploy under #3322 — this is the
    # edit this assertion's own comment said to expect; both sides move
    # together or it guards nothing.
    target="$home/work/deploy"
    expected="$home/work/deploy"
    if [ -z "$target" ] || [ "$target" != "$expected" ]; then
      echo "REFUSING: deploy target resolved to '$target', expected '$expected'." >&2
      exit 1
    fi
    # ⛔ THE PAYLOAD'S OWN plugin.json IS THE VERSION AUTHORITY, NOT THE ZIP
    # FILENAME. `package` derives both from the same bump so they are
    # expected to agree, but nothing forces them to — peeked here without
    # extracting, so a mismatch is refused before anything touches $target
    # rather than after an unzip this recipe would have to unwind.
    name_version="$v"
    if [ "$name_version" = "latest" ]; then
      base=$(basename "$zip_path")
      name_version="${base#puck-}"
      name_version="${name_version%.zip}"
    fi
    payload_version=$(unzip -p "$zip_path" plugin/.claude-plugin/plugin.json \
      | python3 -c "import json,sys; print(json.load(sys.stdin)['version'])")
    if [ "$payload_version" != "$name_version" ]; then
      echo "REFUSING: $zip_path names version '$name_version' but its payload plugin.json says '$payload_version'." >&2
      echo "  Refusing an ambiguous deploy rather than guessing which one is right." >&2
      exit 1
    fi
    new_dir="puck-$payload_version"
    # ⛔ F7 (Warden review, 2026-09-09): validated HERE, before anything
    # destructive runs — `write-pointer` below (scripts/deploy_prune.py)
    # already refuses a new_dir outside its DIR_NAME_RE shape, but that
    # call sits after the `rm -rf "$version_dir"` and unzip further down;
    # a bad payload_version would previously destroy and re-create the
    # target directory before the refusal ever fired. Reuses the module's
    # OWN regex object (never a second bash-side copy of the same pattern,
    # which would only ever be exercised by drifting from it) so this can
    # never validate something different from what write-pointer enforces.
    python3 -c "import sys; sys.path.insert(0, 'scripts'); import deploy_prune; sys.exit(0 if deploy_prune.DIR_NAME_RE.match(sys.argv[1]) else 1)" "$new_dir" \
      || { echo "REFUSING: '$new_dir' is not a valid puck-<version> directory name — refusing before touching anything." >&2; exit 1; }
    mkdir -p "$target"
    # Scratch extraction dir. The zip's own root .claude-plugin/ is NOT
    # deployed verbatim — it names source "./plugin", not "./$new_dir/plugin"
    # — it is used below only as a TEMPLATE for the root manifest.
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT
    unzip -q "$zip_path" -d "$work"
    version_dir="$target/$new_dir"
    # Redeploying a version number that already has a directory is additive
    # otherwise — same hazard the original recipe's "unzip over an existing
    # tree" comment named, now scoped to one version's directory rather than
    # the whole target.
    rm -rf "$version_dir"
    mkdir -p "$version_dir"
    mv "$work/plugin" "$version_dir/plugin"
    # ⛔ VERIFY FALSIFIABLY — compare the zip's OWN `plugin/` member list,
    # rebased onto $new_dir, against what actually landed, as SORTED PATH
    # SETS rather than a bare count (a count alone passes on a swap: N files
    # present, wrong N files).
    zip_files=$(unzip -Z1 "$zip_path" | grep -v '/$' | grep '^plugin/' | sed "s#^plugin/#$new_dir/plugin/#" | sort)
    deployed_files=$(cd "$target" && find "$new_dir/plugin" -type f | sort)
    if [ "$zip_files" != "$deployed_files" ]; then
      echo "FAILED: unpacked tree does not match $zip_path — deploy did not land cleanly" >&2
      diff <(echo "$zip_files") <(echo "$deployed_files") >&2 || true
      exit 1
    fi
    for f in "$version_dir/plugin/.claude-plugin/plugin.json"; do
      [ -f "$f" ] || { echo "FAILED: $f missing after deploy" >&2; exit 1; }
    done
    for bin in "$version_dir/plugin/bin/puck" "$version_dir/plugin/bin/brain"; do
      [ -f "$bin" ] && [ -x "$bin" ] || { echo "FAILED: $bin missing or not executable after deploy" >&2; exit 1; }
    done
    # Rewrite the pointer — UNCONDITIONALLY, never reads or refuses on the
    # OLD manifest (#3538: write_pointer never deletes anything, so there is
    # nothing left for a stale prior manifest to endanger). The manifest
    # TEMPLATE is the payload's own — never handwritten — so a future edit
    # to marketplace.json's name/description/owner in `package` flows
    # through automatically; only the `source` field is patched.
    python3 scripts/deploy_prune.py write-pointer --deploy-root "$target" --new-dir "$new_dir" \
      --manifest-template "$work/.claude-plugin/marketplace.json"
    [ -f "$target/.claude-plugin/marketplace.json" ] || { echo "FAILED: $target/.claude-plugin/marketplace.json missing after deploy" >&2; exit 1; }
    echo "deployed: $(basename "$zip_path") -> $version_dir"
    echo "  $(echo "$zip_files" | wc -l | tr -d ' ') files verified"
    echo "  pointer: $target/.claude-plugin/marketplace.json -> ./$new_dir/plugin"
    echo "  not pruned — deploy no longer reclaims disk (#3538); run 'just deploy-prune' deliberately when it's safe to."

# Reclaim disk under ~/work/deploy — the DELIBERATE half of what `deploy`
# used to do automatically, before #3538 (measured 2026-09-09): a Claude
# session's PATH is pinned at session start to its then-current versioned
# directory, so pruning on every deploy silently deletes a live session's
# binaries the moment its directory ages out. Peter's ruling: `deploy` stops
# pruning entirely; THIS recipe reclaims disk instead, run only when an
# operator has judged it safe — nothing here can detect a live session (a
# detector that silently found none would prune everything, which is worse;
# considered and rejected as the fix).
#
# `keep` is a retention COUNT, not the old fixed-at-two scheme: the `keep`
# most-recently-versioned managed directories are retained (by version, not
# by deploy order), UNIONED with whatever the root manifest's pointer
# currently names. `current` is never a deletion candidate at ANY `keep` —
# that union is what stops a bare version-sort from reintroducing the exact
# #3322 bug (a rollback target ranked outside the newest few would otherwise
# get deleted). Retention can therefore exceed `keep` by one; that is
# intentional, not a bug.
#
# `keep="5"` is a starting default, not a measured one — nothing here knows
# how long a session survives, so lean generous rather than tight.
#
# Keep-set / delete logic lives in scripts/deploy_prune.py
# (compute_prune_plan/apply_prune_plan), not here — see that file for the
# fail-closed cases (an absent/sourceless manifest with directories already
# on disk refuses rather than guessing which one is current) and
# scripts/test-deploy-prune.py for the hermetic tests pinning them, which
# run under `just ci-plugin`.
deploy-prune keep="5":
    #!/usr/bin/env bash
    set -euo pipefail
    home="${HOME:?HOME is not set — refusing to resolve the deploy path}"
    # Same `{{{{quote()}}`-once discipline as `deploy version` above, same
    # reasoning: `just` substitutes `{{{{param}}` textually, once PER
    # OCCURRENCE, before bash ever parses it, so validating `{{{{keep}}`
    # directly at more than one site re-runs whatever the argument contains
    # at each site. Captured once into $k; every other use below reads $k.
    k={{quote(keep)}}
    if ! [[ "$k" =~ ^[0-9]+$ ]] || [ "$k" -lt 1 ]; then
      echo "REFUSING: keep must be a positive integer, got '$k'." >&2
      exit 1
    fi
    # Same target/expected assertion as `deploy` and `activate`, same
    # reasoning: a future refactor that computes this path differently must
    # not silently turn a deletion loop into rm -rf of something unrelated.
    target="$home/work/deploy"
    expected="$home/work/deploy"
    if [ -z "$target" ] || [ "$target" != "$expected" ]; then
      echo "REFUSING: deploy-prune target resolved to '$target', expected '$expected'." >&2
      exit 1
    fi
    if [ ! -d "$target" ]; then
      echo "nothing to reclaim: $target does not exist yet — no deploy has run."
      exit 0
    fi
    plan=$(python3 scripts/deploy_prune.py prune-plan --deploy-root "$target" --keep "$k")
    current=$(echo "$plan" | python3 -c "import json,sys; c=json.load(sys.stdin)['current']; print(c or '(none)')")
    kept=$(echo "$plan" | python3 -c "import json,sys; k=json.load(sys.stdin)['keep']; print(', '.join(k) if k else '(none)')")
    # ⛔ F4 (Warden review, 2026-09-09): PREVIEWED BEFORE the mutating
    # prune-apply call below, not after. compute_prune_plan already builds
    # and documents plan['delete'] as exactly this preview — informational,
    # never trusted by apply_prune_plan itself (see that function's own
    # docstring) — and the only caller was previously discarding it
    # entirely, echoing only what apply reported AFTER the deletion had
    # already happened. An operator running a DELIBERATE deletion recipe
    # gets to see what it intends to delete before it does.
    will_delete=$(echo "$plan" | python3 -c "import json,sys; d=json.load(sys.stdin)['delete']; print(', '.join(d) if d else '(none)')")
    echo "deploy-prune: keep=$k current=$current"
    echo "  kept: $kept"
    echo "  will delete: $will_delete"
    apply_out=$(python3 scripts/deploy_prune.py prune-apply --deploy-root "$target" --plan-json "$plan")
    deleted=$(echo "$apply_out" | python3 -c "import json,sys; d=json.load(sys.stdin)['deleted']; print(', '.join(d) if d else '(none)')")
    echo "  deleted: $deleted"

# Finish a deploy: install the RULES into ~/.claude/rules, and bring the plugin
# cache and the installed-plugin record to the deployed version. The only one of
# this section's recipes (`package`, `deploy`, `deploy-prune`, `activate`) that
# writes under ~/.claude; `deploy` and `deploy-prune` write only under
# ~/work/deploy. ⛔ IT IS NOT WHAT MAKES THE AGENTS, SKILLS, HOOKS AND BINARIES
# LIVE: `deploy`'s pointer rewrite already did that for new sessions (#5019).
# It is still required: until it runs, new sessions get the new plugin with the
# old rules. An uninstalled plugin does not load at all, whatever the pointer names.
#
# ⛔ MEASURED 2026-08-16 (probe on #3322) — three CLI behaviours this recipe
# is built around, none of them documented accurately by `claude plugin
# --help`:
#   - `claude plugin update` re-points at an EXISTING cache version directory
#     without ever re-reading the payload the pointer names — content-blind,
#     exit 0, stale bytes.
#   - `claude plugin install` over an ALREADY-INSTALLED plugin no-ops
#     ("Plugin is already installed", exit 0, stale bytes, unchanged mtime)
#     even when the pointer names a different version.
#   - Only `uninstall` THEN `install` refreshes the CACHE's bytes. That is why this
#     recipe never calls `update`.
# `-s user` is pinned on every `claude plugin` subcommand below even though
# `install` and `uninstall` already default to it — explicit rather than
# relying on a CLI default that could change; the postcheck below reads
# ~/.claude/settings.json and installed_plugins.json for exactly this scope,
# so a silent default change would make the pin and the read disagree.
#
# Verification logic lives in scripts/activate_verify.py, not here, so the
# guard and the postcheck are the SAME code the sandbox end-to-end test in
# scripts/test-activate-sandbox.py drives — see that file's header for what
# it exercises and why it cannot exercise this recipe's real marketplace
# guard before the #3199 cutover.
activate:
    #!/usr/bin/env bash
    set -euo pipefail
    marketplace="mnemra"
    plugin="puck"
    home="${HOME:?HOME is not set — refusing to resolve the deploy/activate path}"
    # Same target/expected assertion as `deploy`, same reasoning, same
    # literal path — the guard just below depends on this being the one
    # location `deploy` writes to.
    target="$home/work/deploy"
    expected="$home/work/deploy"
    if [ -z "$target" ] || [ "$target" != "$expected" ]; then
      echo "REFUSING: activate target resolved to '$target', expected '$expected'." >&2
      exit 1
    fi

    # 1. GUARD FIRST — the single most important line in either recipe.
    #    Refuses unless the REGISTERED marketplace already resolves to
    #    $target. Pre-cutover it still points at this working repo, so
    #    without this an uninstall+install below would silently activate
    #    FROM THE REPO and report success — the exact false-green this whole
    #    design exists to remove. Reads installLocation from
    #    known_marketplaces.json specifically: MEASURED that source.path in
    #    that same file, and settings.json, both lose the resolution race
    #    and nothing reconciles a divergence.
    python3 scripts/activate_verify.py guard --marketplace "$marketplace" --expected-root "$target"

    # 2. PREFLIGHT — everything fallible runs BEFORE anything is
    #    uninstalled. Components are read at session start, so a session
    #    that starts between the uninstall and a FAILED install gets no
    #    puck at all, and nothing notices until a human does. Validating the
    #    manifest pointer, the payload, and the plugin manifest schema here
    #    keeps that class of failure from ever originating in a broken
    #    deploy root.
    version=$(python3 scripts/activate_verify.py preflight --deploy-root "$target" --plugin "$plugin" --field version)
    plugin_dir=$(python3 scripts/activate_verify.py preflight --deploy-root "$target" --plugin "$plugin" --field plugin-dir)
    # Validates the PLUGIN manifest AND the MARKETPLACE manifest — the two
    # are different files and a schema-invalid marketplace.json (well-formed
    # JSON, but not a valid marketplace manifest) passes the plugin-level
    # check, survives the uninstall below, and only fails at install, INSIDE
    # the non-atomic window this preflight block exists to keep failures out
    # of. `claude plugin validate` does evaluate the marketplace manifest
    # when pointed at the marketplace root (confirmed, independent review).
    claude plugin validate "$target"
    claude plugin validate "$plugin_dir"
    # ⛔ THE RULES SOURCE IS VALIDATED HERE, NOT AT THE COPY STEP — it must be
    # checked BEFORE anything is uninstalled, same as everything else in this
    # block. `activate` carries no opt-in removal gate — an ALLOW_REMOVALS-style
    # override that would normally catch a shrinking rule set (#3322 names the
    # omission as deliberate) — so this is its replacement for the worst case:
    # a rules/ directory that is missing or empty outright. Computed
    # once here and reused at step 5: recomputing after the copy step's own
    # `rm -f ~/.claude/rules/puck-*.md` would check the count AFTER the wipe
    # already happened, which is a refusal that reports the exact failure it
    # exists to prevent instead of preventing it.
    if [ ! -d "$plugin_dir/rules" ]; then
      echo "FAILED: $plugin_dir/rules does not exist — refusing to activate (would wipe the installed rule set)." >&2
      exit 1
    fi
    rules_src=$(find "$plugin_dir/rules" -name 'puck-*.md' | wc -l | tr -d ' ')
    if [ "$rules_src" -eq 0 ]; then
      echo "FAILED: deployed tree has ZERO puck-*.md rules under $plugin_dir/rules — refusing to activate (would wipe the installed rule set)." >&2
      exit 1
    fi
    echo "preflight ok: $plugin@$version at $plugin_dir ($rules_src rule(s) staged)"

    # 3. UNINSTALL THEN INSTALL — never `update`, per the measurements above.
    #    The window between these two calls is not atomic, and INSTALL below
    #    is the one point past which a failure is expensive — exactly why
    #    everything above ran first.
    #    ⛔ UNINSTALL FAILURE IS NOT FATAL, and this is deliberate: MEASURED
    #    (sandbox test, #3322 review) that `claude plugin uninstall` exits 1
    #    against a plugin that is not currently installed ("not found in
    #    installed plugins"). That is EXACTLY the state a previously FAILED
    #    install leaves — so treating this as fatal would make the
    #    operator's natural recovery move (re-run `just activate`) dead-end
    #    at the first step, forever, with no path out but manual surgery.
    #    Proceeding to install regardless is safe: the actual correctness
    #    gate is the postcheck below, not this exit code, and installing
    #    over a genuinely-uninstalled state is exactly what a fresh
    #    first-ever activate does too.
    claude plugin uninstall "$plugin@$marketplace" -s user -y \
      || echo "uninstall of $plugin@$marketplace reported non-zero (plugin may not currently be installed) — continuing to install" >&2
    if ! claude plugin install "$plugin@$marketplace" -s user -y; then
      echo "FAILED: install of $plugin@$marketplace did NOT succeed AFTER uninstall." >&2
      echo "  Every session now has NO puck plugin until this is fixed." >&2
      echo "  RECOVER with: claude plugin install $plugin@$marketplace -s user" >&2
      exit 1
    fi

    # 4. VERIFY FALSIFIABLY — an activate that installed nothing, installed
    #    stale bytes, or left the plugin disabled must not be able to report
    #    success. ⚠ This checks the CACHE and the installed record. No session
    #    loads agents, skills, hooks or binaries from the cache (#5019); the
    #    rules copied at step 5 are what depends on it.
    #      - cache identity: the cache tree the CLI says is installed must be
    #        byte-identical to $plugin_dir, catching both `update`'s
    #        content-blindness and `install`'s no-op-over-already-installed.
    #      - enabled: MEASURED that the round trip restores
    #        enabledPlugins[...] to true in every case tried, including from
    #        a deliberately disabled starting state — this assertion stays
    #        regardless, because fail-closed must not depend on a
    #        measurement staying true.
    #      - installed identity: the installPath ~/.claude itself records for
    #        scope user must NAME this version — checks what the system
    #        thinks is installed, not a path this script computed on its own.
    # ⛔ CAPTURED, NOT JUST RUN — postcheck's own stdout is echoed back
    # immediately (preserving live visibility of its "ok: ..." lines) and
    # ALSO parsed for the `cache_dir=` line it prints on success (F3, below).
    postcheck_out=$(python3 scripts/activate_verify.py postcheck --marketplace "$marketplace" --plugin "$plugin" \
      --version "$version" --plugin-dir "$plugin_dir" --scope user)
    echo "$postcheck_out"

    # 5. RULES — copied from the CACHE TREE the postcheck above just
    #    verified byte-identical to $plugin_dir, NOT by re-reading
    #    $plugin_dir a second time. `activate` has no mutual exclusion with
    #    either `deploy` or `deploy-prune`: `deploy` itself no longer prunes
    #    (#3538), but a concurrent `deploy-prune` in another worktree can
    #    still reclaim $plugin_dir between preflight and this step, and
    #    `find` would then fail AFTER the `rm -f` below — leaving the rule
    #    set empty. The cache is already proven equal to $plugin_dir at this
    #    point (the postcheck above), so reading from it instead costs
    #    nothing and removes that window entirely.
    #    ⛔ CACHE_DIR IS CONSUMED FROM POSTCHECK'S OWN OUTPUT, NEVER
    #    RECOMPUTED HERE. Independent review (F3, 2026-08-16) found this
    #    exact path built TWICE — once in bash, once in
    #    activate_verify.py's verify_cache_matches_payload — the same
    #    two-writers-can-disagree shape as §5, one layer up: if they ever
    #    diverged, rules would be copied from a tree that was NEVER
    #    verified. `postcheck`'s CLI now prints the directory it verified
    #    (scripts/activate_verify.py's cache_dir_for, the ONE place this
    #    path is computed) and the shell reads it back rather than
    #    reconstructing it — same discipline as `$home` below it: guarded
    #    or derived exactly once, never re-expanded.
    #    Delete only puck-*.md (context7.md is hand-placed and must survive),
    #    recopy, then check the counts match. $rules_src was validated
    #    non-zero back in PREFLIGHT, before anything below was uninstalled —
    #    see that step's comment for why the check has to live there and not
    #    here.
    cache_dir=$(echo "$postcheck_out" | sed -n 's/^cache_dir=//p')
    if [ -z "$cache_dir" ]; then
      echo "FAILED: postcheck succeeded but printed no cache_dir= line — cannot locate rules to copy." >&2
      exit 1
    fi
    mkdir -p ~/.claude/rules
    rm -f ~/.claude/rules/puck-*.md
    find "$cache_dir/rules" -name 'puck-*.md' -exec cp {} ~/.claude/rules/ \;
    n=$(find ~/.claude/rules -name 'puck-*.md' | wc -l | tr -d ' ')
    if [ "$n" != "$rules_src" ]; then
      echo "FAILED: $rules_src rule(s) expected (from preflight), $n installed to ~/.claude/rules" >&2
      echo "  RECOVER by re-running: find \"$cache_dir/rules\" -name 'puck-*.md' -exec cp {} ~/.claude/rules/ \\;" >&2
      exit 1
    fi
    echo "rules: $n installed to ~/.claude/rules (puck-*.md)"

    echo "activated: $plugin@$version cache matches the deployed payload, enabled, rules installed."
    echo "RESTART every session — a running one keeps its old definitions. (NOT verified"
    echo "here: which version a session runs — only that session shows it, after a restart.)"

# End-to-end test for `activate`'s guard + verification logic, against a
# DISPOSABLE sandbox marketplace registered with the real `claude` CLI. See
# scripts/test-activate-sandbox.py's header for exactly what it exercises,
# what it deliberately cannot (the guard's real happy path needs the #3199
# cutover), and the two absolute constraints it holds (never touches
# the real installed plugin, never bypasses the guard). Deliberately NOT a member of
# `ci-plugin` / `just ci` — see that recipe's own comment for why.
test-activate-sandbox:
    python3 scripts/test-activate-sandbox.py -v

# ─── Linux build image ───────────────────────────────────────────────────────
# The ONE build container (Peter's ruling: exactly one, rebuilt only when its
# Dockerfile or the pinned toolchain changes — never on every source change).
# Produces a statically linked musl `puck` binary; see docker/build/Dockerfile
# for what it carries and why. Never runs anything itself — it's a build
# environment, not a runtime artifact.
build-image: ci-preflight
    docker build -f docker/build/Dockerfile -t puck-build .

# Cross-compile a statically linked `puck` release binary for `target`
# (defaults to the host arch's musl triple) using the image from
# `just build-image`. Source is bind-mounted read-only; the cargo target dir
# is bind-mounted too so repeat runs reuse the build cache.
build-linux target=(if arch() == "aarch64" { "aarch64-unknown-linux-musl" } else { "x86_64-unknown-linux-musl" }): ci-preflight
    #!/usr/bin/env bash
    set -euo pipefail
    mkdir -p docker/build/.build/cargo-target
    docker run --rm \
        -v "{{ justfile_directory() }}":/repo:ro \
        -v "{{ justfile_directory() }}/docker/build/.build/cargo-target":/cargo-target \
        -w /repo \
        -e CARGO_TARGET_DIR=/cargo-target \
        puck-build \
        cargo build --release --locked -p puck --target {{ target }}
    echo "built: docker/build/.build/cargo-target/{{ target }}/release/puck"

# ─── Plugin testbed ──────────────────────────────────────────────────────────
# Container-based install test — see docker/testbed/README.md for the
# hazards this retires. Two SEPARATE images, never one: a throwaway
# official-Rust build that compiles a Linux binary and stages a plugin
# payload under docker/testbed/.build/, and docker/testbed/Dockerfile (no
# Rust toolchain, no cargo, no source tree) which only ever receives that
# payload as a COPY. A test image that can compile its own binary would test
# a path no adopter takes — an adopter receives a payload, they do not build
# one.
#
# Does NOT depend on stage-plugin, but copies the staged
# plugin/.claude-plugin/plugin.json, so run `just stage-plugin` first. The binary
# is rebuilt from the mounted source on each run. Only the
# assembled payload/ is cleared before each run — cargo-target/ is the
# mounted cargo cache from the docker run below and must survive across
# runs, or every build is cold.
#
# `platform` defaults to the host arch for build speed and is overridable
# (`just test-plugin linux/amd64`) — CI will likely want linux/amd64
# explicitly. A multi-arch payload (more than one binary) is not built; this
# targets a single arch per run.
test-plugin platform=(if arch() == "aarch64" { "linux/arm64" } else { "linux/amd64" }): ci-preflight
    #!/usr/bin/env bash
    set -euo pipefail
    rm -rf docker/testbed/.build/payload
    mkdir -p docker/testbed/.build/cargo-target docker/testbed/.build/payload/.claude-plugin docker/testbed/.build/payload/plugin/.claude-plugin docker/testbed/.build/payload/plugin/bin
    docker run --rm --platform {{ platform }} \
        -v "{{ justfile_directory() }}":/repo:ro \
        -v "{{ justfile_directory() }}/docker/testbed/.build/cargo-target":/cargo-target \
        -w /repo \
        -e CARGO_TARGET_DIR=/cargo-target \
        rust:bookworm \
        cargo build --release --locked -p puck
    cp docker/testbed/.build/cargo-target/release/puck docker/testbed/.build/payload/plugin/bin/puck
    cp .claude-plugin/marketplace.json docker/testbed/.build/payload/.claude-plugin/marketplace.json
    cp plugin/.claude-plugin/plugin.json docker/testbed/.build/payload/plugin/.claude-plugin/plugin.json
    docker build --platform {{ platform }} -f docker/testbed/Dockerfile -t puck-testbed .
    docker run --rm --platform {{ platform }} puck-testbed sh -c 'which puck && puck --version && claude --version'

# ─── Hooks ───────────────────────────────────────────────────────────────────
# Turns on the pre-commit and commit-msg secret checks for this clone. The value is read back with
# the hooks' own byte-exact reader and judged by the same check the suites use: a bare
# `$(git config --get ...)` strips trailing newlines, so a value of `.githooks` plus a newline would
# read as installed while git ran no hook.
install-hooks:
    #!/usr/bin/env bash
    set -euo pipefail
    REALGIT=$(command -v git)
    . .githooks/hooks-path.sh
    git config core.hooksPath .githooks
    hooks_path_read .
    hooks_path_ok "$hp" "" || { echo "install-hooks: core.hooksPath reads '$hp', expected .githooks" >&2; exit 1; }
    echo "install-hooks: core.hooksPath = .githooks"

# Auto-format all Rust source files.
fmt:
    cargo fmt --all

# Run the full test suite.
test: ci-preflight
    cargo test --workspace
