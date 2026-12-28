"""stash_format — the ONE definition of a session snapshot's shape.

Imported by both `plugin-public/hooks/stash-load` (the SessionStart reader) and
`plugin-public/scripts/stash-check` (the validator the write path runs). It
exists as a shared module rather than two parallel implementations for a
measured reason.

⛔ WHY NOT TWO COPIES. In an earlier setup a session-start script kept injecting a
string naming a directory long after that directory was deleted and marked
must-not-recreate in the prose. The prose was updated; the string a hook pushed into
context was not.
The same corpus records the general rule from a 2026-06-22 incident — a stash
re-listed the merge steps, omitted the squash, and the next session dropped it:
"a carrier that re-lists them is a partial copy that drifts." A reader and a
validator that each carry their own idea of the format are exactly that.

⛔ WHY THE FORMAT IS ENFORCED AT ALL, rather than described in the command and
trusted. Measured in the retired workspace, and this is the number the whole
design turns on:

  - 2 of 51 handoff files carried the section the spec marks *required* — the one
    whose stated purpose was "so uncaptured surfaces cannot silently drop."
  - roughly 1 in 3 session stashes used the canonical section set; the rest
    invented their own headings.
  - the ban on parking open questions in a stash was ruled 2026-07-27 with a
    correct diagnosis, and was violated four times AFTER the ruling.

A prose template asking a model to comply lands around a third of the time. That
is the same finding as this repo's commit-task-number rule measured at 8 of 30,
and #3197's "prose is not enforcement" recurring on five dated instances. So the
shape lives in code, and the write path checks its own output before claiming
done.

⛔ **SPLIT 2026-08-17 (#3352, R8) — this module used to own WHERE a carrier lives
too, and that half is gone.** `find_latest`, `next_path`, `STASH_NAME_RE`,
`project_root` and `_is_git_root` are DELETED, not deprecated — `brain carrier
get`/`carrier write` (in brain) now own the storage
layout, the newest-first shard scan, and the never-overwrite sequencing that
functions used to implement in Python against `.claude/stash/`. The hardening
those functions carried (future-date rejection, symlink rejection, foreign-name
rejection) is NOT lost — it moved to brain's `date_matches_shard` guard, pinned by
brain's own tests. **What survives here is only the validation half** — `parse`,
`parse_text`, `_problems`, `inject_sections` — because `stash-check` still
validates a real file on disk (the temp file `/stash` and `stash-trigger` write
before calling `brain carrier write`), and the format a carrier's BODY must
satisfy is unchanged by where the file ends up.

⚠ **AMENDED 2026-08-17 (#3358) — "only the validation half" is now one function
short of true, and the exception is deliberate.** `carrier_age_line` is a READ-side
interpretation of a carrier's stamped DATE, not a check on its body, and
`stash-check` never calls it. It lives here anyway for two reasons. It is the class
of judgement this module already owns: "a missing Boundary means UNKNOWN, never
clean" is a rule about how to read an ABSENT value, and an absent date gets the
identical treatment. And it takes `today` as a PARAMETER — a carrier reached
through the production write path is always zero days old, so neither side of
`CARRIER_STALE_DAYS` is reachable in a test while `stash-load` holds both the clock
and the prose. Keeping the wording next to the arithmetic is what makes both sides
of that boundary an ordinary assertion (`scripts/test-stash.py::TestCarrierAge`).
"""

from __future__ import annotations

import re
from dataclasses import dataclass, field
from datetime import date
from pathlib import Path

