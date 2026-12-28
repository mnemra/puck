#!/usr/bin/env python3
"""test-end-session — text checks for `plugin-public/commands/end-session.md` (#4129, R8).

WHAT THIS PROVES, AND WHAT IT DOES NOT. It proves the text EXISTS: the words R8 asks the
command to carry are in the file, in the places R8 puts them. It does not prove a lead reading
that file follows it. R8 is all prose, labelled unenforced; the mechanism is R6's verdict line
(`cmd/puck/hook_close.rs`), and this script is no part of it. A green here means "the sentences
are on the page", nothing more. (Spec `docs/specs/2026-11-03-subagent-state.md`, R8 and its
single criterion.)

THE CLOSING SENTENCE IS READ FROM CODE AND HELD NOWHERE ELSE. `CLOSING_SENTENCE` is defined once,
in `cmd/puck/hook_close.rs`; this script extracts it from there on every run, so the command's
text and the hook's match cannot drift apart without this going red. It keeps no copy: the
instrument self-tests below use a made-up sentinel line of their own, not the real sentence.
If the constant cannot be read (the file or the definition is absent, or it is not a plain
string literal) the script fails; it does not fall back to a copy.

WHAT IT CHECKS on the real file (spec R8 (a) to (d), each a tagged problem):
  step0-heading        a `**0.` step exists, before `**1. Read the tree.**`      R8 (a)
  step0:ListAgents     that region names `ListAgents`                            R8 (a)
  step0:wait           ... and `*wait*`, the default disposition                 R8 (a)
  step0:stop           ... and `*stop*`                                          R8 (a)
  step0:unenforced     ... and the word `unenforced` (the no-launch rule's label) R8 (a)
  step9:naming         step 9 no longer says `name it in DANGLING WORK`          R8 (b)
  step11:sentence      the closing sentence appears after the `**11.` heading    R8 (c)
  must-never:report    the must-never list holds `will report to the next session` R8 (d)
  tools:ListAgents     `allowed-tools` carries `ListAgents`                      R8 (d)
  tools:TaskStop       `allowed-tools` does NOT carry `TaskStop`: least authority only (under
                       auto mode the prompt in front of a kill likely does not exist, so no
                       claim is made that it stays)                              R8 (d)
and the lead's rulings on the text (the word stems are an inference about the wording):
  step11:no-stoppable-claim, must-never:no-stoppable-claim   the claim #4129 was filed about:
                       the closing step and the must-never list each name `stoppable` or
                       `safe to stop` (R8 (c), (d); the task's own quote); not that the
                       sentence is a prohibition
  desc:stoppable, heading:stoppable   the description and the heading do not promise a
                       stoppable state
  step0:stop-discards  the *stop* limb says a stop discards what the agent has not written or reported
  step0:stop-asks-user  a stop goes to the user naming what is lost, unless the user said they are shutting down
  step0:gate-exemption   steps 3 and 7's own gate runs are exempt from "launch no agent or job"
  step0:reads-verdict    step 0 does not tell the lead to read the verdict line (`systemMessage`
                       reaches the user, not the lead)
and, for the structure those checks lean on: `anchor:*` problems when `**1. Read the tree.**`,
`**9.`, `**10.`, `**11.`, the must-never heading or the `allowed-tools` line is missing.

NOT checked (named so the gap is not read as coverage): that the sentence is the LAST line of a
closing message, alone; that the command makes no stoppable claim; that each running agent gets
a disposition; that step 11 stays the last writing step. Those are behaviours of a lead.

INSTRUMENT SELF-TESTS. A check that cannot fail is not a check, so every case below builds a
sentinel text that passes, asserts it passes, then removes or adds one thing and asserts the
named problem appears. Each mutation asserts it CHANGED the text first (a mutation that finds
nothing to remove would otherwise "pass" vacuously). The same mutations then run against the
real file, when the real file is green, and against a copy of the code's constant.

`TEST_END_SESSION_ROOT` overrides the repository root (default: this script's parent), the way
`CHECK_PROJECT_HOOKS_ROOT` does for its sibling, so the whole script can be exercised against a
fixture tree.
"""

