---
name: python-review
description: Load on any Python implementation self-review or independent code review, test scripts included, always together with the review-core skill — this file carries only the Python deltas. Whether the code should be Python at all, Python silent-failure forms (broad except, swallowed subprocess return codes, mutable defaults, truthiness on falsy values), typing gaps that hide defects, Python forms of the command, option-injection, archive, deserialization, traversal, TLS and token checks, dependency pinning and PEP 723 inline metadata, unittest and pytest gaming tells, pre-merge gates.
---

<python-review>

Load the `review-core` skill with this lens; it carries the shared silent-failure, assertion-strength,
anti-gaming, composition and comment-accuracy checks.

<correctness>

- **Is Python the right language for this code?** Where the repo's `CLAUDE.md` names Rust as the default,
  Python fits a small internal tool with no performance need, and test code; a Python diff on a product or
  hot path there is a finding, not a style note.
- Type hints on every new function signature; `Any`, a bare `# type: ignore` (no error code, no reason)
  or a `cast()` over a value that was never checked is a gap where a defect hides. `Optional[X]` returned
  and then used without a `None` check is the common one.
- No mutable default argument (`def f(items=[])`, `={}`, `=set()`): it is shared across calls. Use `None`
  and build inside.
- Truthiness tests on values where `0`, `""`, `[]` or `None` mean different things: `if count:`,
  `if not path:`, `x or default`. Where `0` or `""` is valid input, the test must be `is None`.
- Late-binding closures in a loop (`lambda: i`) capture the last value, not each one.
- Resources opened with `with`; a bare `open()` whose handle is never closed leaks on the error path.
- `subprocess.run` with no `timeout=` on a child that can hang blocks the caller forever.

Stack forms for review-core `<silent-failure>`. Ruff's `blind-except`, `try-except-pass` and
`subprocess-run-without-check` catch the plainest forms; where a repo does not enable them, those are
findings too. The lints miss these:

- `except Exception:` (or bare `except:`) followed by `logging.exception(...)` and normal return:
  `blind-except` passes a handler that logs with `exc_info`, so log-and-continue is lint-clean.
- `subprocess.run(..., check=False)` whose `returncode` is never read: the lint accepts an explicit
  `check=False` as intentional. Also `os.system(...)` with its return value dropped, and `Popen` with no
  `wait()` or `returncode` check.
- `capture_output=True` on a command whose `stderr` is never surfaced: the failure reason is discarded
  even when the code is checked.
- `dict.get(key, default)` or `getattr(obj, name, None)` where a missing key means the input is malformed.
- `contextlib.suppress(Exception)` over more than the one call it was written for.
- `json.loads` or `int()` wrapped in `try`/`except ValueError: pass` over an input the caller needed parsed.

</correctness>

<security>

- **Commands.** Pass an argument list, never a string built from an outside value. `shell=True`,
  `os.system`, `os.popen`, `subprocess.getoutput` and `asyncio.create_subprocess_shell` always run a
  shell. A list still lets a value starting with `-` act as an option: put `--` before positional outside
  values, or reject a leading `-`. `shlex.quote` makes one value safe as one POSIX shell word; it does not
  make shell use safe in general, and it is no substitute for the list form.
- **Secrets to a child** go by `env=` or stdin, never argv: argv shows in `ps` and in
  `CalledProcessError`'s message. Whatever the source (environment, file, keyring), a secret is never
  echoed into a log line, an exception message or `repr()`.
- **Paths.** `Path(base) / user` and `os.path.join(base, user)` drop `base` when `user` is absolute, and
  `..` walks out. Resolve, check `resolved.is_relative_to(base.resolve())`, then open the resolved path,
  not the original.
- **Archives.** Every tar `extractall`/`extract`, and `shutil.unpack_archive` on a tar format, passes
  `filter="data"` explicitly; `unpack_archive` raises `TypeError` on a zip given `filter`, so mixed input
  dispatches on format explicitly or calls `tarfile`/`zipfile` directly, and never catches `TypeError`.
  `"tar"`, `"fully_trusted"` or a custom filter that passes members through is a finding. Older Pythons
  have bypassable filters, so `requires-python` is a real specifier excluding them: `>=3.13.4`, or
  `>=3.12.11,!=3.13.0,!=3.13.1,!=3.13.2,!=3.13.3` (`>=3.12.11` alone admits an unpatched 3.13.3). Those
  are the 2025 fixes; later releases fixed more bypasses, so take each branch's floor from the CPython
  changelog's latest `tarfile` security entry. `zipfile.extractall` sanitises member names; the zip sink
  is a hand-rolled loop writing `info.filename` joined onto a directory. Both formats need a cap on total
  decompressed size and member count.
- **Deserialization.** Ask whether any other actor could have written the bytes; if so, nothing here may
  read them: `pickle`, `marshal`, `shelve`, `dill`, `joblib.load`, `numpy.load(allow_pickle=True)`,
  `pandas.read_pickle`, `torch.load(weights_only=False)`, and `yaml.load` with `Loader=Loader`,
  `unsafe_load` or `full_load`. Use `json`, `yaml.safe_load` or `ast.literal_eval`; never `eval`/`exec`.
- **SQL** binds values through placeholders; an f-string, `%`, `.format()` or `+` into query text is a
  finding. An identifier (table, column) from outside needs an allowlist or `psycopg.sql.Identifier`.
