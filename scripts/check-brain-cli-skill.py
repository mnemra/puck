#!/usr/bin/env python3
"""check-brain-cli-skill — the brain-cli skill drifts from the live binary with
no error and no signal (#3321). This makes "the skill matches the binary" a
CHECKED claim instead of a hand-verified one that re-drifts on the next flag.

⛔ WHY BOTH DIRECTIONS. The incident that opened #3321: task groups (#3319)
landed as a new TOP-LEVEL subcommand and nothing noticed the skill never
mentioned it — a documented<-binary gap, not a documented->binary one. A
checker that only asserts "every flag the skill mentions exists" is
one-directional and would have stayed green through that exact incident. So
this script runs two checks:

  1. FLAG EXISTENCE (documented -> binary). Every `--flag` inside a fenced
     ```bash block in the skill must exist on the specific `brain <path>`
     node the surrounding command line resolves to. Catches a renamed,
     removed, or never-existed flag (e.g. `record-metrics --cost`, which the
     skill claimed for months and the binary never had).
  2. TOP-LEVEL RECONCILIATION (binary -> documented). The full set of
     top-level `brain --help` subcommands must equal the set the skill
     documents UNION the set it explicitly lists as omitted in
     <not-yet-covered>. Anything else is a silent gap — a subcommand that
     landed and nothing wrote about it, or an omission note for something
     that no longer exists. This is `puck-trustworthy-signal`'s opt-out
     polarity: enumerate the exclusions so an omission fails loud, rather
     than trying to keep a positive list of "things covered" in sync by
     hand. Deliberately NOT extended below top level — the sub-subcommand
     surface (`skill-run capture create`, ...) is a maintenance tax with no
     matching risk; landing a new leaf under an already-documented parent
     command is a much smaller-blast-radius miss than an entire undocumented
     top-level noun.

⛔ EVERY FILE OF THE SKILL IS READ, NOT JUST SKILL.md (#3784; precondition of
the 2026-09-14 split ruling, #3546 D6). The skill is a core SKILL.md plus
references/*.md, and both checks above range over the union. Reading only
SKILL.md would let every fence in a reference drift unchecked while the gate
stayed green — coverage narrowing with no signal, the class
`puck-trustworthy-signal` forbids — and would turn the top-level
reconciliation red for commands documented only in a reference, tempting
someone to list them as "omitted" and make the omission list lie. So the
skill directory is walked opt-out (every file is read; nothing is
enumerated as included) and it FAILS CLOSED:
  - a file that cannot be read, or is not valid UTF-8, is a failure, never a
    skip; so is a symlink or a non-.md file (it would not be checked);
  - a `references/<name>.md` that SKILL.md names but that does not exist is a
    failure (the read an agent is told to make would find nothing);
  - a reference file SKILL.md never names is a failure (no agent is told to
    read it, so whatever it documents is unreachable);
  - a non-bash fence with `brain` anywhere on a line (`$ brain …` included)
    is a failure (the flag check would skip it silently);
  - a fence still open at end of file is a failure. Fences are parsed line by
    line — ``` and ~~~ alike — so an inline ``` in prose cannot desync them;
  - an unreadable subdirectory is a failure (rglob would skip it silently),
    and so is a binary that cannot be executed.

⚠ FENCED ```bash BLOCKS ARE THE ONLY CHECKED SURFACE. Prose outside a fence
(including inline `--code` spans and the <common-mistakes> / <not-yet-covered>
bullet lists) is never parsed for flags — that is deliberate, not a gap: it is
what lets the skill say "`record-metrics` never accepts `--cost`" in prose
without the checker choking on its own correction. Keep any "X does not
exist" example OUTSIDE a fence for exactly this reason.

⚠ Full-line AND trailing `#` comments inside a fence are stripped before
parsing. A docstring comment mentioning `--help` or `--type` in passing must
not fire the gate on itself.

⚠ Enum VALUES are never checked, only flag names and subcommand paths.
`dispatch event --type` is a confirmed case where the binary's own --help
text is stale (7 of 9 values) while the skill's prose is correct — checking
values would fail on the side that is RIGHT.
"""

from __future__ import annotations

import os
import re
import subprocess
import sys
from pathlib import Path

from harness_bounds import HARNESS_WALL_CLOCK_SECONDS

REPO_ROOT = Path(__file__).resolve().parent.parent
PLUGIN_ROOT = REPO_ROOT / "plugin"
BINARY = PLUGIN_ROOT / "bin" / "brain"
SKILL_DIR = PLUGIN_ROOT / "skills" / "brain-cli"
SKILL_FILE = "SKILL.md"

