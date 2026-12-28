---
name: control-integrity
description: Load when writing, changing or reviewing code that enforces a trust boundary, in any language — a guard, gate, hook, sandbox policy, permission check, CI-config check or allowlist. Owns the fail-closed control rules — fail closed on guard error, enumerate the permitted rather than the forbidden, inspect every element of a variadic input, keep one writer-of-record per trust-boundary artifact with field-level validation rather than mere well-formedness, and widen the policy rather than disable the control. The failure it guards against is the control failing OPEN, which is silent — the layer is gone and nothing reports it. The discipline is a property of the control, not of the stack it is written in; the security skill points here for the project's own controls.
---

<control-integrity>

Applies to any code that decides whether an operation may proceed — guard hook, permission gate, sandbox policy, allowlist, CI-config check — in any language, whether you are writing it or reviewing it.

⚠ The failure is the control failing **open**, and it is silent: the operation it was meant to block passes, the layer is gone, and nothing reports it.

| # | Rule (positive — what good looks like) | Anti-example (the failure it prevents) |
|---|----------------------------------------|----------------------------------------|
| CI1 | **Fail closed on guard error.** A control whose own code errors — a crash, a timeout, an unhandled input shape, an exception in the decision logic — denies the operation it guards, never passes it through. Every error path reaches a deny, not just the happy path; an inability to evaluate is a deny. | A guard that crashes on an unexpected input while the framework's pre-action gate passes the operation through on the crash — the exact operation the guard exists to block proceeds. The control failed open. |
| CI2 | **Enumerate the permitted, deny the rest (complete mediation).** Match the input against a known-safe allow-list; a shape the author did not enumerate is denied by default, not allowed by omission. Allowlists over denylists — the deny path is the default, the permit path is explicit and enumerable. | A guard that lists the *forbidden* shapes. Each review round closes one more forbidden shape while a new unlisted shape keeps slipping through — the implicit-allow gap of a denylist. |
| CI3 | **Inspect every element of a variadic input.** A control over a list — arguments, refspecs, paths, records — checks all entries, not just the first. It does not gate on the first element and assume the rest are safe. | A guard that inspects only the first item; a caller places the dangerous element in a later position and bypasses the control entirely. |
| CI4 | **One writer-of-record per trust-boundary artifact; validate structured input against a field/value allow-list, not mere well-formedness.** The component that owns a state or policy file is its only writer; a reader does not mutate it. Parsing checks that fields are *expected and allowed*, so an unexpected or misspelled field is rejected, not silently absorbed. | A state file the owning control writes but a second actor also writes (a trust-boundary violation); a well-formedness check (it parses) that lets a typo'd field silently fork the value it was meant to feed. |
| CI5 | **Widen the policy, never disable the control.** On a legitimate deny, reproduce the exact deny first, then widen the policy as narrowly as the workflow needs — the narrowest knob, the rest intact. A configured exception (a bypass list) is interim: it needs proof there is no in-control alternative, the narrowest scope, and a tracked removal tripwire with a *named* firing mechanism. | A bypass added to unblock one workflow that outlives its constraint and accretes: the control still runs and no longer guards — security theater. |

</control-integrity>
