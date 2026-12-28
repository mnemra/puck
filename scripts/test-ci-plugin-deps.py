#!/usr/bin/env python3
"""test-ci-plugin-deps — structural pin: `ci-plugin` (and the recipe
described in the justfile as "what ci-plugin runs, split out": `validate`)
must depend on `stage-plugin` as a PRIOR dependency — one
`just` runs BEFORE the recipe's own body, not an `&&` (post) dependency,
which `just` runs AFTER it (#3291, faces 1 and 3). ⛔ MEASURED (Warden
review): a naive "is `stage-plugin` anywhere in `dependencies`" version of
this test passes on `ci-plugin: && stage-plugin` — every check in the body
still reads whatever `plugin/` was stale before the run, reopening face 1
silently while this test reports green. See
`recipe_dependency_names`'s own docstring for the fix (`just --dump`'s
per-recipe `priors` count, which slices `dependencies` down to the prior
subset).

⛔ WHY A STRUCTURAL TEST RATHER THAN A BEHAVIOURAL ONE HERE. The behavioural
reproduction for faces 1/3 — edit a source SKILL.md without staging, run
`just ci-plugin`, watch it report green over the stale copy staged earlier —
needs a real `cargo build` to (re)produce `plugin/bin/*` and the SBOM each
time it is exercised, which is exactly the "at most one cargo/rustc/test
process tree at a time" constraint this suite is not free to spend twice.
This checks the STRUCTURE that makes that reproduction impossible instead:
parse the justfile's own dependency graph (`just --dump --dump-format json`
— no build, no cargo, just a parse) and assert both recipes depend on
`stage-plugin`. The full behavioural loop (stale source -> false green ->
fix -> true red) was checked
by hand rather than wired here, for the same reason.

Uses THIS repo's own justfile on disk, not a copied fixture: `just --dump`
resolves relative to cwd, and copying the justfile elsewhere would lose that
without buying anything — `--dump` never executes a recipe's shebang body, so
there is nothing hermetic to gain by isolating it from the real file.

⚠ POSITIVE CONTROL. Before `stage-plugin` was wired in as a dependency
(#3291), this test failed for the right reason — `ci-plugin`'s dependency
list was empty. `just --dump` takes no justfile argument that isolates it
from cwd, so re-confirming this against the OLD justfile means checking out
the commit before the `stage-plugin` dependency was added into a scratch
copy.
"""

from __future__ import annotations

import difflib
import json
import re
import shlex
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

from harness_bounds import HARNESS_WALL_CLOCK_SECONDS

REPO_ROOT = Path(__file__).resolve().parent.parent
STAGING_GATED_RECIPES = ("ci-plugin", "validate")
# #4574: `ci` asks scripts/ci_skip.py, then calls `just ci-full`, which holds the whole
# gate. A skip check may only ever make `ci` run LESS by saying SKIPPED; the chain it
# falls through to must keep every check `ci` reached before the split.
CI_BODY = [
    "#!/usr/bin/env bash",
    "set -euo pipefail",
    "if python3 scripts/ci_skip.py; then",
    "    exit 0",
    "fi",
    "just ci-full",
    "./plugin/bin/puck floor check",
    "sh scripts/check-hooks-installed.sh",
    'echo "just ci: gates green; secret-scan HELD"',
]
CI_FULL_PRIORS = ("ci-preflight", "ci-rust", "ci-repo", "ci-plugin", "verify-smoke")

# R-20 (#4814, T8): the gate runs under a fixture HOME. `ci-repo` and `ci-rust` are
# shebang recipes that make a fixture directory, remove it by a `trap` on EXIT, and set
# HOME to it on the line of each built-`puck` command and of `cargo test` only, so
# `cargo build` keeps the runner's HOME. `puck floor check` runs under the runner's own
# HOME (R-19 exempts it; a fixture HOME would hide the runner's git config from it), so
# `ci` keeps pinning it as exactly FLOOR_LINE, with no HOME.
FLOOR_LINE = "./plugin/bin/puck floor check"
# R-20 criterion 2's grep, over the recipe bodies instead of the file's line numbers (G-4).
PUCK_LINE = re.compile(r"(target/release|plugin/bin)/puck [a-z]+ [a-z-]+")
FIXTURE_ASSIGN = 'HOME="$fixture"'
CI_REPO_PUCK_LINES = 9