# Fences are found line by line (see `parse_fences`), never by a regex over the
# whole text: an unanchored pattern pairs an inline ``` in prose with the next
# real fence and desyncs every fence after it — measured passing a bogus flag
# at rc 0. Opener: ``` or ~~~ (3+) after ANY leading whitespace, then an info
# string. Closer: the same character, at least as long, nothing after it.
# ⚠ Any indent, not CommonMark's 0-3: a fence inside a list item sits at 4+
# spaces, and a 0-3 limit stopped seeing it as a fence, so its lines went
# unchecked (measured: rc 0 on a bogus flag). Over-matching is the safe
# direction — a spurious opener with no closer already fails loudly.
FENCE_OPEN_RE = re.compile(r"^[ \t]*(`{3,}|~{3,})(.*)$")
FENCE_CLOSE_RE = re.compile(r"^[ \t]*(`{3,}|~{3,})[ \t]*$")
# A reference SKILL.md tells the agent to read, e.g. `references/carrier.md`.
REFERENCE_NAME_RE = re.compile(r"references/([A-Za-z0-9][A-Za-z0-9._/-]*\.md)")
COMMANDS_HEADER_RE = re.compile(r"^Commands:\s*$", re.MULTILINE)
OPTIONS_HEADER_RE = re.compile(r"^Options:\s*$", re.MULTILINE)
SUBCOMMAND_LINE_RE = re.compile(r"^  (\S+)")
FLAG_LINE_RE = re.compile(r"^\s{2,}(--[a-zA-Z][a-zA-Z0-9-]*)")
FLAG_TOKEN_RE = re.compile(r"^--[a-zA-Z][a-zA-Z0-9-]*$")
NOT_YET_COVERED_RE = re.compile(
    r"<not-yet-covered>(.*?)</not-yet-covered>", re.DOTALL
)
OMITTED_BULLET_RE = re.compile(r"^- `([a-z][a-z-]*)`", re.MULTILINE)

ALWAYS_ALLOWED_FLAGS = {"--help"}


class Node:
    """One resolved point in the clap command tree (root, or any subcommand
    path). `subs` is empty for a leaf action; `flags` always includes at
    least --db/--help since every node in this CLI inherits --db."""

    def __init__(self) -> None:
        self.subs: dict[str, "Node"] = {}
        self.flags: set[str] = set()


class HelpHung(Exception):
    """`--help` did not return inside the hang bound. A hung binary is a
    verdict (red); it is raised distinctly so it is never mistaken for a
    parse problem, and never retried."""


def run_help(
    path_words: list[str],
    binary: Path | None = None,
    timeout: float = HARNESS_WALL_CLOCK_SECONDS,
) -> str:
    # ⛔ The bound is a HANG tripwire, not a latency assertion (#3811): it was
    # a fixed 15 s and went red under machine load on a binary that answers in
    # ms. See scripts/harness_bounds.py. `binary`/`timeout` are parameters so
    # the seeded hang test (scripts/test-check-brain-cli-skill.py) drives the
    # real code against a stand-in that never answers.
    cmd = [str(binary or BINARY), *path_words, "--help"]
    try:
        result = subprocess.run(
            cmd, capture_output=True, text=True, timeout=timeout
        )
    except subprocess.TimeoutExpired as exc:
        raise HelpHung(
            f"`{' '.join(cmd)}` produced no result within {timeout:g}s — "
            f"{timeout:g} s bound exceeded; treated as a hang"
        ) from exc
    return result.stdout


def build_node(path_words: list[str], binary: Path | None = None) -> Node:
    node = Node()
    help_text = run_help(path_words, binary=binary)

    commands_match = COMMANDS_HEADER_RE.search(help_text)
    options_match = OPTIONS_HEADER_RE.search(help_text)

    if commands_match:
        commands_end = options_match.start() if options_match else len(help_text)
        commands_block = help_text[commands_match.end() : commands_end]
        for line in commands_block.splitlines():
            m = SUBCOMMAND_LINE_RE.match(line)
            if not m:
                continue
            name = m.group(1)
            if name == "help":
                continue  # clap auto-adds this; not a real node to recurse into
            node.subs[name] = build_node([*path_words, name], binary)

    if options_match:
        options_block = help_text[options_match.end() :]
        for line in options_block.splitlines():
            m = FLAG_LINE_RE.match(line)
            if m:
                node.flags.add(m.group(1))

    node.flags |= ALWAYS_ALLOWED_FLAGS
    return node


def strip_comments(block: str) -> list[str]:
    """Drop full-line `#...` comments and truncate trailing ` #...` comments.
    Safe here because no fenced example in this skill puts a literal `#`
    inside a quoted value."""
    kept = []
    for raw_line in block.splitlines():
        stripped = raw_line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        hash_idx = raw_line.find(" #")
        if hash_idx != -1:
            raw_line = raw_line[:hash_idx]
        kept.append(raw_line.rstrip())
    return kept


