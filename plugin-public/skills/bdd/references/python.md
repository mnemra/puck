# bdd — Python

## Contents

- Unit tests — the repository's runner, property tests
- Edge tests — one stdlib script per surface, run with
  `uv run --no-config --no-project --python <managed 3.12 path>`
- HTTP and stdio surfaces — `urllib` and `subprocess.Popen`
- pytest-bdd — only where the repository's suite already uses it

Every Python run goes through uv: `uv run`, never bare `pip` or a hand-made venv.

## Unit tests

Use the runner the repository already uses — pytest where it is in the project's dependencies, otherwise
stdlib `unittest`. One scenario per test function, named for the behaviour; write it, run it and see it
fail on the assertion, then implement.

```python
def test_rejects_record_without_name():
    # R-3. Given a draft with every field but the name
    draft = Draft(name=None, count=1)
    # When it is validated / Then the error names the missing field
    with pytest.raises(MissingField) as exc:
        validate(draft)
    assert exc.value.field == "name"
```

- **`pytest.raises(Exception)` or a bare `except` proves nothing**: name the exception class and assert
  on its payload.
- **Tests that set environment variables or the working directory** use `monkeypatch` (pytest) or
  `unittest.mock.patch.dict(os.environ, ...)`, so the change cannot leak into the next test.

**Property tests.** Where hypothesis is already a dependency, use it:

```python
from hypothesis import given, strategies as st

@given(name=st.text(min_size=1, max_size=200), count=st.integers(0, 10_000))
def test_encode_decode_round_trips(name, count):
    rec = Record(name=name, count=count)
    assert decode(encode(rec)) == rec
```

Where it is not, a seeded loop over `random.Random` carries the property with no dependency:

```python
def test_decode_never_raises_unexpectedly():
    rng = random.Random(1234)  # fixed seed: a failure reproduces
    for _ in range(10_000):
        data = rng.randbytes(rng.randrange(64))
        try:
            decode(data)
        except DecodeError:
            pass  # the documented rejection; any other exception fails the test
```

## Edge tests

**One stdlib script per surface, with a PEP 723 header, run with
`uv run --no-config --no-project --python <managed 3.12 path>`.**
`unittest`, `subprocess`, `json`, `tempfile` and `urllib` cover a CLI or an HTTP API.

- **Take the path from `uv python find --no-config --system --managed-python '>=3.12'`, run after the install.**
  Always run `uv python install --no-config --no-bin 3.12` first; it is idempotent, and skipping it because a
  system 3.13 exists makes the managed find fail. Measured on uv 0.13.7 with a fresh `UV_CACHE_DIR`: in
  every measured configuration it executed nothing and returned the uv-managed 3.12, and on an empty
  store it fails loudly; both flags are needed, since with `--system` alone and an
  empty store a planted venv's python on `PATH` was executed.
  Do not take it from `command -v python3`, which returns an activated venv's python, nor from `uv python
  find --no-config` without `--system`, which executes a stray venv and returns a path that venv chose.
  The install puts the managed 3.12 in uv's own store and writes nothing to `~/.local/bin`; without
  `--no-config` a repo's `python-downloads-json-url` can substitute the interpreter.
  `UV_PYTHON_DOWNLOADS_JSON_URL` and `UV_PYTHON_INSTALL_MIRROR` are unmeasured environment residuals of
  the same class.
  Residual: `find --system --managed-python` trusts whatever is already in the shared store, including an
  entry left by an install made without `--no-config`.
- **Why the absolute pin.** Under `--no-config` uv still discovers a `.venv` in the working directory or any
  parent, or `$VIRTUAL_ENV`, and executes its `python` to read the version, even when `requires-python` then
  rejects it. `--python <managed 3.12 path>` or `UV_PYTHON=<managed 3.12 path>` prevents
  that: both forms hold on uv 0.13.7.
  A version request (`--python 3.13`), `--no-project`, `--python-preference only-managed` and
  `--managed-python` on the run do not prevent it. Neither list is complete.
- **Why `--no-project`.** It does not stop venv execution on its own, but the pin holds only while the PEP 723
  header parses: with a missing or mistyped header, uv finds a `pyproject.toml` above the git root, runs that
  project's build backend and deletes and recreates its `.venv`. `--no-project` closes that project path;
  a valid-header script still runs. `--script` adds nothing.
- **`requires-python` is a warning under a pin, not a floor.** A 3.9 pin ran the script, and a zero-test
  `unittest.main()` exited 0 there against 5 under 3.12; the example below exits on the version itself.
- **No shebang, no exec bit.** Run directly, a `uv run --script` shebang executed the stray venv.
- **A third-party package** needs a stated reason the standard library lacked it, passes the
  `dev-loop` skill's `<dependencies>`, and is pinned with
  `uv lock --no-config --no-build --script` (a lock file beside the script, not part of the header) or
  `exclude-newer` in the header. `--no-config` does not fence a `[[tool.uv.index]]` in the script's own
  header or a committed `<script>.lock`, both of which steer the index: a reviewer checks the header and
  the lock for any `index` or `source` entry.

```python
# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Edge tests for the built myapp CLI, from the test plan. MYAPP_BIN names the binary."""
import json
import os
import subprocess
import sys
import tempfile
import unittest