from __future__ import annotations

import os
import re
import sys
from pathlib import Path

REPO_ROOT = Path(os.environ.get("TEST_END_SESSION_ROOT") or Path(__file__).resolve().parent.parent)
COMMAND = REPO_ROOT / "plugin-public" / "commands" / "end-session.md"
HOOK_CLOSE = REPO_ROOT / "cmd" / "puck" / "hook_close.rs"

STEP1 = "**1. Read the tree.**"
NAMING = "name it in DANGLING WORK"
WILL_REPORT = "will report to the next session"

# `const CLOSING_SENTENCE: &str = "...";`, optionally `pub`/`pub(crate)`, optionally `&'static str`,
# the literal on the same or the following lines. A raw string, `concat!` or a non-literal
# initialiser does not match and fails the script: ask for a plain literal, do not teach this about more.
CONSTANT_RE = re.compile(
    r"(?:pub(?:\([a-z]+\))?\s+)?const\s+CLOSING_SENTENCE\s*:\s*&\s*(?:'static\s+)?str\s*=\s*\"((?:[^\"\\]|\\.)*)\"\s*;"
)

# The two stems of the claim #4129 was filed about: "stoppable" (R8 (c), (d)) and "safe to stop"
# (the task's quote, outcome 4).
STOP_CLAIM = re.compile(r"stoppable|safe to stop", re.IGNORECASE)

FAILURES = 0
CASES = 0


def read_constant(rust: str) -> str | None:
    found = CONSTANT_RE.findall(rust)
    if len(found) != 1:
        return None
    raw = found[0]
    # Only the escapes a one-line English sentence could carry.
    return raw.replace('\\"', '"').replace("\\'", "'").replace("\\\\", "\\")


def split_frontmatter(md: str) -> tuple[str, str]:
    """(frontmatter text, body text). No frontmatter gives ("", md)."""
    lines = md.split("\n")
    if not lines or lines[0].strip() != "---":
        return "", md
    for i in range(1, len(lines)):
        if lines[i].strip() == "---":
            return "\n".join(lines[1:i]), "\n".join(lines[i + 1 :])
    return "", md


def allowed_tools(front: str) -> list[str] | None:
    for line in front.split("\n"):
        m = re.match(r"allowed-tools\s*:\s*(.*)$", line)
        if m:
            return [t.strip() for t in m.group(1).split(",") if t.strip()]
    return None


def find_heading(body: str, number: int) -> int | None:
    m = re.search(rf"^\*\*{number}\.", body, re.MULTILINE)
    return m.start() if m else None