# The sections, in order. Every one is required — including the ones whose
# honest content is "None". An optional section is a section that goes missing
# silently, which is the 2-of-51 failure above.
#
# ⚠ OPEN QUESTIONS is FIRST by explicit instruction. The maintainer, on the retired
# workspace's session-start: "ask the old questions that are never getting
# answered. i am getting asked them only after stash. i think they should be
# first in session start."
#
# The 2026-07-27 rule this supersedes said open questions must NOT live in a
# stash at all, and the diagnosis was right: "A stash is read once, by one lane,
# at the start of one session, and it is written at session end — so a question
# parked there reaches the user on their way out the door, with no session left to act
# on the answer. That is how flag_provider: exists went five sessions and #2771
# was offered four times without ever being accepted or declined."
#
# ⭐ THE FAILURE WAS TIMING, NOT LOCATION, and the read hook fixes the timing:
# the question is hoisted to the top of what gets injected at session START, when
# there is a whole session left to act on the answer. So questions DO live here —
# in a fixed section a machine can find and hoist, never buried in prose.
#
# POSITION IS THE ONE SECTION EXEMPT FROM THE "ONLY THIS CONVERSATION HOLDS IT" TEST,
# and the exemption is the whole reason it exists. Every other section is selected by
# being irreducible -- unrecoverable from version control, the DB or a memory file.
# Where the programme currently stands is perfectly recoverable, from the umbrella
# task, so a careful author applying that test correctly leaves it out EVERY TIME.
# Measured 2026-09-06: a carrier written 0 days earlier carried the previous day's
# findings to the byte and never carried the fact that #3497 had superseded the
# roadmap, so the next session level-set off a superseded plan and recommended work
# that had already been ruled wrong. The maintainer: "We are spending much time each new
# session levelsetting which implies to me that the carrier isn't doing what it is
# supposed to do."
# The carrier was not malfunctioning -- it was doing exactly what its selection rule
# said. The rule had no slot for the frame, because the frame is not residue.
SECTIONS: tuple[str, ...] = (
    "OPEN QUESTIONS",
    "POSITION",
    "NEXT ACTION",
    "PETER'S CONTEXT",
    "UNDOCUMENTED STATE",
    "DANGLING WORK",
)

# ⛔ WHAT GETS INJECTED DEPENDS ON WHY THE SESSION STARTED. The hook shipped with a
# single three-section set applied to every source, and the maintainer caught it on the first
# live run: the two it withheld — PETER'S CONTEXT and UNDOCUMENTED STATE — are the
# only sections with NO other source of truth. Git can re-derive a clean tree, the DB
# can re-derive task state, and nothing but this file can re-derive what the user said. So
# the shipped set withheld the irreducible material and injected the recoverable
# material, which inverts what the carrier is for.
#
# ⚠ The reason for the short block was real but scoped to ONE source, and applying it
# everywhere is the bug: re-injecting a long carrier on `compact` spends back the
# context the compaction just recovered. That argument does not reach `startup`, which
# begins with a full budget and the whole session ahead of it.
#
# Hoist order is load-bearing — questions first, because the failure this replaces was
# a question offered four times and never answered. It happens to equal SECTIONS today
# and is still written out rather than derived from it, so a section added there cannot
# silently inherit a position here. ⚠ An earlier version of this comment claimed the
# order "is NOT file order"; it is, and saying otherwise described a distinction that
# does not exist. Pinned end-to-end by test_questions_are_hoisted_above_the_rest.
INJECT_SECTIONS_FULL: tuple[str, ...] = (
    "OPEN QUESTIONS",
    "POSITION",
    "NEXT ACTION",
    "PETER'S CONTEXT",
    "UNDOCUMENTED STATE",
    "DANGLING WORK",
)

# The narrowed set, for the one source where context was just reclaimed under pressure.
# POSITION is in the compact set despite compact being the budget-constrained source.
# It is two or three lines, and orientation is precisely what a compacted session lost.
INJECT_SECTIONS_COMPACT: tuple[str, ...] = (
    "OPEN QUESTIONS",
    "POSITION",
    "NEXT ACTION",
    "DANGLING WORK",
)


def inject_sections(source: str) -> tuple[str, ...]:
    """Which sections to inject, given SessionStart's `source`.

    ⭐ THE CUT IS "WAS CONTEXT JUST RECLAIMED UNDER PRESSURE", and `compact` is the
    only source where that is true. `resume`, `clear` and `fork` are grouped with
    `startup` deliberately, not by default — each begins with a full budget, so the
    compaction argument does not apply to any of them.

    ⚠ An unknown source gets the FULL set. A future matcher this code has never heard
    of is far more likely to be a fresh session than a compaction, and the failure
    modes are not symmetric: injecting too much costs tokens, injecting too little
    silently drops the only copy of what the user said.
    """
    return INJECT_SECTIONS_COMPACT if source == "compact" else INJECT_SECTIONS_FULL

# ⚠ A missing Boundary means UNKNOWN, never clean. From the retired spec, and the
# rationale is exactly the complaint that opened this build: "Sessions end on
# the user's schedule, not on work boundaries, so a stash existing carries no signal
# about stopping-point quality — say it explicitly."
BOUNDARY_VALUES: tuple[str, ...] = ("clean", "mid-task")
BOUNDARY_UNKNOWN = "unknown"