- **TLS and tokens.** `verify=False`, an unverified `ssl` context, `CERT_NONE` or `check_hostname=False`;
  `random` for a token or nonce instead of `secrets`; `==` on a secret instead of `hmac.compare_digest`;
  `assert` as an input or security check (stripped under `python -O`).
- **XML.** Entity expansion and XXE: `lxml` with `resolve_entities` enabled, or `xml.*` parsers (`etree`,
  `minidom`, `sax`) on untrusted input. Use `defusedxml`.
- **Templates.** Server-side template injection: `render_template_string`, `Environment.from_string` and
  `jinja2.Template(...)` over a string carrying outside input. Outside values go in as template
  variables, never into the template text.
- **Autoescape.** Autoescape off, including by default (`jinja2.Environment` and `Template` default to
  off), on HTML output is an XSS sink.
- **URL fetch.** `urllib.request.urlopen` given an outside URL accepts `file://` and other non-http
  schemes; `urllib`, `requests` and `httpx` fetching an outside URL on the server is SSRF. Allow only
  listed hosts and `https:`, and permit only a resolved address with `ip.is_global and not
  ip.is_multicast`, plus, for IPv6, `ip in ipaddress.ip_network('2000::/3')` and outside the
  security skill's IPv6 exclusions, and for IPv4, outside its IPv4 blocks. Load the `security` skill
  for those lists. A list of forbidden ranges misses what it omits (`100.64.0.1` CGNAT escapes
  `is_private`, `is_loopback` and `is_link_local`), and `is_global` is itself CPython's maintained list:
  alone it passes `fec0::1`, `::7f00:1`, `4000::1`, `1::1` and `224.0.0.1`. The IPv4 half fails open on a
  block the list omits. IPv4-mapped IPv6 such as `::ffff:8.8.8.8` is refused (fails closed); unwrap
  `ipv4_mapped` first if wanted. Do not follow redirects automatically: re-validate each hop. Check the
  resolved address, not the hostname string, and pin it for the request so a re-resolution cannot swap
  it (DNS rebinding). The check is void when the request goes through any proxy (environment, code
  configuration or the OS), because the proxy resolves the name: `urllib`, `requests` and `httpx` all
  take one by default, the macOS and Windows system proxy included. Turn it off with
  `Session.trust_env = False` (`requests`), `trust_env=False` (`httpx.Client`), or for `urllib` an opener
  from `build_opener(ProxyHandler({}))` that you call `.open` on or `install_opener`; or check at the
  proxy.
- **Temp files.** `tempfile.mktemp` returns a name with a race between check and use; use
  `NamedTemporaryFile`, `mkstemp` or `mkdtemp`.
- **Dependencies.** Pinned exactly through a lock (`uv lock --no-config --script` for a PEP 723 script, the project
  lockfile otherwise) or bounded by `exclude-newer`; `>=` is not a pin. Installs go through uv (the
  `python-use` skill), and the repo's advisory audit has been run. An undeclared import that happens to
  be installed locally is a finding.

</security>

<performance>

- A loop over records doing a per-item subprocess, file open or query, where one batched call would do
- Reading a whole file or command output into memory where the input can be large; iterate instead
- A performance concern big enough to matter is itself the `<correctness>` language finding: the code
  belongs in Rust

</performance>

<testing>

**Presence / coverage** (baseline — necessary, not sufficient):

- Edge tests drive the real entry point through `subprocess` and assert on its exit code, stdout and
  stderr, not on internals imported from the module under test
- A failure path (bad input, missing file, a non-zero child exit) is tested, not only the happy path
- Test scripts run through uv (the `python-use` skill). Where the repo uses stdlib `unittest`, a
  third-party test dependency is declared in PEP 723 inline metadata (`# /// script`), not assumed installed

Stack tells for review-core `<anti-gaming>`:

- **Deletion / suppression:** `@unittest.skip`, `skipIf` on a condition that is always true,
  `pytest.mark.skip`, `xfail` without `strict=True` (it passes whether the code works or not), a test
  method not named `test_*` (it never runs), a test class missing from the runner's discovery path.
- **Assertion relaxation:** `assertEqual` → `assertIn`/`assertTrue`; `assertTrue(result)` on a
  `CompletedProcess` or non-empty string (always truthy); `assertRaises(Exception)` where a specific
  exception was named; `returncode != 0` where the spec names the code.
- **Tautology:** `subprocess.run` or the function under test patched with `mock.patch`, then the test
  asserts the mock's own return value.

</testing>

<code-maintainability>

- A script keeps its work in `main()` behind `if __name__ == "__main__":`, so the module imports without
  side effects
- Module and public-function docstrings state the contract; a script's docstring states its usage and
  exit codes
- `argparse` for arguments, not hand-parsed `sys.argv`; `pathlib` over string path joins
- No import-time side effects (network, file writes, subprocess) in a module other code imports

</code-maintainability>

<pre-merge>

- Run the gate the project's `CLAUDE.md` names; if none is named, say so. Where the repo configures them,
  `ruff check`, `ruff format --check` and its type checker are clean; a `noqa` or `type: ignore` added
  without a reason is a finding
- No `print()` debug output or `breakpoint()` left in
- Name which suite ran and how (`uv run ...`); a suite you could not run is named as a gap, never skipped
  silently

</pre-merge>

</python-review>