def check_text(md: str, sentence: str) -> list[str]:
    """The tagged problems in one copy of the command's text. Empty means every check passed."""
    problems: list[str] = []
    front, body = split_frontmatter(md)

    tools = allowed_tools(front)
    if tools is None:
        problems.append("anchor:allowed-tools line missing")
    else:
        if "ListAgents" not in tools:
            problems.append("tools:ListAgents allowed-tools does not carry ListAgents (R8 (d))")
        if "TaskStop" in tools:
            problems.append("tools:TaskStop allowed-tools carries TaskStop; the close holds the least authority it needs (R8 (d))")

    desc = re.search(r"^description\s*:\s*(.*)$", front, re.MULTILINE)
    if desc and STOP_CLAIM.search(desc.group(1)):
        problems.append("desc:stoppable the command's description promises a stoppable state (lead's ruling)")
    h1 = re.search(r"^#\s+(.*)$", body, re.MULTILINE)
    if h1 and STOP_CLAIM.search(h1.group(1)):
        problems.append("heading:stoppable the command's heading promises a stoppable state (lead's ruling)")

    i1 = body.find(STEP1)
    i9 = find_heading(body, 9)
    i10 = find_heading(body, 10)
    i11 = find_heading(body, 11)
    if i1 < 0:
        problems.append(f"anchor:{STEP1} missing")
    if i9 is None:
        problems.append("anchor:**9. missing")
    if i10 is None:
        problems.append("anchor:**10. missing")
    if i11 is None:
        problems.append("anchor:**11. missing")
    never = re.search(r"^##\s+.*must never.*$", body, re.MULTILINE | re.IGNORECASE)
    if never is None:
        problems.append("anchor:the must-never heading missing")

    if i1 >= 0:
        pre = body[:i1]
        if not re.search(r"^\*\*0\.", pre, re.MULTILINE):
            problems.append("step0-heading no `**0.` step before step 1 (R8 (a))")
        if "ListAgents" not in pre:
            problems.append("step0:ListAgents `ListAgents` not named before step 1 (R8 (a))")
        if "*wait*" not in pre:
            problems.append("step0:wait `*wait*` not named before step 1 (R8 (a))")
        if "*stop*" not in pre:
            problems.append("step0:stop `*stop*` not named before step 1 (R8 (a))")
        if "unenforced" not in pre:
            problems.append("step0:unenforced `unenforced` not named before step 1 (R8 (a))")

    if i9 is not None and i10 is not None:
        if i9 < i10:
            if NAMING in body[i9:i10]:
                problems.append(f"step9:naming step 9 still says `{NAMING}`; naming is no disposition for a running agent (R8 (b))")
        else:
            # Steps 9 and 10 swapped: the step 9 slice would be empty or wrong, so the naming check
            # would silently skip. Fail on the anchor instead.
            problems.append("anchor:steps 9 and 10 are out of order")

    if i11 is not None and sentence not in body[i11:]:
        problems.append("step11:sentence the closing sentence is not present after the `**11.` heading (R8 (c))")

    # #4129's claim: the close never says it is safe to stop. R8 (c) "the closing message makes no
    # stoppable claim" and R8 (d) "the must-never list bars the close calling itself stoppable"; the
    # task's own words are "safe to stop". Anchored on those stems, present in the closing step
    # and in the must-never list. (Not checked: that the sentence is a prohibition.)
    if i11 is not None:
        end11 = never.start() if never is not None and never.start() > i11 else len(body)
        if not STOP_CLAIM.search(body[i11:end11]):
            problems.append("step11:no-stoppable-claim the closing step does not name `stoppable` or `safe to stop` (R8 (c))")
    if never is not None:
        if not STOP_CLAIM.search(body[never.start() :]):
            problems.append("must-never:no-stoppable-claim the must-never list does not name `stoppable` or `safe to stop` (R8 (d))")
        if WILL_REPORT not in body[never.start() :]:
            problems.append(f"must-never:report the must-never list lacks `{WILL_REPORT}` (R8 (d))")

    # The lead's rulings on step 0's text. The words are stems of the lead's own phrasing, an
    # inference about the wording the command will use: discard / written / reported / lost /
    # shutting down / exempt / steps 3 and 7.
    if i1 >= 0:
        pre = body[:i1]
        low = pre.lower()
        if not ("discard" in low and "written" in low and "reported" in low):
            problems.append("step0:stop-discards the *stop* limb does not say a stop discards what the agent has not written or reported")
        if not ("lost" in low and "shutting down" in low):
            problems.append("step0:stop-asks-user a stop must go to the user naming what is lost, unless the user already said they are shutting down")
        if not ("exempt" in low and re.search(r"steps?\s+3\b", low) and re.search(r"\b7\b", low)):
            problems.append("step0:gate-exemption steps 3 and 7's own gate runs are not exempted from `launch no agent or job`")
        if re.search(r"read[^.]*verdict", low):
            problems.append("step0:reads-verdict step 0 tells the lead to read the verdict line; systemMessage reaches the user, not the lead")
    return problems


# ─── the sentinel text: a copy of the command's shape that passes, built here ───