# Who wrote it. The distinction is load-bearing, not cosmetic: the explicit path
# commits load-bearing edits first, the automatic path commits NOTHING. A reader
# needs to know which one produced the file in front of it, because `auto` implies
# the tree may hold uncommitted work the snapshot could not act on.
ORIGIN_VALUES: tuple[str, ...] = ("explicit", "auto")

# ⛔ **A TYPOGRAPHIC INTERVAL, NOT A STALENESS THRESHOLD — AND THE DISTINCTION IS
# THE WHOLE POINT, because the name alone reads like the thing #3358 forbids.**
# That task rules out "a staleness threshold, an expiry, a prompt" in those words.
# What it rules out is machinery that ACTS on age: nothing here withholds,
# shortens, re-orders, expires or re-prompts a carrier at any age, and a
# thirty-day-old carrier is injected exactly as fully as a same-day one. All this
# number changes is whether the line carries a ⚠. The reader is Puck, and Puck
# judges whether a three-week-old carrier is continuity or contamination — this
# only makes which one it is visible.
#
# ⚠ **SEVEN IS A LEAD'S JUDGEMENT OFFERED FOR PUSHBACK, NOT A RULING — and this
# line exists because an earlier version of it said "ruled".** The number comes
# from the #3358 dispatch brief, verbatim: *"Seven is my call and a soft one — if
# you find a measured reason for a different interval, say so in your report
# rather than silently picking one."* #3358's own record mentions no interval at
# all and explicitly lists what remains undecided. No measurement was found while
# implementing and none is claimed — the same admitted-heuristic footing as
# the auto-stash threshold (the stops default's doc comment in `cmd/puck/config_registry.rs`), and just
# as movable.
#
# ⛔ The correction is recorded rather than quietly applied, because the failure
# generalizes and this repo has the incident for it: do not narrow an open
# decision by writing your reading of it into a durable surface. Once an
# inference and a ruling are both prose in the same file, the next reader cannot
# tell them apart — and a reader who believes this was ruled will not change it
# when they should. Pinned by
# test_the_stale_interval_is_pinned_so_a_change_is_deliberate: pinning it is
# still right, it just is not pinning a ruling.
CARRIER_STALE_DAYS = 7

# ⛔ STRICTER THAN `date.fromisoformat`, DELIBERATELY. Every date on this hook's
# real path is produced by `carrier_file.rs`'s `parse_carrier_filename`, which
# accepts a 10-character `YYYY-MM-DD` and nothing else. `date.fromisoformat` also
# accepts the basic form `20260817` — MEASURED on python 3.14.7 — a shape brain
# cannot emit, so accepting it means guessing at a value that did not come from
# the carrier system. ⚠ It does NOT accept `2026-08-17T00:00:00`; that raises
# `ValueError`, and the acceptance belongs to `datetime.fromisoformat`. An
# earlier version of this comment claimed both, which overstated the gap the
# regex closes — the argument stands on the basic form alone. Of the five
# subcases in test_a_date_of_the_wrong_shape_is_unknown only `20260817`
# discriminates this regex from a bare `fromisoformat`; the rest document the
# boundary rather than defend it.
# `[0-9]` rather than `\d`: `\d` matches non-ASCII digits, which `fromisoformat`
# then rejects anyway — two gates disagreeing about what a digit is, for no gain.
_CARRIER_DATE_RE = re.compile(r"[0-9]{4}-[0-9]{2}-[0-9]{2}")


def _carrier_date(value: object) -> date | None:
    """A carrier's stamped date, or None if there is not one this module will
    vouch for. Total function — never raises, and never returns a date it did
    not fully validate, because the caller ECHOES the result into session
    context. The raw value is subprocess output (`brain --json carrier get`),
    so it is parsed before it is printed and the unparsed form is never
    rendered."""
    if not isinstance(value, str) or not _CARRIER_DATE_RE.fullmatch(value):
        return None
    try:
        return date.fromisoformat(value)
    except ValueError:  # well-shaped but not a real day, e.g. 2026-02-30
        return None


