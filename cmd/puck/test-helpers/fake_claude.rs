//! `fake-claude` — the stand-in for `claude` that `cmd/puck/tests/home.rs`
//! puts first on `PATH` (`docs/specs/2026-10-16-puck-home.md` R6, #3902).
//!
//! A compiled binary and not a `#!/bin/sh` script, because the kernel's
//! shebang handling replaces `argv[0]` with the script path and R6 pins
//! `argv[0]` to `claude` (measured 2026-10-16, recorded in the spec). It is
//! a `[[bin]]` of the `puck` package so `CARGO_BIN_EXE_fake-claude` reaches
//! it from the integration tests; `stage-plugin` copies `target/release/puck`
//! by name, so this never ships.
//!
//! Behaviour, all driven by the environment the test sets:
//!
//! - `FAKE_CLAUDE_LOG`: appended with one `key=value` line each for `pid`,
//!   `argv0`, `current_exe`, `cwd`, one `arg=` line per remaining argument and
//!   `claudecode`, then one `maintain_env=<value>` line only when
//!   `CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR` is in the environment (R16,
//!   #4554; an empty value logs `maintain_env=`, an absent variable no line).
//!   Before that, one `env=<name>=<value>` line per variable in its environment.
//!   Unset `FAKE_CLAUDE_LOG`: nothing is written.
//! - `FAKE_CLAUDE_SLEEP`: whole seconds to sleep before exiting.
//! - `FAKE_CLAUDE_EXIT`: the exit status. Unset or unparseable: 0.

use std::fs::OpenOptions;
use std::io::Write as _;
use std::process::ExitCode;
use std::time::Duration;

fn log(path: &std::ffi::OsStr) -> std::io::Result<()> {
    let mut args = std::env::args_os();
    let argv0 = args.next().unwrap_or_default();
    let mut out = String::new();
    out.push_str(&format!("pid={}\n", std::process::id()));
    out.push_str(&format!("argv0={}\n", argv0.to_string_lossy()));
    out.push_str(&format!(
        "current_exe={}\n",
        std::env::current_exe()?.display()
    ));
    out.push_str(&format!("cwd={}\n", std::env::current_dir()?.display()));
    out.push_str(&format!(
        "pwd_env={}\n",
        std::env::var("PWD").unwrap_or_default()
    ));
    for arg in args {
        out.push_str(&format!("arg={}\n", arg.to_string_lossy()));
    }
    out.push_str(&format!(
        "claudecode={}\n",
        std::env::var("CLAUDECODE").unwrap_or_default()
    ));
    // One `env=<name>=<value>` line per variable, so a test can search the whole
    // environment `claude` was launched with (R-1 of the puck-config spec: no
    // registry value reaches it).
    for (name, value) in std::env::vars_os() {
        out.push_str(&format!(
            "env={}={}\n",
            name.to_string_lossy(),
            value.to_string_lossy()
        ));
    }
    if let Some(value) = std::env::var_os("CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR") {
        out.push_str(&format!("maintain_env={}\n", value.to_string_lossy()));
    }
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(out.as_bytes())
}

fn main() -> ExitCode {
    if let Some(path) = std::env::var_os("FAKE_CLAUDE_LOG")
        && let Err(err) = log(&path)
    {
        eprintln!("fake-claude: could not write the log: {err}");
        return ExitCode::from(70);
    }
    if let Some(secs) = std::env::var("FAKE_CLAUDE_SLEEP")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
    {
        std::thread::sleep(Duration::from_secs(secs));
    }
    let code = std::env::var("FAKE_CLAUDE_EXIT")
        .ok()
        .and_then(|s| s.parse::<u8>().ok())
        .unwrap_or(0);
    ExitCode::from(code)
}