def join_continuations(lines: list[str]) -> list[str]:
    logical: list[str] = []
    buf = ""
    for line in lines:
        if buf:
            line = line.strip()
        if line.rstrip().endswith("\\"):
            buf += line.rstrip()[:-1] + " "
        else:
            buf += line
            logical.append(buf.strip())
            buf = ""
    if buf.strip():
        logical.append(buf.strip())
    return logical


def parse_fences(text: str) -> tuple[list[tuple[str, str]], list[str]]:
    """Split `text` into fenced blocks with a line-by-line state machine.

    Returns ([(language, body)], problems). `language` is the first word of
    the info string ("" when there is none). A fence still open at EOF is a
    problem, never silently dropped: its contents would go unchecked."""
    fences: list[tuple[str, str]] = []
    problems: list[str] = []
    marker = ""
    language = ""
    opened_at = 0
    body: list[str] = []
    for lineno, line in enumerate(text.splitlines(), 1):
        if not marker:
            m = FENCE_OPEN_RE.match(line)
            if not m:
                continue
            info = m.group(2)
            if m.group(1)[0] == "`" and "`" in info:
                continue  # CommonMark: a backtick fence's info has no backtick
            marker = m.group(1)
            words = info.split()
            language = words[0] if words else ""
            opened_at = lineno
            body = []
            continue
        m = FENCE_CLOSE_RE.match(line)
        if m and m.group(1)[0] == marker[0] and len(m.group(1)) >= len(marker):
            fences.append((language, "\n".join(body) + "\n"))
            marker = ""
        else:
            body.append(line)
    if marker:
        problems.append(
            f"line {opened_at}: a {marker}{language} fence never closes — its "
            "contents would go unchecked"
        )
    return fences, problems


def parse_omitted(text: str) -> set[str]:
    block_match = NOT_YET_COVERED_RE.search(text)
    if not block_match:
        return set()
    return set(OMITTED_BULLET_RE.findall(block_match.group(1)))


def load_skill_files(skill_dir: Path) -> tuple[dict[str, str], list[str]]:
    """Read EVERY file under `skill_dir`, keyed by its path relative to it.

    Fails closed: anything that cannot be read, decoded or checked is a
    problem, never a skip. Returns (texts, problems); any problem makes the
    run red."""
    texts: dict[str, str] = {}
    problems: list[str] = []
    skill_md = skill_dir / SKILL_FILE
    if not skill_md.is_file():
        return texts, [f"no {SKILL_FILE} at {skill_md}"]

    # os.walk, not rglob: rglob skips an unreadable subdirectory silently, and
    # the error callback turns that skip into a problem.
    walk_errors: list[OSError] = []
    entries: list[Path] = []
    for dirpath, dirnames, filenames in os.walk(
        skill_dir, onerror=walk_errors.append, followlinks=False
    ):
        dirnames.sort()
        for name in dirnames:
            if (Path(dirpath) / name).is_symlink():
                entries.append(Path(dirpath) / name)  # reported below
        entries.extend(Path(dirpath) / name for name in sorted(filenames))
    for exc in walk_errors:
        where = exc.filename if exc.filename is not None else skill_dir
        problems.append(f"cannot read directory {where}: {exc.strerror or exc}")

    for path in entries:
        rel = path.relative_to(skill_dir).as_posix()
        if path.is_symlink():
            problems.append(f"{rel}: a symlink — not followed, so not checked")
            continue
        if not path.is_file():
            problems.append(f"{rel}: not a regular file — not checked")
            continue
        if path.suffix != ".md":
            problems.append(f"{rel}: not a .md file — nothing here checks it")
            continue
        try:
            texts[rel] = path.read_bytes().decode("utf-8")
        except OSError as exc:
            problems.append(f"{rel}: unreadable ({exc})")
        except UnicodeDecodeError as exc:
            problems.append(f"{rel}: not valid UTF-8 ({exc.reason} at byte {exc.start})")

    if SKILL_FILE not in texts:
        return texts, problems or [f"{SKILL_FILE} did not read"]

    named = {f"references/{n}" for n in REFERENCE_NAME_RE.findall(texts[SKILL_FILE])}
    for rel in sorted(named - set(texts)):
        if not any(p.startswith(f"{rel}:") for p in problems):
            problems.append(
                f"{SKILL_FILE} names `{rel}` but no such file exists — the read "
                "an agent is told to make would find nothing"
            )
    for rel in sorted(set(texts) - named - {SKILL_FILE}):
        problems.append(
            f"{rel} is never named in {SKILL_FILE} — no agent is told to read "
            "it, so what it documents is unreachable"
        )
    return texts, problems