def carrier_age_line(date_value: object, today: date) -> str:
    """One line stating how old the loaded carrier is, for the top of the
    injected SessionStart block. `today` is a parameter, not a call to
    `date.today()` inside — a carrier written through the production path is
    always zero days old, so neither side of `CARRIER_STALE_DAYS` is reachable
    in a test without injecting it.

    ⛔ **WHAT THIS MITIGATES (#3358, from #3352 ruling 9).** A worktree name that
    is reused INHERITS the prior lane's carrier series, deliberately — design and
    impl are recurring lanes and continuity across them is wanted. The residual is
    a name reused for UNRELATED work: the prior lane's newest carrier loads as
    current context with nothing saying it is weeks old. The session does not
    start blind, it starts confidently wrong.

    ⚠ **AGE DOES NOT IDENTIFY A LANE, AND THIS LINE MUST NOT BE READ AS IF IT
    DOES.** A one-day-old carrier from a different lane is more dangerous than a
    three-week-old one from the same lane, and nothing records lane identity
    today. #3358 names that and rules it out of scope; the wording below therefore
    says a stale carrier *may* belong to different work, and asks the reader to
    confirm, rather than asserting which.

    ⚠ **AN ABSENT DATE IS UNKNOWN, NEVER ZERO** — the same rule this module
    already applies to a missing Boundary marker, for the same reason. Rendering
    an unknown age as "0 days" would assert freshness the hook has no evidence
    for, in the hook's own trusted voice, which is the failure the whole line
    exists to prevent rather than a smaller version of it.
    """
    written = _carrier_date(date_value)
    if written is None:
        return (
            "⚠ **Carrier age: UNKNOWN** — no usable date came back with this "
            "carrier. A missing date is never evidence that a carrier is recent; "
            "treat what follows as possibly belonging to older, unrelated work."
        )

    days = (today - written).days
    if days < 0:
        # ⚠ REACHABLE, not hypothetical. The Python `find_latest`'s future-date
        # rejection retired into `carrier_file.rs`'s `date_matches_shard`, which
        # only checks a file's encoded date against its OWN shard directory —
        # `2027-01/2027-01-01-001.md` satisfies that, and shards are scanned
        # newest-first, so a future-dated plant wins outright.
        return (
            f"⚠ **Carrier age: UNKNOWN — dated {written.isoformat()}, which is "
            f"AHEAD of today ({today.isoformat()}).** A carrier cannot be written "
            "later than now, so either its date is wrong or the file was planted. "
            "Treat everything below as unverified."
        )

    # ⚠ Label bolded, explanation in plain text after an em-dash — the shape the
    # Boundary and Origin lines that FOLLOW this one in the rendered block already
    # use. A header line that formats itself differently from its siblings reads as
    # a different KIND of statement than it is.
    stamp = (
        f"**Carrier age: {days} {'day' if days == 1 else 'days'}** — written "
        f"{written.isoformat()}, today is {today.isoformat()}."
    )
    if days <= CARRIER_STALE_DAYS:
        return stamp
    return (
        f"⚠ {stamp} Past the {CARRIER_STALE_DAYS}-day mark: a "
        "worktree name that is reused inherits the prior lane's carrier series by "
        "design, so a carrier this old may belong to DIFFERENT work rather than "
        "continuing this session's. Confirm whose lane it is before treating it "
        "as current context."
    )


# Relative dates rot the moment the file is read in a later session — "yesterday"
# in a snapshot from three weeks ago is actively misleading, not merely vague.
RELATIVE_DATE_RE = re.compile(
    r"\b(yesterday|today|tomorrow|last (?:night|week|month)|this (?:morning|afternoon|week)"
    r"|next week|a few (?:days|hours) ago|earlier today|just now)\b",
    re.IGNORECASE,
)

# ⛔ NO CADENCE THRESHOLD LIVES IN THIS MODULE (#4814, R-5/R-6). The auto-stash's
# default and minimum are defined once, in Rust, and reach `stash-trigger` through
# `puck config hook-state`; the cadence's own history is in that hook's docstring.

# ⭐ A THRESHOLD TO WARN, NOT A CAP. The maintainer, 2026-08-11: *"up the cap 10K, we'll
# monitor"*, then immediately *"and the 10K isn't a cap, its a threshold to warn."* The
# second message is the design: a section over this is injected IN FULL and the block
# says it is large. Nothing is removed.
#
# ⛔ WHY THE OLD 1500-CHAR CUT HAD TO GO, and it is not a preference. It silently
# deleted the highest-value content in the file. Measured on snapshot 003, the first
# carrier written to actually preserve detail rather than paraphrase it: OPEN QUESTIONS
# lost 1193 chars and PETER'S CONTEXT lost 1203. The first casualty was a quote
# (*"it is in the canon"* / *"its in the ADRS"*) that had been deliberately restored in
# that same file because the PREVIOUS snapshot's paraphrase had already erased it — two
# independent mechanisms eating the same line. A carrier could not be written honestly
# at that cap: writing it faithfully triggered the removal of the faithful part.
WARN_SECTION_CHARS = 10_000