def resolve_bin() -> str:
    """The built binary. Exits non-zero, naming MYAPP_BIN, before any test runs."""
    path = os.environ.get("MYAPP_BIN", "")
    if not path:
        sys.exit("MYAPP_BIN is unset: point it at the built myapp binary")
    path = os.path.abspath(path)  # tests run with their own cwd; a relative path would break
    if not (os.path.isfile(path) and os.access(path, os.X_OK)):
        sys.exit(f"MYAPP_BIN={path} is not an executable file")
    try:
        probe = subprocess.run([path, "--help"], capture_output=True, text=True, timeout=30)
    except subprocess.TimeoutExpired:
        sys.exit(f"MYAPP_BIN={path}: --help did not exit within 30s")
    if probe.returncode != 0:
        sys.exit(f"MYAPP_BIN={path}: --help exited {probe.returncode}, stderr: {probe.stderr}")
    return path


if sys.version_info < (3, 12):  # requires-python is only a warning under --python
    sys.exit(f"edge tests need Python 3.12 or newer, got {sys.version.split()[0]}")
BIN = resolve_bin()


def run(*args: str, cwd: str) -> subprocess.CompletedProcess:
    return subprocess.run([BIN, *args], capture_output=True, text=True, cwd=cwd, timeout=30)


class RecordCreate(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()  # fresh state per test
        self.addCleanup(self.dir.cleanup)

    def test_prints_new_record_as_json(self):
        # Plan E-2. When a record is created with every required field
        r = run("record", "create", "--name", "Example", "--json", cwd=self.dir.name)
        # Then it exits 0 and prints an object carrying the new record's id
        self.assertEqual(r.returncode, 0, r.stderr)
        record = json.loads(r.stdout)
        self.assertIsInstance(record, dict)
        self.assertIn("record_id", record)

    def test_usage_error_exits_2(self):
        # Plan E-5: the usage-error class, once.
        r = run("record", "create", cwd=self.dir.name)
        self.assertEqual(r.returncode, 2, r.stderr)


if __name__ == "__main__":
    unittest.main()
```

Run it as
`uv run --no-config --no-project --python <managed 3.12 path> tests/edge/test_myapp.py`, with
`MYAPP_BIN` set by the recipe that builds the binary.

- **`timeout=` bounds the direct child only.** A binary that exits but leaves a descendant holding its
  stdout or stderr makes `subprocess.run(capture_output=True, timeout=…)` raise `TimeoutExpired`, and the
  descendant keeps running.
- **The binary check runs at import, not in `setUp` and never as `skipTest`.** Run as a script,
  `sys.exit("…")` exits 1 with the message on stderr and no test reported; under
  `python -m unittest discover` the module reports as a failed import and the run exits 1. ⚠ A `skipTest` on
  a missing binary exits 0, and a raise in `setUpModule` exits 5 ("no tests ran") on Python 3.12–3.13,
  which a wrapper can read as benign.
- **The run checks the count.** Read `Ran N tests` from the run's stderr and compare N with the plan's expected
  count: a run that collects fewer tests than planned, or none, is a failure whatever its exit code.
- **Pass argv as a list.** `shell=True` or a string split on spaces breaks on the first quoted argument.
- **Assert stderr where the spec names the message**, and only the part the spec names.

## HTTP and stdio surfaces

**An HTTP API** — a service with no UI, or a web app's REST endpoints — is driven with `urllib.request`
against the built server started by the script, on a free port, with a readiness poll against a timeout:

```python
import json
import urllib.error
import urllib.request

BASE = f"http://127.0.0.1:{PORT}"  # PORT: the free port the script started the server on


def get(path: str) -> tuple[int, bytes]:
    try:
        with urllib.request.urlopen(f"{BASE}{path}", timeout=5) as resp:
            return resp.status, resp.read()
    except urllib.error.HTTPError as e:  # 4xx and 5xx arrive as exceptions
        return e.code, e.read()


# In a test: parse only once the status is the one the spec names.
#   status, body = get("/api/records/missing")
#   self.assertEqual(status, 404, body)
#   self.assertEqual(json.loads(body)["error"], "not_found")
```

**A newline-delimited JSON protocol over a child's stdin and stdout** (an MCP stdio server, for one) uses
`subprocess.Popen(..., stdin=PIPE, stdout=PIPE, text=True)`: write one request line, flush, read one
response line, and bound each read with a timeout so a hung server fails the test instead of the run.

## pytest-bdd

Only where the repository's suite already uses pytest-bdd. Feature files hold the scenarios; step
definitions are reused across features, not duplicated.

```gherkin
Feature: Record tracking

  Scenario: Create a new record
    Given the myapp CLI is available
    When I run myapp with "record create --name 'Example Record' --json"
    Then the exit code is 0
    And the JSON output contains key "record_id"
```

```python
import json
import shlex
import subprocess

from pytest_bdd import given, parsers, scenarios, then, when

scenarios("../features")  # every scenario in the feature files becomes a test


@given("the myapp CLI is available")
def myapp_available(myapp_bin):
    pass  # conftest.py checked the binary at import; nothing to arrange


@when(parsers.parse('I run myapp with "{args}"'), target_fixture="result")
def run_myapp(args, myapp_bin):
    # myapp_bin: a conftest.py fixture returning the binary checked at import (see below),
    # never whatever `myapp` is first on PATH.
    return subprocess.run([myapp_bin, *shlex.split(args)], capture_output=True, text=True, timeout=30)


@then(parsers.parse("the exit code is {code:d}"))
def check_exit(result, code):
    assert result.returncode == code, result.stderr


@then(parsers.parse('the JSON output contains key "{key}"'))
def check_json_key(result, key):
    body = json.loads(result.stdout)
    assert isinstance(body, dict), body
    assert key in body
```

- Feature files live where the repository keeps them; with no layout of its own, `tests/acceptance/`
  with `features/` and `steps/` beside a `conftest.py`. Dependencies go in the project's
  `pyproject.toml` or a PEP 723 header, run through uv — not a `requirements.txt`.
- The binary the steps run is resolved and checked as in *Edge tests* above, at import in `conftest.py`,
  with `pytest.exit(message)` in place of `sys.exit`, and handed to steps by a `myapp_bin` fixture. A
  missing binary then fails the session before collection: pytest reports the failed conftest import and
  exits 4, whatever `returncode` was passed.
- Property tests belong in unit tests, not in feature files.
