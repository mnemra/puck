//! The brain checkout a test takes its real `brain` from, asked of
//! `scripts/brain_dir.py`: the default location and the `PUCK_BRAIN_DIR` override are
//! decided there and nowhere here.

#![expect(
    clippy::expect_used,
    reason = "this file is test support; a fixture that cannot be resolved should panic the test"
)]

use std::path::{Path, PathBuf};
use std::process::Command;

/// The checkout for a runner whose home is `home`. Fails setup with the script's refusal.
pub fn checkout(home: &Path) -> PathBuf {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/brain_dir.py");
    let out = Command::new("python3")
        .arg("-B")
        .arg(&script)
        .env("HOME", home)
        .output()
        .expect("fixture setup: cannot run scripts/brain_dir.py");
    assert!(
        out.status.success(),
        "fixture setup: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let printed = String::from_utf8(out.stdout).expect("fixture setup: the path is not UTF-8");
    PathBuf::from(printed.trim_end_matches('\n'))
}
