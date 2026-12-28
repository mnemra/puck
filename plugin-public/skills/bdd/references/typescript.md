# bdd — TypeScript

## Contents

- Unit tests — the repository's runner, property tests
- Edge tests — Playwright against the built server: config, browser specs, REST specs where already used
- Generated expectations — `--update-snapshots`

## Unit tests

Use the runner the repository already uses — Vitest, Jest or `node:test` — and its existing file layout.
One scenario per `test`, named for the behaviour; write it, run it and see it fail on the assertion, then
implement.

```ts
test('rejects a record without a name, naming the field', () => {
  // R-3. Given a draft with every field but the name
  const draft = { ...exampleDraft(), name: undefined };
  // When it is validated / Then the error names the missing field
  expect(() => validate(draft)).toThrow(MissingField);
  expect(() => validate(draft)).toThrow(/\bname\b/);
});
```

- **`toThrow()` with no argument passes on any throw**, including a `TypeError` from the test's own setup.
  Name the error class or message the spec names.
- **`toBeTruthy()` and `toBeDefined()` are not assertions about a value** the spec names; use `toBe` or
  `toEqual` on the value.
- **A component test asserts what the user sees** — role, accessible name, text — through the
  repository's testing library, not the component's internal state.

**Property tests.** Where `fast-check` is already a dev-dependency, use it:

```ts
import fc from 'fast-check';

test('encode and decode round-trip for every valid record', () => {
  fc.assert(
    fc.property(fc.string({ minLength: 1, maxLength: 40 }), fc.nat(10_000), (name, count) => {
      const rec = { name, count };
      expect(decode(encode(rec))).toEqual(rec);
    }),
  );
});
```

Where it is not, a loop over a small seeded generator carries the property with no dependency; fix the
seed so a failure reproduces.

## Edge tests

**Playwright Test, against the built server, with `retries: 0`, for the browser UI.** Browser specs drive
`page`. The web app's REST endpoints take the form `SKILL.md`'s ordered rule gives any other surface; a
REST spec through Playwright's `request` fixture is an option only where the repository already drives
its endpoints that way.

```ts
// playwright.edge.config.ts — the edge suite's own config, beside any dev-time config.
import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './tests/edge',
  retries: 0, // a retry that goes green hides a flake; a flake is a defect to root-cause
  forbidOnly: true, // a stray test.only silently narrows the run
  webServer: {
    command: 'node build/index.js', // the BUILT server — never the dev server
    env: { PORT: '4173', HOST: '127.0.0.1' },
    url: 'http://127.0.0.1:4173/health',
    reuseExistingServer: false,
    timeout: 60_000,
  },
  use: { baseURL: 'http://127.0.0.1:4173' },
  projects: [
    // Signs in the seeded test user and writes its storage state.
    { name: 'setup', testMatch: /.*\.setup\.ts/ },
    {
      name: 'edge',
      dependencies: ['setup'],
      // Only the dependent project carries the signed-in state; setup itself starts signed out.
      use: { storageState: 'tests/edge/.auth/user.json' },
    },
  ],
});
```

- **`command` starts the built artifact** — the production build's entry point, or the built backend
  binary — so a missing build fails the run at startup. ⚠ A dev-server command (`npm run dev`, `vite`)
  tests code the release never ships.
- **`reuseExistingServer: false`.** With it on, whatever already listens on the port — a dev server, a
  stale build — stands in for the build under test, and nothing reports the substitution.
- **No `page.route` mocks in edge specs.** A mocked route tests the mock. Where a limit such as a rate
  limit gets in the way, configure the built server for the test run rather than intercepting it.
- **Pick the browser engines on purpose.** Each engine in `projects` multiplies every spec; run the
  engines the spec names, or one.

**A browser spec, one per way in:**

```ts
import { test, expect } from '@playwright/test';

// Plan E-1: the records page lists a created record.
test('records page lists a created record', async ({ page, request }) => {
  // Given a record created through the API, as the signed-in test user
  const created = await request.post('/api/records', { data: { name: 'Example' } });
  expect(created.status()).toBe(201);
  // When the records page is opened
  await page.goto('/records');
  // Then the record is listed by name
  await expect(page.getByRole('row', { name: /Example/ })).toBeVisible();
});
```

**A REST spec, where the repository already drives its endpoints with Playwright — each endpoint once,
each error status once, each route's access check once:**

```ts
// Plan E-7: creating a record without a session is refused.
test('POST /api/records without a session is 401', async ({ playwright, baseURL }) => {
  // Given a client with no session — an explicitly empty storage state
  const anon = await playwright.request.newContext({ baseURL, storageState: { cookies: [], origins: [] } });
  // When it creates a record / Then it is refused
  const res = await anon.post('/api/records', { data: { name: 'Example' } });
  expect(res.status()).toBe(401);
  await anon.dispose();
});
```

- **Use web-first assertions** (`await expect(locator).toBeVisible()`), which retry until a timeout.
  Never `page.waitForTimeout`.
- **Credentials are made up**: a seeded test user whose password exists only in the test run's
  environment, never a real account.
- **Fresh state per test**: create the data each test needs through the API, with unique names, rather
  than relying on what an earlier test left behind.

## Generated expectations

`toHaveScreenshot`, `toMatchSnapshot` and `toMatchAriaSnapshot` can write their own expectations with
`--update-snapshots` (Jest: `-u`). An agent-written edge test never lands with expectations written that way
unless the generated diff was reviewed against the spec, or an independent spec-derived assertion covers
the same output. Prefer an explicit assertion on the role, name and text the spec mandates over a snapshot
of everything.