def main() -> int:
    return run(SKILL_DIR, BINARY)


def run(skill_dir: Path, binary: Path) -> int:
    if not binary.is_file():
        print(f"check-brain-cli-skill: no binary at {binary} — run `just stage-plugin` first")
        return 1

    texts, problems = load_skill_files(skill_dir)
    if problems:
        print(f"check-brain-cli-skill: {len(problems)} problem(s) reading {skill_dir}:")
        for p in problems:
            print(f"  - {p}")
        return 1

    bash_fences: list[tuple[str, str]] = []
    for rel, text in texts.items():
        fences, fence_problems = parse_fences(text)
        problems.extend(f"{rel}: {p}" for p in fence_problems)
        for lang, body in fences:
            if lang == "bash":
                bash_fences.append((rel, body))
                continue
            # Raw lines, not comment-stripped: in a console fence `# brain …`
            # is a root prompt, and `$ brain …` must be caught too.
            for line in body.splitlines():
                if "brain" in line.split():
                    problems.append(
                        f"{rel}: a ```{lang} fence holds `{line.strip()}` — "
                        "only ```bash fences are flag-checked; make it ```bash"
                    )
                    break
    if problems:
        print(f"check-brain-cli-skill: {len(problems)} problem(s) in the fences of {skill_dir}:")
        for p in problems:
            print(f"  - {p}")
        return 1

    if not bash_fences:
        # Fail, never pass, on an empty target set — the fence marker moving
        # or the files emptying out must not read as "nothing to check".
        print(
            "check-brain-cli-skill: no ```bash fenced blocks found in "
            f"{skill_dir} — refusing to report success on an empty target set"
        )
        return 1

    try:
        root = build_node([], binary)
    except HelpHung as exc:
        print(f"check-brain-cli-skill: {exc}")
        return 1
    except OSError as exc:
        # e.g. a binary without the execute bit: closed either way, but say why.
        print(f"check-brain-cli-skill: cannot run {binary}: {exc}")
        return 1

    invocations_checked = 0
    documented_top_level: set[str] = set()

    for rel, fence in bash_fences:
        stripped_lines = strip_comments(fence)
        for logical_line in join_continuations(stripped_lines):
            logical_line = logical_line.replace("[", " ").replace("]", " ")
            tokens = logical_line.split()
            if not tokens or tokens[0] != "brain":
                continue

            invocations_checked += 1
            node = root
            path: list[str] = []
            idx = 1
            while idx < len(tokens) and tokens[idx] in node.subs:
                path.append(tokens[idx])
                node = node.subs[tokens[idx]]
                idx += 1

            if not path:
                problems.append(
                    f"{rel}: unrecognized top-level subcommand in `{logical_line}` — "
                    f"'{tokens[1] if len(tokens) > 1 else ''}' does not match any "
                    "`brain --help` command"
                )
                continue

            documented_top_level.add(path[0])

            for tok in tokens[idx:]:
                if FLAG_TOKEN_RE.match(tok) and tok not in node.flags:
                    problems.append(
                        f"{rel}: flag '{tok}' not found on `brain {' '.join(path)}` "
                        f"(from line: `{logical_line}`)"
                    )

    omitted: set[str] = set()
    for text in texts.values():
        omitted |= parse_omitted(text)
    live_top_level = set(root.subs.keys()) - {"help"}

    missing = live_top_level - (documented_top_level | omitted)
    if missing:
        problems.append(
            "top-level subcommand(s) exist in the binary but are neither "
            f"documented nor listed in <not-yet-covered>: {sorted(missing)} — "
            "this is the exact class of miss that opened #3321 (task groups "
            "landed and nothing noticed)"
        )

    stale_omissions = omitted - live_top_level
    if stale_omissions:
        problems.append(
            f"<not-yet-covered> names subcommand(s) that no longer exist in the "
            f"binary: {sorted(stale_omissions)} — the omission list itself has drifted"
        )

    overlap = documented_top_level & omitted
    if overlap:
        problems.append(
            f"subcommand(s) both documented AND listed as omitted: {sorted(overlap)}"
        )

    if problems:
        print(f"check-brain-cli-skill: {len(problems)} problem(s) found:")
        for p in problems:
            print(f"  - {p}")
        return 1

    print(
        f"check-brain-cli-skill: {invocations_checked} invocation(s) OK across "
        f"{len(texts)} file(s), "
        f"{len(live_top_level)} top-level subcommand(s) reconciled "
        f"({len(documented_top_level)} documented + {len(omitted)} stated-omitted)"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