# R-20: `ci-repo` and `ci-rust` are pinned EXACTLY, as `ci` is by CI_BODY, so no unlisted shape
# (an `|| exit 0`, an ERR trap, `shopt -u -o errexit`, a swapped `cargo test` target) passes by not
# being on a denylist. Comment lines are not code and are not pinned. The token checks in
# `fixture_home_findings` stay as diagnostics that name what differs.
FIXTURE_SETUP = [
    "set -euo pipefail",
    "fixture=$(mktemp -d)",
    "trap 'rm -rf \"$fixture\"' EXIT",
    'mkdir -p "$fixture/.config/puck"',
    ': > "$fixture/brain.db"',
    "printf '[database]\\npath = \"%s/brain.db\"\\n' \"$fixture\" > \"$fixture/.config/puck/brain.toml\"",
]
CI_REPO_BODY = [
    "#!/usr/bin/env bash",
    *FIXTURE_SETUP,
    "cargo build --release -p check-scratch-clean",
    "./target/release/check-scratch-clean --repo-root .",
    "cargo build --release -p puck",
    *[
        f'{FIXTURE_ASSIGN} ./target/release/puck {rest}'
        for rest in (
            "canon check-records --canon-root plugin-public/canon --repo-root . --min-records 1",
            "skill check-limits --repo-root . --min-skills-per-root 1",
            "skill check-markers --repo-root . --min-skills-per-root 1",
            "plugin check-frontmatter --repo-root . --min-agents 1 --min-skills 1 --min-commands 1",
            "plugin check-skeleton --repo-root . --min-agents 1 --min-skills 1 --min-commands 1",
            "plugin check-roster --repo-root . --min-agents 1 --min-skills 1 --min-commands 1",
            "plugin check-preload --repo-root . --min-agents 1 --min-skills 1 --min-commands 1 --expect-refusing canon-review",
            "plugin check-collisions --repo-root . --min-agents 1 --min-skills 1 --min-commands 1",
            "plugin check-readonly-agents --repo-root . --min-agents 1 --min-skills 1 --min-commands 1",
        )
    ],
    "sh .githooks/test-pre-commit.sh --no-install-check",
    "sh .githooks/test-commit-msg.sh --no-install-check",
    "python3 scripts/test-hook-edge.py",
    "python3 scripts/test-check-hooks-installed.py",
]
# The number `ci-rust-hosted` requires to be ignored at run time; the justfile holds the same
# literal. The source holds fewer attributes: one inside a test macro covers each of its cases.
HOSTED_IGNORED = 171
HOSTED_MARKS = 113
IGNORE_ATTR = '#[cfg_attr(feature = "no-real-brain", ignore = "needs a real brain")]'
# `_ci-rust` holds the lines `ci-rust` (full) and `ci-rust-hosted` share.
CI_RUST_BODY = [
    "#!/usr/bin/env bash",
    "set -euo pipefail",
    'case "$form" in',
    'full) features="" ;;',
    f'hosted) features="--features puck/no-real-brain"; declared={HOSTED_IGNORED} ;;',
    '*) echo "_ci-rust: unknown form \'$form\'" >&2; exit 2 ;;',
    "esac",
    *FIXTURE_SETUP[1:],
    'cargo_home="${CARGO_HOME:-$HOME/.cargo}"',
    'rustup_home="${RUSTUP_HOME:-$HOME/.rustup}"',
    'runner_home="$HOME"',
    "cargo fmt --all --check",
    "cargo clippy --workspace --all-targets -- -D warnings",
    f'env -u BRAIN_DB_PATH -u BRAIN_DOCS_ROOT {FIXTURE_ASSIGN} CARGO_HOME="$cargo_home" RUSTUP_HOME="$rustup_home" PUCK_RUNNER_HOME="$runner_home" cargo test --workspace $features 2>&1 | tee "$fixture/test.log"',
    'if [ "$form" = full ]; then',
    "cargo deny check",
    "else",
    'ignored=$(awk \'/ \\.\\.\\. ignored, needs a real brain$/ { n++ } END { print n+0 }\' "$fixture/test.log")',
    'echo "NOT RUN: $ignored tests that need a real brain, which is built from its own repository and a hosted runner has no checkout of. Each is listed above as ignored."',
    'echo "NOT RUN: cargo deny check (the CI deny job runs it)."',
    'if [ "$ignored" != "$declared" ]; then',
    'echo "ci-rust-hosted: $ignored tests ignored for want of a real brain, declared $declared" >&2',
    "exit 1",
    "fi",
    "fi",
]
EXACT_BODIES = {"ci-repo": CI_REPO_BODY, "_ci-rust": CI_RUST_BODY}
# `just`'s own view of the two public recipes: no body, and exactly these prior dependencies.
CI_RUST_CALLERS = {"ci-rust": "full", "ci-rust-hosted": "hosted"}