def sentinel_md(sentence: str) -> str:
    return (
        "---\n"
        "name: end-session\n"
        "description: Close out a session\n"
        "allowed-tools: Bash, Read, Write, Edit, Glob, Grep, Skill, ListAgents\n"
        "---\n\n"
        "# Close out the session\n\n"
        "**0. Read what runs.** From here launch no agent or job unless the user asks (unenforced);\n"
        "the gate runs of steps 3 and 7 are exempt.\n"
        "Read `ListAgents`. Give each one a disposition: *wait*, the default, or *stop*.\n"
        "A *stop* discards anything the agent has not written or reported, so it goes to the user\n"
        "naming what is lost, unless the user already said they are shutting down.\n\n"
        f"{STEP1} git status.\n\n"
        "**9. Check for work you started and never read.** Read every finished result now.\n\n"
        "**10. Reconcile the tasks you touched.**\n\n"
        f"**11. Write the carrier, last.** Make no claim that the session is stoppable or safe to stop. The closing message ends with:\n\n{sentence}\n\n"
        "## What this command must never do\n\n"
        "- Call the close stoppable, or say it is safe to stop.\n"
        f"- Claim that work {WILL_REPORT}.\n"
    )


def expect(name: str, ok: bool, detail: str = "") -> None:
    global FAILURES, CASES
    CASES += 1
    print(f"{'ok  ' if ok else 'FAIL'} {name}")
    if not ok:
        FAILURES += 1
        if detail:
            print(f"     {detail}")


def replace_region(text: str, start: int, end: int, old: str, new: str) -> str:
    return text[:start] + text[start:end].replace(old, new) + text[end:]


def mutations(base: str, sentence: str) -> list[tuple[str, str, str]]:
    """(case name, the tag the gate must raise, the mutated text). A mutation that does not change
    the text raises: it would have been a vacuous case."""
    front, body = split_frontmatter(base)
    i1 = base.find(STEP1)
    i9 = re.search(r"^\*\*9\.", base, re.MULTILINE)
    i10 = re.search(r"^\*\*10\.", base, re.MULTILINE)
    i11 = re.search(r"^\*\*11\.", base, re.MULTILINE)
    assert i1 >= 0 and i9 and i10 and i11, "base text lacks the structural anchors"
    fm_end = len(base) - len(body)  # the frontmatter is kept out of the "before step 1" region
    out: list[tuple[str, str, str]] = []

    def add(name: str, tag: str, text: str) -> None:
        if text == base:
            raise SystemExit(f"test-end-session: mutation {name!r} changed nothing: a vacuous case")
        out.append((name, tag, text))

    add("no ListAgents before step 1", "step0:ListAgents", replace_region(base, fm_end, i1, "ListAgents", "Xxxxxxxxxx"))
    add("no *wait* before step 1", "step0:wait", replace_region(base, fm_end, i1, "*wait*", "wait"))
    add("no *stop* before step 1", "step0:stop", replace_region(base, fm_end, i1, "*stop*", "stop"))
    add("no `unenforced` before step 1", "step0:unenforced", replace_region(base, fm_end, i1, "unenforced", "optional"))
    pre = base[fm_end:i1]
    stripped = re.sub(r"^\*\*0\.", "**Zero.", pre, flags=re.MULTILINE)
    add("no step 0 heading", "step0-heading", base[:fm_end] + stripped + base[i1:])
    add(
        "`name it in DANGLING WORK` inside step 9",
        "step9:naming",
        base[: i10.start()] + f"Or {NAMING}.\n\n" + base[i10.start() :],
    )
    after11 = base[i11.start() :]
    add("closing sentence missing after step 11", "step11:sentence", base[: i11.start()] + after11.replace(sentence, "A different closing line."))
    add("no `will report to the next session` in the must-never list", "must-never:report", base.replace(WILL_REPORT, "will carry on"))
    add("allowed-tools lacks ListAgents", "tools:ListAgents", base.replace(", ListAgents", "", 1) if ", ListAgents" in front else base.replace("ListAgents", "Gone", 1))
    add("allowed-tools gains TaskStop", "tools:TaskStop", re.sub(r"^(allowed-tools\s*:.*)$", r"\1, TaskStop", base, count=1, flags=re.MULTILINE))
    # The #4129 claim, and the lead's rulings on step 0.
    end11 = base.find("## What this command must never do")
    assert end11 > i11.start(), "base text lacks the must-never heading after step 11"
    add("step 11 no longer names stoppable or safe to stop", "step11:no-stoppable-claim", base[: i11.start()] + STOP_CLAIM.sub("done", base[i11.start() : end11]) + base[end11:])
    add("the must-never list no longer names stoppable or safe to stop", "must-never:no-stoppable-claim", base[:end11] + STOP_CLAIM.sub("done", base[end11:]))
    add("the description promises a stoppable state", "desc:stoppable", re.sub(r"^(description\s*:.*)$", r"\1 to a stoppable state", base, count=1, flags=re.MULTILINE))
    add("the heading promises a stoppable state", "heading:stoppable", re.sub(r"^(#\s+.*)$", r"\1 to a stoppable state", base[fm_end:], count=1, flags=re.MULTILINE).join([base[:fm_end], ""]))
    add("the *stop* limb no longer says it discards", "step0:stop-discards", replace_region(base, fm_end, i1, "discard", "drop"))
    add("a stop no longer goes to the user naming what is lost", "step0:stop-asks-user", replace_region(base, fm_end, i1, "shutting down", "leaving"))
    add("steps 3 and 7 are no longer exempt", "step0:gate-exemption", replace_region(base, fm_end, i1, "exempt", "counted"))
    add("step 0 tells the lead to read the verdict line", "step0:reads-verdict", base[:i1] + "Read the last verdict line if one printed.\n\n" + base[i1:])
    add("steps 9 and 10 swapped", "anchor:steps", base[: i9.start()] + base[i10.start() : i11.start()] + base[i9.start() : i10.start()] + base[i11.start() :])
    return out


