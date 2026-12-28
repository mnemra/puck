---
name: typescript-review
description: Load on any TypeScript or JavaScript implementation self-review or independent code review, Vitest and Playwright tests included, always together with the review-core skill — this file carries only the TypeScript deltas; a Svelte or SvelteKit diff adds the svelte-review skill on top. Strict-mode gaps, any and unchecked casts, non-null assertions, floating promises and swallowed catch blocks, runtime validation at trust boundaries, DOM, navigation and message-origin sinks, prototype pollution, server-side command and path sinks, dependency installs, Vitest and Playwright gaming tells including retries that hide flakes, pre-merge gates.
---

<typescript-review>

Load the `review-core` skill with this lens; it carries the shared silent-failure, assertion-strength,
anti-gaming, composition and comment-accuracy checks. A `.svelte` file or SvelteKit route also takes the
`svelte-review` skill; this lens covers the TypeScript inside it.

<correctness>

- `tsconfig` keeps `strict: true`; a diff that turns off a strict flag, or adds `// @ts-ignore` /
  `// @ts-expect-error` without a reason on the same line, is a finding
- No new `any`, explicit or implied (an untyped parameter, an untyped `JSON.parse` result). Use
  `unknown` and narrow
- `as T` on a value that was never checked is a claim the compiler cannot verify; `as unknown as T`
  outside a test fixture is a finding. Prefer a type guard or a parse
- Non-null `!` on a value that can be absent at runtime (a DOM lookup, a `Map.get`, an optional field):
  it moves the crash to a later line with a worse message
- A `switch` over a union ends in an exhaustiveness check (`v satisfies never`, or an `assertNever(v)`
  helper), so a new member fails the build instead of falling through; typescript-eslint's
  `switch-exhaustiveness-check` enforces it where enabled. `const _x: never = v` trips `noUnusedLocals`
- `==` / `!=` only for a deliberate `null`-or-`undefined` check

Stack forms for review-core `<silent-failure>`. typescript-eslint's `no-floating-promises` and
`no-misused-promises` catch an un-awaited promise, but only under typed linting; where a repo does not
enable them, those are findings too. The lints miss these:

- `void somePromise()`: the lint accepts `void` as "intentionally not awaited", and the rejection is still
  unhandled.
- `.catch(() => {})`, `.catch(console.error)` and `catch {}` with no rethrow: the caller sees success.
- `catch (e)` that returns `null`, `[]` or `undefined`, so "failed" reads as "empty".
- `Promise.allSettled` whose `rejected` entries are never read.
- An `async` callback passed to `setTimeout`, `setInterval` or `queueMicrotask`: nothing awaits it.
  Typed `no-misused-promises` catches the `forEach` and `addEventListener` forms; without typed linting,
  those are findings too.
- `fetch` whose `response.ok` is never checked: a 4xx or 5xx resolves, it does not reject.
- `?.` or `?? default` on a value whose absence means an earlier step failed.

</correctness>

<security>

- **Boundaries.** Types erase at runtime: data crossing a trust boundary (`fetch` response, `JSON.parse`,
  `postMessage`, `localStorage`, URL params, form input, a request body) is validated with a schema or a
  written type guard before it is typed. `await res.json() as User` is an unchecked cast, not validation
- **DOM sinks.** `innerHTML`, `outerHTML`, `insertAdjacentHTML`, `document.write`, `srcdoc`,
  `setAttribute("on…")`, `eval`, `new Function`, a string passed to `setTimeout`/`setInterval`, and the
  framework forms (`dangerouslySetInnerHTML`, `v-html`; Svelte's `{@html}` is `svelte-review`'s) with any
  outside value. Use `textContent`, or sanitise with DOMPurify where markup is the point
- **Navigation.** An outside URL reaching `location`, `href`, `src`, `window.open` or a server redirect
  (`res.redirect(req.query…)`) is resolved with `new URL(x, appOrigin)` and allowed only when its
  `.origin` equals the app's or is on an allowlist. Never decide "relative" by string prefix:
  `startsWith("/")` passes `//evil.example` and `/\evil.example`, which resolve off-site. A protocol
  check alone leaves an open redirect, and `javascript:` passes a naive prefix check
- **Messages.** A `message` listener compares `event.origin` with `===` against an allowlist (never
  `includes`, `startsWith` or a regex) and checks `event.source` where it expects one window.
  `postMessage` names its target origin; `"*"` is a finding whenever the payload is not public
- **Prototype pollution.** The sinks are a recursive merge, clone or extend over outside input, a
  path-set with outside keys, and lodash `merge`, `set`, `defaultsDeep` and `zipObjectDeep`.
  `Object.assign` re-prototypes only its target, and spread is safe. Reject `__proto__`, `constructor`
  and `prototype` keys, use `Object.create(null)` or a `Map`, or validate against a schema first