# ⛔ THE SAFETY NET, AND IT IS NOT AN EDITORIAL LIMIT. Removing the per-section cut
# removed the only bound on how much untrusted text reaches session context, because
# `MAX_SNAPSHOT_BYTES` bounds the file READ (2 MB, an ingest-cost defence) and not the
# INJECTION. Without something here, a planted 2 MB snapshot injects 2 MB into every
# session opened in that repo — and `find_latest` anchors on the directory name, which
# `git clone <url>` takes from the repo name an attacker chose.
#
# ⚠ Deliberately a TOTAL across the injected body, not a per-section number: the
# quantity that can hurt a session is what lands in the window, and five per-section
# limits multiply into a total nobody stated. Sections are filled in hoist order, so
# OPEN QUESTIONS gets its budget first — the same ordering rationale as the hoist.
#
# ⚠ DENOMINATED IN CODE POINTS, AND THE BYTE COST IS NOT PROPORTIONAL. Measured
# (Warden): 64,000 chars is 64,000 UTF-8 bytes of ASCII, 192,000 of CJK, and 256,000 of
# 4-byte code points — a 4x spread, all still far under MAX_SNAPSHOT_BYTES, so nothing
# downstream re-bounds it. An earlier version of this comment said "~16k tokens", which
# holds for ASCII only; no tokens-per-char figure is claimed here because none was
# measured. Against the largest real carrier (8438 chars across the startup set) this
# is ~7.6x headroom. It should never fire on honest content; when it does, that is a
# signal about the snapshot, not a limit to raise reflexively.
#
# ⭐ It does NOT drive parse cost, which is set by MAX_SNAPSHOT_BYTES: the date and
# marker regexes scan the whole decoded text regardless. Measured at 2 MB: 0.057 s
# against a 10 s SessionStart budget.
MAX_INJECTED_CHARS = 64_000

# ⛔ N5 (Warden, round 2). `read_text` was unbounded and a snapshot's size is
# repo-controlled. Measured: 52 MB -> 1.27 s, 314 MB -> 7.51 s against a 10 s
# SessionStart budget. Timing out degrades safely (no carrier) but costs the full
# budget on EVERY session start in that repo, including every compaction.
MAX_SNAPSHOT_BYTES = 2 * 1024 * 1024

_HEADING_RE = re.compile(r"^##\s+(?P<name>.+?)\s*$", re.MULTILINE)
_MARKER_RE = re.compile(r"^\*\*(?P<key>[A-Za-z]+):\*\*\s*(?P<value>.+?)\s*$", re.MULTILINE)


@dataclass
class Snapshot:
    """A parsed snapshot. Parsing NEVER raises — a malformed file still yields a
    Snapshot, with its problems in `errors`. The reader must be able to show a
    broken carrier rather than crash on it; a hook that dies takes the session's
    only context handoff with it."""

    path: Path
    text: str = ""
    markers: dict[str, str] = field(default_factory=dict)
    sections: dict[str, str] = field(default_factory=dict)
    errors: list[str] = field(default_factory=list)

    @property
    def boundary(self) -> str:
        value = self.markers.get("Boundary", "").strip().lower()
        return value if value in BOUNDARY_VALUES else BOUNDARY_UNKNOWN

    @property
    def origin(self) -> str:
        value = self.markers.get("Origin", "").strip().lower()
        return value if value in ORIGIN_VALUES else "unknown"

    @property
    def ok(self) -> bool:
        return not self.errors

    def section(self, name: str) -> str:
        return self.sections.get(name, "").strip()


def parse_text(text: str, path: Path) -> Snapshot:
    """Structure already-read `text` into a Snapshot. Total function — never
    raises. `path` is carried through for messages and error text only (a
    label, not necessarily a file this process itself read) — `snap.path.name`
    in the CUT notice and the "Full snapshot: `{path}`" line both need
    *something* to point at.

    ⛔ **THE CORE, SPLIT OUT 2026-08-17 (#3352, R8) so `stash-load` can call it
    directly.** `brain carrier get` already returns a carrier's BODY as a JSON
    string — there is no local file for `stash-load` to `.stat()`/`.read_text()`
    any more, so the file-reading half below (now [`parse`]) is no longer on
    that hook's path at all. `stash-check` still validates real files (the temp
    path `/stash`/`stash-trigger` compose into before handing it to `brain
    carrier write`), so [`parse`] stays as a thin wrapper over this.
    """
    snap = Snapshot(path=path, text=text)

    for match in _MARKER_RE.finditer(text):
        snap.markers.setdefault(match.group("key"), match.group("value"))

    headings = list(_HEADING_RE.finditer(text))
    for index, match in enumerate(headings):
        start = match.end()
        end = headings[index + 1].start() if index + 1 < len(headings) else len(text)
        snap.sections[match.group("name").strip().upper()] = text[start:end]

    snap.errors.extend(_problems(snap))
    return snap