def recipe_dependency_names(dump: dict, recipe: str) -> set[str]:
    """Names of `recipe`'s PRIOR dependencies only — the ones `just` runs
    BEFORE the recipe's own body, per `dump["recipes"][recipe]["priors"]`.
    `dependencies` also holds `&&` (post) dependencies, which run AFTER the
    body — a `stage-plugin` wired in as `ci-plugin: && stage-plugin` would
    satisfy a naive "is it anywhere in dependencies" check while every check
    in `ci-plugin`'s own body still read whatever `plugin/` was stale before
    the run, reopening face 1 silently. Slicing to `[:priors]` is what makes
    this test actually assert "runs first", not just "is listed"."""
    r = dump["recipes"][recipe]
    return {dep["recipe"] for dep in r["dependencies"][: r["priors"]]}


def recipe_lines(dump: dict, recipe: str) -> list[str]:
    """Each body line as text, a non-text fragment (a `{{ ... }}` interpolation, whose value
    `just` computes before the shell sees the line) rendered as `<expr>`, never dropped: a
    dropped fragment lets `just ci-full{{" || true"}}` read as `just ci-full`."""
    return ["".join(f if isinstance(f, str) else "<expr>" for f in line) for line in dump["recipes"][recipe]["body"]]


# The recipes whose bodies are pinned exactly, and so must carry nothing `just` adds around a body.
PINNED_RECIPES = ("ci", "ci-repo", "_ci-rust")
# Settings that put an environment variable (`HOME` among them) into a recipe from outside it.
ENV_SETTINGS = {"export": False, "dotenv_load": False, "dotenv_filename": None, "dotenv_path": None, "dotenv_command": []}


def channel_findings(dump: dict) -> list[str]:
    """An allowlist over the channels `just` has besides a body's text, run before any comment
    filtering: for each pinned recipe, no body line holds a non-text fragment (a comment line's
    `{{ ... }}` still runs, and can inject a line), and no attributes (`[script(..)]`,
    `[working-directory(..)]`, `[env(..)]`), no parameters (`$HOME=..` exports), and a shebang;
    and no top-level exported assignment, `set export` or `set dotenv-load`."""
    found: list[str] = []
    for name in PINNED_RECIPES:
        r = dump["recipes"].get(name)
        if r is None:
            continue
        for i, line in enumerate(r["body"]):
            if any(not isinstance(f, str) for f in line):
                found.append(f"{name}: body line {i} holds an interpolation (a non-text fragment): {line!r}")
        if r["attributes"]:
            found.append(f"{name}: carries attributes {r['attributes']!r}, want none")
        # `_ci-rust` takes `form`, exported and with no default, so no environment can fill it.
        want_params = [("form", True, None)] if name == "_ci-rust" else []
        got_params = [(p["name"], p["export"], p["default"]) for p in r["parameters"]]
        if got_params != want_params:
            found.append(f"{name}: takes parameters {got_params}, want {want_params}")
        if r["shebang"] is not True:
            found.append(f"{name}: is not a shebang recipe")
    for key, want in ENV_SETTINGS.items():
        if dump["settings"].get(key) != want:
            found.append(f"settings: `{key}` is {dump['settings'].get(key)!r}, want {want!r}")
    for key, assignment in dump["assignments"].items():
        if assignment.get("export"):
            found.append(f"assignment `{key}` is exported to every recipe")
    return found


