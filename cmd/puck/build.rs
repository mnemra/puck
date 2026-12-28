//! Build script for the `puck` binary.
//!
//! R28 (`docs/specs/2026-09-17-upstream-drift.md`, `#3336`/`#3660`): the
//! version this binary reports — `puck --version`, the upstream stamp's
//! `binary_version`, and every docs manifest's `generated_by` — is the
//! **plugin** version, `plugin-public/.claude-plugin/plugin.json`'s own
//! `version` field, never `workspace.package.version` (frozen at `0.1.0`
//! since the scaffolding commit, unpublished, and unconsumed — `#3660`).
//! Read here, at compile time, from the TRACKED SOURCE manifest — never
//! the staged copy under `plugin/`, which is gitignored build output that
//! may not even exist in a fresh worktree — and exposed to the crate as
//! the `PUCK_PLUGIN_VERSION` environment variable.
//!
//! No fallback value, ever — unlike brain's `build.rs` placeholder
//! string for an unreachable `git`. The manifest is tracked source, so its
//! absence, malformed JSON, a missing `version` key, or a `version` that
//! is not a dotted triple all mean a BROKEN TREE, not a build to fall
//! back gracefully from (control-integrity CI1: the build cannot
//! evaluate the version, so it does not produce a binary). Every failure
//! here panics, naming the path and the cause, which `cargo build`
//! surfaces as a build-script failure.
//!
//! `serde_json` — already a workspace dependency this crate depends on
//! directly, not a new addition — is used here as a `[build-dependencies]`
//! entry rather than a hand-rolled string scan: telling "not JSON" apart
//! from "JSON with no `version` key" apart from "`version` present but
//! not a triple" needs an actual parse. A bounded substring search could
//! not reliably distinguish a genuinely malformed document from one that
//! merely reorders its keys or nests `"version"` inside another object,
//! and R28 requires naming the right cause, not just failing.

#![expect(
    clippy::panic,
    reason = "R28 requires this build script to fail loudly, naming the path and the cause, on \
              every one of its four read/parse/validate failure modes, with no fallback value — \
              panic is the standard mechanism a Cargo build script uses to abort with a message; \
              the same pattern this workspace already uses for a deliberate, production-adjacent \
              panic in libs/upstream-core/examples/panic_probe.rs"
)]

use std::path::PathBuf;

fn main() {
    // Cargo watches `build.rs` and `Cargo.toml` automatically ONLY when a
    // build script emits no `rerun-if-changed` directives of its own;
    // once one is emitted (below, for the plugin manifest), every other
    // path that should trigger a rerun — including this script itself —
    // must be listed explicitly, or an edit to `build.rs` silently stops
    // triggering a rebuild. Mirrors the first line of brain's `build.rs`.
    println!("cargo:rerun-if-changed=build.rs");

    let manifest_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugin-public/.claude-plugin/plugin.json");
    println!("cargo:rerun-if-changed={}", manifest_path.display());

    let raw = std::fs::read_to_string(&manifest_path).unwrap_or_else(|source| {
        panic!(
            "could not read the plugin manifest at {} ({source}) — this file is TRACKED \
             SOURCE; its absence means a broken tree, not a build to fall back from",
            manifest_path.display()
        )
    });

    let parsed: serde_json::Value = serde_json::from_str(&raw).unwrap_or_else(|source| {
        panic!(
            "{} did not parse as JSON ({source})",
            manifest_path.display()
        )
    });

    let version = parsed
        .get("version")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_else(|| panic!("{} has no string `version` key", manifest_path.display()));

    assert!(
        is_version_triple(version),
        "{}'s `version` {version:?} is not a `^[0-9]+\\.[0-9]+\\.[0-9]+$` triple",
        manifest_path.display()
    );

    println!("cargo:rustc-env=PUCK_PLUGIN_VERSION={version}");

    // #4025 (first instance): the plugin's own name is read from the same
    // manifest rather than hardcoded, so a rename at publish time does not
    // need a code change. `upstream_scope` matches a repository's manifest
    // against it. Same fail-closed rule as `version`: no fallback.
    let name = parsed
        .get("name")
        .and_then(serde_json::Value::as_str)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| {
            panic!(
                "{} has no non-empty string `name` key",
                manifest_path.display()
            )
        });
    println!("cargo:rustc-env=PUCK_PLUGIN_NAME={name}");
}

/// R28's own pattern (`^[0-9]+\.[0-9]+\.[0-9]+$`), checked by hand rather
/// than pulling in a `regex` build-dependency for one call site: exactly
/// three `.`-separated groups, each one or more ASCII digits, nothing
/// else.
fn is_version_triple(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
}