def parse(path: Path) -> Snapshot:
    """Read and structure a snapshot FILE. Total function — never raises.

    Used by `stash-check` against a real path on disk. Not used by
    `stash-load` since #3352 R8 — that hook has a carrier BODY handed to it
    by `brain carrier get`, never a file of its own to stat or read, and
    reaches [`parse_text`] directly. This function's `MAX_SNAPSHOT_BYTES`
    guard therefore no longer bounds anything on the read side of the
    carrier system — only the write-time validation path this function still
    serves. `MAX_INJECTED_CHARS` (in `stash-load`) is what now bounds what a
    session actually receives; a carrier's body arrives already fully read by
    the `brain` binary before Python ever sees it, with no size cap of its
    own on that path — named here as a residual, not fixed by this module.
    """
    try:
        size = path.stat().st_size
    except OSError as exc:
        snap = Snapshot(path=path)
        snap.errors.append(f"unreadable: {exc}")
        return snap
    if size > MAX_SNAPSHOT_BYTES:
        snap = Snapshot(path=path)
        snap.errors.append(
            f"snapshot is {size} bytes, over the {MAX_SNAPSHOT_BYTES}-byte limit — "
            "not read. A carrier this size is a defect or a plant; either way the "
            "session-start budget is not the place to find out."
        )
        return snap
    try:
        # ⛔ `errors="replace"`, and ValueError caught alongside OSError. The original
        # caught OSError only, and UnicodeDecodeError is a ValueError — so a single
        # non-UTF-8 byte made this function RAISE, contradicting its own docstring and
        # the never-raises invariant both hooks depend on. Downstream, stash-check died
        # with a traceback instead of reporting a format failure, and stash-load emitted
        # NOTHING AT ALL: no JSON, no note. One corrupt byte silently disabled the
        # carrier for a whole project, which is precisely the silent-non-load failure
        # this build exists to end.
        text = path.read_text(encoding="utf-8", errors="replace")
    except (OSError, ValueError) as exc:
        snap = Snapshot(path=path)
        snap.errors.append(f"unreadable: {exc}")
        return snap

    return parse_text(text, path)


def _problems(snap: Snapshot) -> list[str]:
    """Every check the format makes. Kept in one place so `stash-check` and the
    read hook agree by construction rather than by matching maintenance."""
    problems: list[str] = []

    if snap.markers.get("Boundary", "").strip().lower() not in BOUNDARY_VALUES:
        problems.append(
            f"Boundary marker missing or illegal — must be one of {', '.join(BOUNDARY_VALUES)}. "
            "A reader treats a missing marker as UNKNOWN, never as clean."
        )
    if snap.markers.get("Origin", "").strip().lower() not in ORIGIN_VALUES:
        problems.append(
            f"Origin marker missing or illegal — must be one of {', '.join(ORIGIN_VALUES)}. "
            "A reader cannot tell whether the tree was committed without it."
        )

    for name in SECTIONS:
        if name not in snap.sections:
            problems.append(
                f"missing required section '## {name}'. Write 'None.' if it is genuinely "
                "empty — an omitted section is indistinguishable from a forgotten one, "
                "which is the 2-of-51 failure this format exists to stop."
            )
        elif not snap.section(name):
            problems.append(
                f"section '## {name}' is empty. Write 'None.' explicitly so a reader can "
                "tell 'nothing to report' from 'the writer stopped here'."
            )

    # Deduped by token: the original appended one error per MATCH, so a snapshot using
    # "today" forty times produced forty identical lines and buried the other problems.
    seen: set[str] = set()
    for match in RELATIVE_DATE_RE.finditer(snap.text):
        token = match.group(0).lower()
        if token in seen:
            continue
        seen.add(token)
        problems.append(
            f"relative date {match.group(0)!r} — use an absolute date. A snapshot is read "
            "in a later session where 'yesterday' silently means the wrong day."
        )

    return problems
