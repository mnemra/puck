#!/usr/bin/env python3
"""check-uv-no-config — a BEST-EFFORT lint: prescribed uv commands in plugin prose carry `--no-config`.

⚠ A lint, not a guarantee. It catches the common shapes and says so when it fails; a green run does not
prove every uv command in the plugin is fenced. Shapes it still lets through, by construction:
  * an indented block is read as prose: only ``` and ~~~ fences are recognised as code;
  * a global option whose value is a separate token (`uv --directory tests lock ...`) passes unflagged:
    the match does not skip a value, so the command is not seen at all;
  * every subcommand other than the five checked is OUTSIDE the lint: `uvx`, `uv tool run`,
    `uv pip install`, `uv venv`, `uv add`, `uv sync`;
  * `--no-config` appearing after a positional, as an argument to the script uv runs;
  * `--no-config` named elsewhere in the same sentence or backtick span, as prose;
  * an allowance (ALLOWED_MENTIONS) covers EVERY identical mention in its file, not one line.

WHY IT EXISTS. uv reads `uv.toml` and `[tool.uv]` from the working directory and its parents unless
`--no-config` is passed. Measured on uv 0.13.7 (#4831): `uv python install` without it let a repo's
`python-downloads-json-url` substitute an interpreter into the SHARED uv store; `uv lock` without it followed a
repo `uv.toml` index and the later run honoured what the lock recorded. Each review round found one more
subcommand written without the flag.

WHAT IT CHECKS. In `plugin-public/**/*.md` and `plugin-private/**/*.md` (not canon items), each `uv run`,
`uv lock`, `uv python install`, `uv python find` and `uv tool install` (global uv flags before the
subcommand, whitespace and newlines between the words are crossed) must carry `--no-config`, and each
`uv python install` must also carry `--no-bin` (without it uv writes `~/.local/bin/python3.12`, which shadows on
PATH). The command is the text from `uv` to the next backtick or blank line (inside a fence, to the end of the
line), cut at `&&`, `||`, `;`, `|`, `$(`, `)` and `#`; only its own tokens count. Project-mode `uv add` and
`uv sync` use the repository's config on purpose and are not checked.

THE ALLOWANCE LIST IS ALLOWED_MENTIONS, EXACT BY (path, normalised command text). Prose that names a command as
a thing NOT to do, or names `uv run` as a bare noun, cannot carry a flag. A new mention fails until it is added
here, visibly; an entry that matches nothing also fails, so a stale allowance cannot hide.

Exit 0 clean, 1 on any hit or stale allowance, 2 when the tree is unreadable or scans zero files.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

SCAN_DIRS = ("plugin-public", "plugin-private")
# Canon items quote what a rule says, not a command a reader runs.
EXCLUDE_PREFIXES = ("plugin-public/canon/",)

COMMAND = re.compile(
    r"\buv\s+(?:-{1,2}\S+\s+)*(run|lock|python\s+install|python\s+find|tool\s+install)\b"
)
SEGMENT_SPLIT = re.compile(r"&&|\|\||;|\||\$\(|\)")
WINDOW_CAP = 240

# (path, normalised command text) -> why it may lack the flag.
ALLOWED_MENTIONS: dict[tuple[str, str], str] = {
    ("plugin-public/skills/python-use/SKILL.md", "uv run"): "names the subcommand as a noun",
    ("plugin-public/skills/bdd/references/python.md", "uv run"): "names uv as the only route, against bare pip",
    ("plugin-public/skills/bdd/references/python.md", "uv run --script"): "a shebang form named NOT to use",
    ("plugin-public/skills/python-review/SKILL.md", "uv run ..."): "names how a suite ran, for the report",
}


def norm(text: str) -> str:
    return " ".join(text.split())


def fenced_lines(lines: list[str]) -> set[int]:
    """Zero-based indexes of lines inside a ``` or ~~~ fence, fence lines included."""
    out: set[int] = set()
    marker = ""
    for i, line in enumerate(lines):
        stripped = line.lstrip()
        if not marker and stripped.startswith(("```", "~~~")):
            marker = stripped[:3]
            out.add(i)
        elif marker:
            out.add(i)
            if stripped.startswith(marker):
                marker = ""
    return out


def commands(text: str):
    """Yield (line_number, subcommand, command_text) for each uv command in `text`."""
    fenced = fenced_lines(text.splitlines())
    for m in COMMAND.finditer(text):
        lineno = text.count("\n", 0, m.start())
        if lineno in fenced:
            end = text.find("\n", m.start())
            end = len(text) if end == -1 else end
        else:
            ends = [len(text), m.start() + WINDOW_CAP]
            for stop in ("`", "\n\n"):
                at = text.find(stop, m.end())
                if at != -1:
                    ends.append(at)
            end = min(ends)
        segment = SEGMENT_SPLIT.split(text[m.start():end], maxsplit=1)[0].split("#", 1)[0]
        yield lineno + 1, re.sub(r"\s+", " ", m.group(1)), norm(segment)


def violations(subcommand: str, cmd: str) -> list[str]:
    tokens = cmd.split()
    found = []
    if "--no-config" not in tokens:
        found.append("lacks --no-config")
    if subcommand == "python install" and "--no-bin" not in tokens:
        found.append("lacks --no-bin")
    return found


def scan(root: Path, allowed: dict[tuple[str, str], str]) -> tuple[list[str], int, set[tuple[str, str]]]:
    problems: list[str] = []
    scanned = 0
    used: set[tuple[str, str]] = set()
    for d in SCAN_DIRS:
        for path in sorted((root / d).rglob("*.md")):
            rel = path.relative_to(root).as_posix()
            if rel.startswith(EXCLUDE_PREFIXES):
                continue
            scanned += 1
            for lineno, sub, cmd in commands(path.read_text(encoding="utf-8")):
                bad = violations(sub, cmd)
                if not bad:
                    continue
                if (rel, cmd) in allowed:
                    used.add((rel, cmd))
                    continue
                problems.append(f"{rel}:{lineno}: `{cmd}` {', '.join(bad)}")
    return problems, scanned, used


def main(argv: list[str], allowed: dict[tuple[str, str], str] | None = None) -> int:
    allowed = ALLOWED_MENTIONS if allowed is None else allowed
    root = Path(argv[1]) if len(argv) > 1 else Path(__file__).resolve().parent.parent
    try:
        problems, scanned, used = scan(root, allowed)
    except (OSError, ValueError) as e:
        print(f"check-uv-no-config: cannot read tree: {e}", file=sys.stderr)
        return 2
    if scanned == 0:
        print("check-uv-no-config: scanned 0 files — wrong root?", file=sys.stderr)
        return 2
    for key in sorted(set(allowed) - used):
        problems.append(f"{key[0]}: stale allowance for `{key[1]}` matches nothing")
    for p in problems:
        print(p)
    if problems:
        print(f"check-uv-no-config: FAIL, {len(problems)} problem(s) over {scanned} file(s)")
        return 1
    print(f"check-uv-no-config: OK, {scanned} file(s), {len(used)} allowed mention(s)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
