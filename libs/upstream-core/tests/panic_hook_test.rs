//! R1, S-HOOK-5: drives the `panic_probe` example binary end to end and
//! observes the exit-zero panic hook's guarantee — exit 0, stderr
//! starting `puck upstream drift:`.
//!
//! Runs the example via `cargo run --example panic_probe` rather than
//! locating the built binary by hand: Cargo does not set a
//! `CARGO_BIN_EXE_<name>`-style env var for `[[example]]` targets (only
//! for `[[bin]]`), and this workspace carries no `escargot`-style crate
//! to resolve one. `cargo run --quiet` is the idiom absent that
//! dependency — `--quiet` suppresses Cargo's own "Compiling"/"Running"
//! status lines, so nothing but the example's own stdout/stderr survives.

use std::process::Command;

/// R1, S-HOOK-5: `panic_probe` installs the exit-zero panic hook then
/// panics; the process must still exit 0, with stderr starting
/// `puck upstream drift:`.
#[test]
fn s_hook_5() {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let output = Command::new(cargo)
        .args(["run", "--quiet", "--example", "panic_probe"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo run must spawn");

    assert!(
        output.status.success(),
        "panic_probe must exit 0, got {:?}; stderr: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.starts_with("puck upstream drift:"),
        "stderr must start with the R1 prefix, got: {stderr}"
    );
}
