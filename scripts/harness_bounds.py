"""harness_bounds — the one wall-clock bound the Python test harnesses and
check scripts under scripts/ share for a subprocess that is NOT itself the
behaviour under test (#3811). Most are wired into `just ci`; some are not
(scripts/test-activate-sandbox.py is deliberately not — justfile comment on
the sandbox harness) and use the bound all the same.

⛔ WHY ONE SHARED NUMBER. A fixed 15 s `timeout=` on `brain --help` turned
`just ci` red on 2026-10-03 at load average 7.2/13.2/11.5 while the same
binary answered in 8 ms right after (#3811). Same class as #3717 (a 5 s probe
bound crossed by fork+exec scheduling under load). A bound that machine load
can cross makes the gate red for a reason that is not a verdict on the change
under test. Peter's #3717 ruling: a generous TEST-side bound, the production
bound unchanged. This is that bound for the Python harnesses.

What the bound is FOR: a genuinely hung child must still turn the gate red
rather than hang CI forever. It is a hang tripwire, not a latency assertion —
so it is set far above anything scheduling delay can produce, and a hit is
reported as a hang, never retried.

Why 120 s and not #3717's 20 s test bound capped at 60 s
(libs/upstream-core/version_probe.rs:54,58): that is one fork+exec probe with
an env override that can lift it to 60 s. These are many spawns with no
override, and the stall that reddened #3811 (15 s at load ~7-13) was never
reproduced — the worst measured `brain --help` was 0.42 s at load 26. 120 s is
a deliberately wide margin over an unexplained stall, paid for only when a
binary is genuinely hung (and test-stash.py fails fast after the first hit).
Inferred, not measured: that no load-induced stall exceeds it.

⚠ A bound that IS the behaviour under test (a production timeout a hook
declares, and the check that a gate honours it) does not use this constant —
see scripts/test-check-hooks.py `GATE_TIMEOUT_SECONDS` and its declared
`"timeout": 1` fixture.
"""

HARNESS_WALL_CLOCK_SECONDS = 120
