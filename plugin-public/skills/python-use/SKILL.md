---
name: python-use
description: Load on any task that installs a Python package or CLI tool, runs a Python script with dependencies, creates a venv, or builds a Python harness or wrapper script. Every install, dependency-carrying script run and venv creation goes through uv; never bare pip, pip3 or `python3 -m pip` against the system interpreter, and never `--break-system-packages`. Carries the uv idiom table, how to read an inherited "pip install X", and the stop-and-surface rule when an install fails.
---

<python-use>

Every Python install, dependency-carrying script run and venv creation goes through **uv**. Bare `pip`/`pip3`, and `python3 -m pip` against the system interpreter, are out of scope.

## Idioms

| Goal | Command |
|---|---|
| Add a dependency to a uv project | `uv add <pkg>`, a new one only after the `dev-loop` skill's `<dependencies>` checks: this form installs it |
| Sync a project from its manifest | `pyproject.toml`: `uv sync` (creates `.venv` if absent) · `requirements.txt`: `uv venv`, then `uv pip install -r requirements.txt`. In a repo that has a manifest, use it rather than ad-hoc `--with` flags |
| Install into an existing venv | `uv pip install <pkg>` — ⚠ it does **not** create `.venv`; without one it errors "No virtual environment found". Like `uv venv` and `uv sync`, it uses the repository's config on purpose, so it is not fenced with `--no-config` |
| Install a CLI tool globally (isolated) | `uv tool install --no-config <pkg>` |
| Run a one-off script needing deps | `uv run --no-config --with <pkg> [--with <pkg2>] python3 script.py` |
| Parsed output | Add `--quiet` after `uv run` |
| Test wrappers / shell harnesses calling Python | `exec uv run --no-config --quiet --with <pkg> python3 ...` in place of `exec python3 ...`, so the harness is self-contained wherever uv exists |

## What never happens

`pip install`, `pip3 install`, `python3 -m pip install` against the system interpreter, `--break-system-packages`, or a sudo install of Python packages — each fails on PEP 668 or pollutes system Python.

## Residual: the repo steers uv

uv reads `uv.toml` and `[tool.uv]` from the current directory and its parents unless `--no-config` is passed, so a repo's own config steers the package index and the interpreter source — the same class as running the repo's cargo build. Puck's PEP 723 edge scripts run with `uv run --no-config --no-project --python <managed 3.12 path>`, so a repo's `uv.toml` or `[tool.uv]` cannot steer the index through the project config. Measured on uv 0.13.7: `--no-config` makes uv ignore a `.python-version` file (`-v` prints "Ignoring Python version file ... due to `--no-config`"), but a `.venv` in the working directory or any parent, or `$VIRTUAL_ENV`, is still discovered, and uv executes its `python` to read the version even when `requires-python` then rejects it. Where the interpreter matters, pin it with an absolute interpreter path, given as `--python <managed 3.12 path>` or as `UV_PYTHON=<managed 3.12 path>`; both prevent that execution on uv 0.13.7. Take the path from `uv python find --no-config --system --managed-python '>=3.12'`, run after `uv python install --no-config --no-bin 3.12`, which always runs first and is idempotent (skipping it because a system 3.13 exists makes the managed find fail): it executed nothing in any measured configuration and fails loudly on an empty store, and both flags are needed; `command -v python3`, `uv python find --no-config` without `--system`, and `--system` alone with an empty store can execute a stray venv's python. A version request (`--python 3.13`), `--no-project`, `--python-preference only-managed` and `--managed-python` on the run do not prevent it; neither list is complete. Add `--no-project` anyway: the pin holds only while the PEP 723 header parses, and without it a bad header makes uv find a `pyproject.toml` above the git root and run that project's build backend. The edge-test and interpreter steps carry `--no-config` on every uv command (`run`, `lock`, `python install`, `python find`), because the install and lock subcommands read the repo's `uv.toml` too; the table's global-install row carries it because a repo config can choose the index of a global install. Project-mode `uv add` and `uv sync` use the repository's config on purpose. Residuals `--no-config` does not cover: uv settings arriving through the environment (`UV_INDEX_URL`, `UV_PYTHON_DOWNLOADS_JSON_URL`, `UV_PYTHON_INSTALL_MIRROR` and the like, for example from a repo `.envrc` under direnv; the last two unmeasured), a `[[tool.uv.index]]` in the script's own PEP 723 header, and a committed `<script>.lock`; a reviewer checks the header and the lock for any `index` or `source` entry.

## When `pip install` appears in inherited plans

A stash, spec, plan or runbook saying "pip install X" means "make X available via uv". Pick the idiom by whether X is a one-off script dep, a project dep or a CLI tool. Raise it only when that choice is genuinely unclear for the artifact at hand.

## When `pip install` fails in a dispatch

On `error: externally-managed-environment` or any pip install failure: **STOP.** That error is PEP 668 working, not a fault to route around. No `--break-system-packages`, no system pip. Report the failing command, the error and what is stalled to whoever assigned the task; the fix is uv, not a bypass.

</python-use>