def run_mutations(label: str, base: str, sentence: str) -> None:
    problems = check_text(base, sentence)
    expect(f"{label}: the unmutated text is green", not problems, "; ".join(problems))
    if problems:
        return
    for name, tag, text in mutations(base, sentence):
        got = check_text(text, sentence)
        expect(f"{label}: red on {name}", any(p.split(" ", 1)[0] == tag for p in got), f"wanted {tag}, got {got}")
    # The changed-constant case: the same text, a different constant.
    expect(f"{label}: red on a changed constant", any(p.split(" ", 1)[0] == "step11:sentence" for p in check_text(base, sentence + " (changed)")))


def main() -> int:
    # Instrument self-tests on a sentinel text: independent of the real file and of the real sentence.
    sentinel = "Sentinel closing line, not the real one."
    run_mutations("sentinel", sentinel_md(sentinel), sentinel)
    expect("sentinel: the sentence is the one passed in, not a remembered copy", sentinel in sentinel_md(sentinel))

    # The real file, against the constant read out of code.
    if not HOOK_CLOSE.is_file():
        expect(f"CLOSING_SENTENCE readable from {HOOK_CLOSE.relative_to(REPO_ROOT)}", False, "the file does not exist")
    else:
        sentence = read_constant(HOOK_CLOSE.read_text(encoding="utf-8"))
        expect(
            f"CLOSING_SENTENCE readable from {HOOK_CLOSE.relative_to(REPO_ROOT)}",
            bool(sentence),
            "expected exactly one plain `const CLOSING_SENTENCE: &str = \"...\";` definition",
        )
        if sentence:
            if not COMMAND.is_file():
                expect(f"{COMMAND.relative_to(REPO_ROOT)} exists", False)
            else:
                md = COMMAND.read_text(encoding="utf-8")
                problems = check_text(md, sentence)
                expect("end-session.md carries every R8 text", not problems, "; ".join(problems))
                if not problems:
                    run_mutations("real file", md, sentence)

    print(f"test-end-session: {CASES - FAILURES} of {CASES} case(s) ok")
    return 1 if FAILURES else 0


if __name__ == "__main__":
    raise SystemExit(main())