- **Server-side TS.** `child_process` `exec`/`execSync`, or `spawn` with `shell: true`, given any outside
  value; an argument array still needs `--` before positional outside values, or a leading `-` rejected.
  File access runs `fs.realpath` on both base and result, then requires `path.relative(base, p)` to be
  neither absolute nor `..`-led (or `p.startsWith(base + path.sep)`): a lexical `path.resolve` misses a
  symlink out, and a bare `startsWith(base)` passes a sibling like `base-evil`. A SQL template
  string is interpolation unless the library's tagged template binds the values
- **Regular expressions.** A `RegExp` built from outside input is a ReDoS sink and an injection of
  pattern syntax: escape the value, cap its length, or match without a regex
- **Server-side fetch.** A `fetch` of an outside URL on the server is SSRF: resolve it with `new URL`,
  allow only listed hosts and `https:`, and permit only a resolved address that is globally routable
  unicast. Node has no classifier, so say which form the code has. IPv6 is affirmative: permit only
  `2000::/3` (`net.BlockList.addSubnet('2000::', 3, 'ipv6')`, then `check`) minus its exclusions. IPv4
  is a maintained blocklist of the non-global blocks and fails open on one it omits. Load the `security`
  skill for both lists. Pass `redirect: 'manual'` (or `'error'`) and re-validate each hop. The fetch counts
  as direct only when `fetch` and `Agent` come from the `undici` npm package (Node does not export `Agent`; the
  Dependencies bullet applies) and the call passes `dispatcher` with a `connect.lookup` that checks every
  address Node asks for (`{all: true}`) and returns only those that passed, or an error if none did; it
  overrides any global proxy. A literal host skips `lookup` and `new URL('http://[::1]/').hostname` keeps its
  brackets (`net.isIP` returns 0): check that `hostname`, not the input string, as the owner says. Any other fetch is checked at the proxy, or is
  a finding
- **Dependencies.** CI installs with `npm ci` (or the manager's frozen-lockfile mode), and the lockfile
  changes with the manifest. A new dependency's install and postinstall scripts are read, or installs run
  with `--ignore-scripts`. A git or URL dependency, or an unpinned `npx <pkg>`, is a finding; the advisory
  audit has been run

</security>

<performance>

- Independent awaits in sequence where `Promise.all` would run them together
- A listener, interval or subscription created without its removal; it leaks and fires on dead state
- A new dependency's bundle cost weighed against a few lines of code

</performance>

<testing>

**Presence / coverage** (baseline — necessary, not sufficient):

- A rejected promise and a thrown error are tested, not only the resolved path; `await expect(p).rejects`
  is awaited, or it asserts nothing
- Browser edge tests are Playwright, driving the built page through its user surface, with web-first
  assertions (`await expect(locator).toHaveText(...)`) that retry rather than a one-shot read
- Name whether the suite ran against a mocked or a live backend; a mocked run does not cover the live one

Stack tells for review-core `<anti-gaming>`:

- **Deletion / suppression:** `.skip`, `.todo`, `xit`/`xdescribe`; a committed `.only`, which silently
  narrows the whole run; `--passWithNoTests` added to a script; Playwright `test.fixme`, or `test.fail`
  on a test that should pass.
- **Assertion relaxation:** `toEqual` → `toBeTruthy`/`toBeDefined`, exact → `toContain`/`toMatch`,
  `expect.soft` where a failure should stop the test, `expect.assertions(0)`.
- **`.only` reaching CI:** a Playwright config without `forbidOnly` set for CI, or Vitest with
  `allowOnly: true` (Vitest refuses `.only` in CI by default), lets a committed `.only` pass.
- **Forced interaction:** `{ force: true }` on a Playwright click or fill skips the actionability checks
  that would have failed.
- **Flake hiding:** `retries` raised in the Playwright config or on a `describe`, a `waitForTimeout(n)`
  sleep standing in for a web-first assertion, or a timeout raised until the test passes. A test that
  needs a retry to pass is a flake to root-cause.
- **Tautology:** `vi.mock` of the module under test, then an assertion on the mock's return.

</testing>

<code-maintainability>

- Exported functions and types carry a doc comment stating the contract; a thrown error type is named in it
- Types for a wire shape are defined once and imported; a second hand-written copy drifts
- No barrel re-export that hides where a symbol lives without a reason
- Module structure logical — no `utils.ts` dumping grounds

</code-maintainability>

<pre-merge>

- Run the gate the project's `CLAUDE.md` names; if none is named, say so. `tsc --noEmit` (or the
  framework's check) and the repo's lint are clean; an `eslint-disable` added without a reason is a finding
- No `console.log` or `debugger` left in
- Name which suites ran (unit, Playwright) and against what; a suite you could not run is named as a gap,
  never skipped silently

</pre-merge>

</typescript-review>