def code_lines(dump: dict, recipe: str) -> list[str]:
    """The recipe's lines without shell comments (the shebang line is kept)."""
    return [
        l for l in recipe_lines(dump, recipe) if l.startswith("#!") or not l.strip().startswith("#")
    ]


def leading_env(line: str) -> tuple[dict[str, str], set[str], list[str]]:
    """Tokenises a recipe line with `shlex` (quotes removed) and reads what precedes the command:
    `env`, `-u NAME` unsets and `NAME=value` assignments. Returns (assignments, unsets, the
    command's tokens)."""
    tokens = shlex.split(line, comments=True)
    assigns: dict[str, str] = {}
    unset: set[str] = set()
    i = 0
    while i < len(tokens):
        tok = tokens[i]
        if tok == "env":
            i += 1
        elif tok == "-u" and i + 1 < len(tokens):
            unset.add(tokens[i + 1])
            i += 2
        elif re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*=.*", tok):
            name, _, value = tok.partition("=")
            assigns[name] = value
            i += 1
        else:
            break
    return assigns, unset, tokens[i:]


def hosted_form_findings(dump: dict) -> list[str]:
    """`ci-rust` passes `full` and `ci-rust-hosted` passes `hosted`, as literals; nothing
    else reaches the reduced form, by dependency or by body line."""
    found: list[str] = []
    for name, r in sorted(dump["recipes"].items()):
        calls = [(d["recipe"], d["arguments"]) for d in r["dependencies"]]
        if name in CI_RUST_CALLERS:
            want = [("ci-preflight", []), ("_ci-rust", [CI_RUST_CALLERS[name]])]
            if calls != want or r["priors"] != 2 or r["body"] or r["parameters"] or r["attributes"]:
                found.append(f"{name}: want no body and prior dependencies {want}; found {calls}, body {r['body']!r}")
        elif any(dep in ("_ci-rust", "ci-rust-hosted") for dep, _ in calls):
            found.append(f"{name}: depends on {calls}; only {sorted(CI_RUST_CALLERS)} may reach _ci-rust")
        if name != "_ci-rust":
            for line in code_lines(dump, name):
                if re.search(r"_ci-rust|ci-rust-hosted|no-real-brain", line):
                    found.append(f"{name}: a body line reaches the reduced form: {line.strip()}")
    for name in CI_RUST_CALLERS:
        if name not in dump["recipes"]:
            found.append(f"{name}: recipe does not exist in the justfile")
    return found


def feature_findings() -> list[str]:
    """The feature is off unless a command line names it, and the set of tests it ignores is
    the declared size."""
    found: list[str] = []
    marked = 0
    for manifest in sorted(REPO_ROOT.glob("*/*/Cargo.toml")):
        data = tomllib.loads(manifest.read_text())
        features = data.get("features", {})
        if any("no-real-brain" in v for v in features.values()):
            found.append(f"{manifest.relative_to(REPO_ROOT)}: a feature enables `no-real-brain`")
        for table in ("dependencies", "dev-dependencies", "build-dependencies"):
            for dep, spec in data.get(table, {}).items():
                if isinstance(spec, dict) and "no-real-brain" in spec.get("features", []):
                    found.append(f"{manifest.relative_to(REPO_ROOT)}: `{dep}` enables `no-real-brain`")
    for source in sorted(REPO_ROOT.glob("cmd/*/tests/**/*.rs")):
        for line in source.read_text().splitlines():
            if "no-real-brain" in line:
                if line.strip() == IGNORE_ATTR:
                    marked += 1
                else:
                    found.append(f"{source.relative_to(REPO_ROOT)}: uses `no-real-brain` in another shape: {line.strip()}")
    if marked != HOSTED_MARKS:
        found.append(f"{marked} `no-real-brain` attributes on tests, declared {HOSTED_MARKS}")
    return found


