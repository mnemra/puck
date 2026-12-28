---
name: "P-InstrumentBefore"
anchors: ["V-Observability"]
last-modified: "2026-09-04"
last-reviewed: null
reviewed-by: null
statement: |
  Every production surface ships instrumented before its first real run —
  metrics, structured logs and traces sized to the surface, not added after
  the first incident.
  Production is the real run — making or using an artifact whose output is meant
  to be relied on, by anyone, the author included. Every surface is production
  unless an exemption is on the record.
  An exemption is declared before the work starts, never applied to it
  afterwards, and it names its stage, its expiry as a date or a quantity, and
  the criterion that ends it. It lapses at that expiry, and its holder cannot
  renew it — only whoever relies on the output can, as a recorded act.
  A bounded release is not an exemption. Alpha, beta, pilot, canary, a draft
  circulated for comment — these are production with a smaller blast radius;
  what is bounded is the reach, never the obligation.
  Stand the measurement surface up before a substantial workstream begins.
  Prefer a metric that backfills from existing logs over forward-only capture,
  and ship any new storage with its backfill in the same deliverable.
---

⚠ **"First real run" is PROVISIONAL — adopted with a reservation on the record.** Peter,
2026-09-06, accepting the term: *"lets use your term, but i worry it doesn't mean what i want it
to mean, so we'll need to address in future if there is a problem."*

⛔ **That deferral has no tripwire and is therefore PARKED, not deferred** (DF1 on
`P-GuaranteeByMechanism`). Nothing detects an agent reading the phrase too narrowly — a misread
produces a confident wrong answer, not an error. This note is **disclosure, not detection**: it
cannot catch the misread, it lets a reader who hits a strange result check the term against what
it was meant to cover.

**The tripwire is the maintainer noticing, and it was named as such** — *"it fires when i notice it."* That
is the third valid outcome under DF1, not an absence of one. It is also the empirically observed
control rather than an assumption: on 2026-09-06 the maintainer caught three separate narrowings of this same
kernel within minutes of each — "real users" read as plural and commercial, "environment" read as
software-only, and "release" read as requiring a counterparty.

**What it is meant to cover, so a misread is checkable.** The moment an artifact is used for
real rather than rehearsed — code deployed, a report published, a hamburger served or eaten, a
rule file loaded into a session. It does **not** require a counterparty (ISO 9000:2015 3.7.6
Note 1: production needs no transaction), does not require software, and does not require plural
users.

⛔ **Three terms were rejected on the way here, each because it smuggled in a restriction the
kernel does not have** — recorded because the next author will reach for them again:
`first user-touch` (implies someone receives it, and sits downstream of the obligation — you
cannot instrument *at* the touch), `release` (presupposes a counterparty, and ISO 3.12.7 already
defines it as *"permission to proceed to the next stage of a process"*), and `production-grade`
as a quality adjective (Peter: *"i think of that as part of production ready"* — the same
concept renamed, not removed).

**Anti-example — the failure this principle is actually written against.** Peter, 2026-09-06:
*"i am only mentioning personal projects since Claude seems multiple times has done something not
production ready for things like brain cli. which we use all the time in our own work."*

⛔ **The "no personal-project exception" clause is a corrective to an agent behaviour, not a
category the maintainer believes in.** *"i don't see a difference between personal projects for me
and projects for others to use. same production-ready rules."* The clause exists because agents
repeatedly inferred a lower bar for internal tooling — `brain` being the measured case, a CLI in
constant daily use. An agent reading canon should not conclude there are two tiers with one of
them explicitly closed off; there is one tier, and the sentence is there because the wrong
inference kept being drawn.

**The maintainer's own statement of what he wants, verbatim, as the check for any rewording of
this principle:**
1. *"All work we do is production-ready unless stated otherwise"*
2. *"i don't see a difference between personal projects for me and projects for others to use.
   same production-ready rules"*
3. *"when we prototype/experiment/one-of we always say that first and so not being
   production-ready must be specifically decided and is not the default."*

⚠ Point 3 is why the exemption is declared **before the work starts**. An exemption applied
afterwards is the sloppy-then-relabelled path, and a test that permits it closes nothing.

⚠ **The underlying friction, in Peter's words:** *"we are struggling with how you interpret
things since you are specific."* An agent reading this principle narrows the kernel by default.
That is the failure mode to expect here, not ambiguity.

Every production surface ships instrumented before its first real run (including use by the author alone). (Anchors V-Observability.)

Metrics, structured logs, and traces — sized to the surface — in place at the first real run. Not added after the first incident.

**Why.** Without observability, claims about quality, reliability, and reversibility are unverifiable. The first time something breaks under load is the worst time to start adding instrumentation; the operator is debugging blind and the evidence to root-cause is gone.

**Production threshold.** "Production" means any system intended for use — by anyone, including the author alone — past an explicitly-scoped experiment phase. Learning-mode is allowed only when it carries (a) a stated time-box and (b) a stated transition criterion ("when X happens, this becomes production"). Anything not explicitly time-boxed is production. No personal-project exception — code that nominally runs "just for me" still ships instrumented if it's meant to keep running.

**How it shows up (instrument before the heavy lift, not only before launch).** "Before" has a second sense beyond the first real run. When a substantial workstream is imminent (a multi-week effort, a major migration, a capability the team will lean on heavily), the measurement surface is stood up *before that workstream begins*, so the workstream becomes the first and highest-signal calibration cohort for the instrumentation. The metrics worth prioritizing in the runway are the ones that visibly differentiate the coming workstream from the existing baseline; a gap only that workstream would expose is the highest-return gap to fill before it starts. Retrofitting instrumentation mid-workstream is more expensive than pre-instrumenting and risks losing the calibration signal entirely.

**Backfillable-first.** A metric is only useful *before* the heavy lift if it can read the existing baseline on day one. So when prioritizing what to instrument, prefer metrics whose history can be reconstructed from existing logs over forward-only capture, which is blind for as long as it takes new data to accumulate. Any new storage a metrics change adds carries its backfill as part of the same deliverable, not as a follow-up.

A cross-stack mechanism rule operationalizes this principle (anti-example-anchored, same form as the P-MinBlastRadius rules):

| # | Rule | Anti-example |
|---|------|--------------|
| IB1 | **Backfillable-first when prioritizing instrumentation.** Candidate metrics are scored on whether their history can be reconstructed from existing logs; a backfillable metric is preferred because it is informative on day one against the workstream already in flight. Any new table or column the change introduces carries its backfill as an in-scope step of the same deliverable. The prioritization output shows, for each in-scope metric, which existing source it backfills from; for any non-backfillable in-scope metric, it carries an explicit justification for including it. | A metrics schema that captures forward-only, justified as "we'll have data in a few months." It is blind for exactly the window the imminent workstream would have calibrated, and the calibration cohort passes un-measured. A new table added with backfill deferred to a follow-up that never gets prioritized. |

**Anti-example.** "We'll add metrics once we have users." A long-running tool with no structured logs and no error-rate visibility, justified as "just for me." A learning-mode prototype that's been running production traffic for six months without ever crossing the transition criterion.