def fixture_home_findings(dump: dict) -> list[str]:
    """R-20 criterion 2 over a `just --dump` of a justfile: the line set, then the shape
    of `ci-repo` and `ci-rust`. Keyed on the recipe body, not on line numbers."""
    found: list[str] = []
    for recipe in ("ci", "ci-repo", "_ci-rust"):
        if recipe not in dump["recipes"]:
            return [f"{recipe}: recipe does not exist in the justfile"]

    found.extend(channel_findings(dump))
    found.extend(hosted_form_findings(dump))
    # `ci`'s whole body, exactly: dropping `set -e` or making the skip unconditional keeps `ci`
    # reaching ci-full on paper while the gate quietly stops gating.
    if recipe_lines(dump, "ci") != CI_BODY:
        found.append(f"ci: body is not the pinned skip-then-ci-full shape (#4574). Found: {recipe_lines(dump, 'ci')}")

    # The line set: the floor line in `ci`, `ci-repo`'s nine checks, and no other recipe.
    for name in sorted(dump["recipes"]):
        hits = [l.strip() for l in code_lines(dump, name) if PUCK_LINE.search(l)]
        if name == "ci":
            if hits != [FLOOR_LINE]:
                found.append(f"ci: built-puck lines are {hits}, want exactly [{FLOOR_LINE!r}]")
        elif name == "ci-repo":
            if len(hits) != CI_REPO_PUCK_LINES:
                found.append(f"ci-repo: {len(hits)} built-puck lines, want {CI_REPO_PUCK_LINES}")
        elif hits:
            found.append(f"{name}: built-puck lines outside the pinned set: {hits}")

    for recipe, want in EXACT_BODIES.items():
        got = [l.strip() if not l.startswith("#!") else l for l in code_lines(dump, recipe)]
        for tag, i1, i2, j1, j2 in difflib.SequenceMatcher(None, want, got, autojunk=False).get_opcodes():
            if tag != "equal":
                found.append(
                    f"{recipe}: body differs from the pinned body at code line {i1}: "
                    f"want [{' ⏎ '.join(want[i1:i2])}], found [{' ⏎ '.join(got[j1:j2])}]"
                )

    for recipe in ("ci-repo", "_ci-rust"):
        lines = code_lines(dump, recipe)
        if not lines or not lines[0].startswith("#!") or "bash" not in lines[0]:
            found.append(f"{recipe}: not a bash shebang recipe (first line {lines[:1]})")
        # `set -euo pipefail` is the first code line after the shebang, and nothing in the
        # body turns it off or swallows a failure.
        if len(lines) < 2 or lines[1].strip() != "set -euo pipefail":
            found.append(f"{recipe}: `set -euo pipefail` is not the first code line after the shebang")
        for l in lines[1:]:
            st = l.strip()
            if st.startswith("set +") or re.search(r"\|\|\s*(true|:)\s*$", st) or st.startswith("!"):
                found.append(f"{recipe}: a line swallows or disables failure: {st}")
        traps = [l for l in lines if l.strip().startswith("trap ") and l.rstrip().endswith("EXIT")]
        if not any("rm -rf" in l and "$fixture" in l for l in traps):
            found.append(f"{recipe}: no `trap` on EXIT removing the fixture directory")
        stripped = [l.strip() for l in lines]
        required = {
            "ci-repo": [
                "cargo build --release -p check-scratch-clean",
                "./target/release/check-scratch-clean --repo-root .",
                "cargo build --release -p puck",
            ],
            "_ci-rust": [
                "cargo fmt --all --check",
                "cargo clippy --workspace --all-targets -- -D warnings",
                "cargo deny check",
            ],
        }[recipe]
        for want in required:
            if want not in stripped:
                found.append(f"{recipe}: the line `{want}` is missing")
        spawns = [l for l in lines if PUCK_LINE.search(l)] if recipe == "ci-repo" else [
            l for l in lines if re.search(r"\bcargo test\b", l)
        ]
        if not spawns:
            found.append(f"{recipe}: no line to pin HOME on")
        for l in spawns:
            assigns, unset, command = leading_env(l)
            if assigns.get("HOME") != "$fixture":
                found.append(f"{recipe}: HOME is not `$fixture` among the leading assignments of `{l.strip()}`")
            if recipe == "_ci-rust":
                for var in ("CARGO_HOME", "RUSTUP_HOME", "PUCK_RUNNER_HOME"):
                    if var not in assigns:
                        found.append(f"_ci-rust: `cargo test` line lacks {var}=")
                for var in ("BRAIN_DB_PATH", "BRAIN_DOCS_ROOT"):
                    if var not in unset:
                        found.append(f"_ci-rust: `cargo test` line does not `env -u {var}`")
                if command[:2] != ["cargo", "test"]:
                    found.append(f"_ci-rust: the command after the assignments is {command[:2]}, not `cargo test`")
        # HOME is assigned on the spawn lines and nowhere else: not on `cargo build`, not on
        # `cargo clippy`, not by an `export` or a bare assignment before them.
        for l in lines:
            if l in spawns:
                continue
            if re.search(r"(?<![A-Za-z0-9_])HOME=", l) or re.search(r"\bexport\s+HOME\b", l):
                found.append(f"{recipe}: HOME is assigned off the spawn lines: {l.strip()}")
    return found


def dump_text(justfile: Path) -> dict | None:
    proc = subprocess.run(
        ["just", "--justfile", str(justfile), "--working-directory", str(REPO_ROOT), "--dump", "--dump-format", "json"],
        capture_output=True,
        text=True,
        check=False,
        timeout=HARNESS_WALL_CLOCK_SECONDS,
    )
    return json.loads(proc.stdout) if proc.returncode == 0 else None


# Seeded justfile copies (R-20): (label, recipe or None for the whole file, old text, new text, a
# substring the pin's findings must contain). Each `old` occurs exactly once in its region; a seed
# that does not apply is a finding. The substring names the finding the seed is for: a seed that
# trips only some OTHER finding fails, so the loop cannot pass on "any finding at all". A seed aimed
# at the exact-body pin is keyed on EXACT, the pin's own wording, never on its own mutated text.
# Seeds are read by `just --dump` only; none is ever executed.
EXACT = "body differs from the pinned body"
HOME_ASSIGN = FIXTURE_ASSIGN
SEEDS = (
    ("ci-repo `canon` line without HOME", "ci-repo", f"{HOME_ASSIGN} ./target/release/puck canon check-records", "./target/release/puck canon check-records", "puck canon check-records"),
    ("`cargo test` line without HOME", "_ci-rust", f"-u BRAIN_DOCS_ROOT {HOME_ASSIGN} ", "-u BRAIN_DOCS_ROOT ", "cargo test --workspace"),
    ("ci-repo body without a trap", "ci-repo", "    trap 'rm -rf \"$fixture\"' EXIT\n", "", "no `trap` on EXIT"),
    ("PUCK_RUNNER_HOME in HOME's place", "_ci-rust", f'{HOME_ASSIGN} CARGO_HOME', 'PUCK_RUNNER_HOME="$fixture" CARGO_HOME', 'PUCK_RUNNER_HOME="$fixture" CARGO_HOME'),
    ("export HOME before cargo build", "ci-repo", "    cargo build --release -p check-scratch-clean\n", f'    export {HOME_ASSIGN}\n    cargo build --release -p check-scratch-clean\n', "export HOME"),
    ("HOME on cargo clippy", "_ci-rust", "    cargo clippy", f"    {HOME_ASSIGN} cargo clippy", f"{HOME_ASSIGN} cargo clippy"),
    ("ci-repo without set -e", "ci-repo", "    set -euo pipefail\n", "", "set -euo pipefail"),
    ("ci-rust with set +e", "_ci-rust", "    set -euo pipefail\n", "    set -euo pipefail\n    set +e\n", "set +e"),
    ("`|| exit 0` on cargo fmt", "_ci-rust", "    cargo fmt --all --check\n", "    cargo fmt --all --check || exit 0\n", EXACT),
    ("`|| true # note` on clippy", "_ci-rust", "-- -D warnings\n", "-- -D warnings || true # note\n", EXACT),
    ("`trap 'exit 0' ERR`", "_ci-rust", "    cargo fmt --all --check\n", "    trap 'exit 0' ERR\n    cargo fmt --all --check\n", EXACT),
    ("an EXIT trap that exits 0", "_ci-rust", "trap 'rm -rf \"$fixture\"' EXIT", "trap 'rm -rf \"$fixture\"; exit 0' EXIT", EXACT),
    ("`shopt -u -o errexit`", "_ci-rust", "    cargo fmt --all --check\n", "    shopt -u -o errexit\n    cargo fmt --all --check\n", EXACT),
    ("`cargo test -p puck` for --workspace", "_ci-rust", "cargo test --workspace", "cargo test -p puck", EXACT),
    ("HOME unset again by `env -u HOME`", "ci-repo", f"{HOME_ASSIGN} ./target/release/puck skill check-limits", f"{HOME_ASSIGN} env -u HOME ./target/release/puck skill check-limits", EXACT),
    ("`-u BRAIN_DB_PATH` dropped", "_ci-rust", "env -u BRAIN_DB_PATH -u BRAIN_DOCS_ROOT", "env -u BRAIN_DOCS_ROOT", "env -u BRAIN_DB_PATH"),
    ("`cargo deny check` dropped", "_ci-rust", "\n        cargo deny check", "", "cargo deny check"),
    # Lines only the exact pin covers, deleted (the opcode `delete`, not `replace`/`insert`).
    ("`runner_home=` line deleted", "_ci-rust", '    runner_home="$HOME"\n', "", EXACT),
    ("the DS-2 printf line deleted", "ci-repo", "    printf '[database]\\npath = \"%s/brain.db\"\\n' \"$fixture\" > \"$fixture/.config/puck/brain.toml\"\n", "", EXACT),
    ("the empty-database line deleted", "ci-repo", '    : > "$fixture/brain.db"\n', "", EXACT),
    # Channels `just` has besides a body's text (all refused by the allowlist, not by a shape seed).
    ("interpolation appended to clippy", "_ci-rust", "-- -D warnings\n", '-- -D warnings{{" || true"}}\n', "holds an interpolation"),
    ("interpolation opening cargo fmt", "_ci-rust", "    cargo fmt --all --check\n", '    {{"exit 0 #"}}cargo fmt --all --check\n', "holds an interpolation"),
    ("newline interpolation on a comment line", "_ci-rust", "    cargo fmt --all --check\n", '    # note {{"\\nexit 0"}}\n    cargo fmt --all --check\n', "holds an interpolation"),
    ("env() interpolation on cargo test", "_ci-rust", "cargo test --workspace", 'cargo test --workspace {{env("CI_TEST_FILTER","")}}', "holds an interpolation"),
    ("`[script(\"true\")]` above ci-repo", "ci-repo", "ci-repo: ci-preflight\n", '[script("true")]\nci-repo: ci-preflight\n', "carries attributes"),
    ("`[working-directory]` above ci-rust", "_ci-rust", "_ci-rust $form: ci-preflight\n", '[working-directory("/tmp")]\n_ci-rust $form: ci-preflight\n', "carries attributes"),
    ("`[env(\"HOME\", ..)]` above ci-rust", "_ci-rust", "_ci-rust $form: ci-preflight\n", '[env("HOME", "/tmp/x")]\n_ci-rust $form: ci-preflight\n', "carries attributes"),
    ("a `$HOME` parameter on _ci-rust", "_ci-rust", "_ci-rust $form: ci-preflight\n", '_ci-rust $form $HOME="/tmp/x": ci-preflight\n', "takes parameters"),
    ("a default for `form`", "_ci-rust", "_ci-rust $form: ci-preflight\n", '_ci-rust $form="hosted": ci-preflight\n', "takes parameters"),
    ("`ci-rust` passing hosted", "ci-rust", '(_ci-rust "full")', '(_ci-rust "hosted")', "ci-rust: want no body"),
    ("`ci-full` reaching the hosted recipe", "ci-full", "ci-preflight ci-rust ci-repo", "ci-preflight ci-rust ci-rust-hosted ci-repo", "may reach _ci-rust"),
    ("the full arm taking the feature", "_ci-rust", 'full) features="" ;;', 'full) features="--features puck/no-real-brain" ;;', EXACT),
    ("`features` read from the environment", "_ci-rust", 'full) features="" ;;', 'full) features="${features:-}" ;;', EXACT),
    ("the declared count not compared", "_ci-rust", '[ "$ignored" != "$declared" ]', "false", EXACT),
    ("an exported HOME assignment", None, "# Justfile for puck", 'export HOME := "/tmp/x"\n# Justfile for puck', "is exported to every recipe"),
    ("`set export`", None, "# Justfile for puck", "set export\n# Justfile for puck", "`export` is True"),
    ("`set dotenv-load`", None, "# Justfile for puck", "set dotenv-load\n# Justfile for puck", "`dotenv_load` is True"),
    ("interpolation after `just ci-full` in ci", "ci", "just ci-full\n", 'just ci-full{{" || true"}}\n', "holds an interpolation"),
    ("ci without set -e", "ci", "    set -euo pipefail\n", "", "skip-then-ci-full"),
)


def seed_region(text: str, recipe: str | None) -> tuple[int, int]:
    """The span of the justfile a seed's `old` is searched in: the recipe's header through its
    last body line, or the whole file for a seed on a top-level item."""
    if recipe is None:
        return 0, len(text)
    start = re.search(rf"\n{re.escape(recipe)}[: ]", text).start()
    return start, text.index("\n\n", start + 1)


def seeded_copy_findings() -> list[str]:
    """Runs every seed in SEEDS against a copy of the justfile: each must fail the pin with a
    finding holding its named substring. The unmutated copy is the control (a pin that fails
    everything proves nothing)."""
    text = (REPO_ROOT / "justfile").read_text()
    found: list[str] = []
    with tempfile.TemporaryDirectory() as tmp:
        control = Path(tmp) / "control"
        control.write_text(text)
        d = dump_text(control)
        if d is None:
            return ["seeded copies: `just --dump` failed on the unmutated copy"]
        if fixture_home_findings(d):
            found.append(f"seeded control: the unmutated copy fails the pin: {fixture_home_findings(d)}")
        for n, (label, recipe, old, new, expected) in enumerate(SEEDS):
            start, end = seed_region(text, recipe)
            body = text[start:end]
            if body.count(old) != 1:
                found.append(f"seeded copy `{label}`: its anchor occurs {body.count(old)} times in {recipe or 'the justfile'}, not once")
                continue
            path = Path(tmp) / f"seed-{n}"
            path.write_text(text[:start] + body.replace(old, new, 1) + text[end:])
            d = dump_text(path)
            if d is None:
                found.append(f"seeded copy `{label}`: `just --dump` failed on the copy")
                continue
            got = fixture_home_findings(d)
            if not got:
                found.append(f"seeded copy `{label}` passed the pin; it must fail")
            elif not any(expected in line for line in got):
                found.append(f"seeded copy `{label}` failed, but no finding holds {expected!r}: {got}")
    return found


def main() -> int:
    proc = subprocess.run(
        ["just", "--dump", "--dump-format", "json"],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        check=False,
        timeout=HARNESS_WALL_CLOCK_SECONDS,
    )
    if proc.returncode != 0:
        print(f"test-ci-plugin-deps: `just --dump` failed: {proc.stderr.strip()}", file=sys.stderr)
        return 1

    dump = json.loads(proc.stdout)
    failures: list[str] = []
    for recipe in STAGING_GATED_RECIPES:
        if recipe not in dump["recipes"]:
            failures.append(f"{recipe}: recipe does not exist in the justfile")
            continue
        deps = recipe_dependency_names(dump, recipe)
        if "stage-plugin" not in deps:
            failures.append(
                f"{recipe}: `stage-plugin` must be a prior (not `&&`) dependency — it can "
                f"read a stale or absent plugin/ otherwise (#3291). Prior dependencies "
                f"found: {sorted(deps) or '(none)'}"
            )

    if "ci" not in dump["recipes"] or "ci-full" not in dump["recipes"]:
        failures.append("ci / ci-full: recipe does not exist in the justfile")
    else:
        # `ci`'s own body pin (and its channel check) runs in fixture_home_findings, so the
        # seeds below reach it.
        missing = sorted(set(CI_FULL_PRIORS) - recipe_dependency_names(dump, "ci-full"))
        if missing:
            failures.append(f"ci-full: prior dependencies missing {missing}; `ci` would enforce less than it did")

    failures.extend(fixture_home_findings(dump))
    failures.extend(seeded_copy_findings())
    failures.extend(feature_findings())

    if failures:
        print("test-ci-plugin-deps: FAILED", file=sys.stderr)
        for f in failures:
            print(f"  - {f}", file=sys.stderr)
        return 1

    print(f"test-ci-plugin-deps: {', '.join(STAGING_GATED_RECIPES)} all depend on stage-plugin")
    return 0


if __name__ == "__main__":
    sys.exit(main())
