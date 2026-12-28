//! `#3336` R19 (T9 run 2): an exclusive advisory lock on `<state>/lock`,
//! held for the whole span of a writing run — from before the first
//! fetch until after the commit. `docs --check` never calls into this
//! module at all (R19: "`--check` takes no lock").
//!
//! Built on `std::fs::File::try_lock` — stable since Rust 1.89, and this
//! workspace pins 1.94.1 (`rust-toolchain.toml`) — rather than a new
//! dependency or a hand-rolled `flock(2)` FFI binding: it IS `flock` on
//! Unix under `LOCK_EX | LOCK_NB` (the std doc's own "platform-specific
//! behavior" section), released automatically when the file descriptor
//! closes, so [`Guard`] needs no explicit unlock call — dropping it is
//! enough. The lock is per OPEN FILE DESCRIPTION, not per process: two
//! independent `open()` calls on the same path from the SAME process (two
//! threads, as [`crate::docs::run_writing`]'s own concurrency test uses)
//! contend on it exactly as two separate processes would.

use std::fs::{File, OpenOptions, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// R19: "not acquired within 5 s is `locked`" — real wall-clock time.
/// [`acquire`] never takes an injected clock: S-LOCK-1's own acceptance
/// is a real-time bound ("exits 3 within 6 s"), so a mocked clock would
/// prove nothing about it.
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);
/// How often [`acquire`] retries [`File::try_lock`] while under
/// [`ACQUIRE_TIMEOUT`] — fine-grained enough that the 5 s bound is
/// enforced with a small margin, not a coarse one.
const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// Holds `<state>/lock` open and exclusively locked for as long as this
/// value lives. Dropping it closes the file, which releases the OS lock
/// — see `std::fs::File::try_lock`'s own doc ("the lock will be released
/// when this file ... is closed"). The field is never read, only held
/// for its `Drop` side effect — the leading underscore is what tells
/// `dead_code` that is deliberate, matching the standard RAII-guard
/// idiom, rather than an attribute suppression.
pub struct Guard {
    _file: File,
}

/// Every way [`acquire`] can fail to hand back a [`Guard`].
#[derive(Debug, thiserror::Error)]
pub enum LockError {
    /// The lock file at `path` could not even be opened or created — an
    /// operational failure distinct from contention. No §6.5 reason id
    /// (the caller maps this the same way it maps any other
    /// cache-unwritable failure).
    #[error("{path}: {message}")]
    Unavailable { path: PathBuf, message: String },
    /// [`ACQUIRE_TIMEOUT`] elapsed with the lock still held by another
    /// writing run. §6.5's `locked` reason id (R19).
    #[error("the docs cache is locked by another writing run")]
    Locked,
}

/// R19: opens (creating if absent) `path` and retries a non-blocking
/// exclusive-lock attempt every [`POLL_INTERVAL`] until it succeeds or
/// [`ACQUIRE_TIMEOUT`] elapses, whichever comes first.
///
/// # Errors
///
/// See [`LockError`].
pub fn acquire(path: &Path) -> Result<Guard, LockError> {
    let file = OpenOptions::new()
        .create(true)
        // Never truncate: the lock file carries no content this module
        // ever reads, so preserving (or not) whatever bytes happen to be
        // there is irrelevant — but `OpenOptions::open` requires an
        // explicit choice either way (clippy `suspicious_open_options`).
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|source| LockError::Unavailable {
            path: path.to_path_buf(),
            message: source.to_string(),
        })?;

    let deadline = Instant::now() + ACQUIRE_TIMEOUT;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Guard { _file: file }),
            Err(TryLockError::WouldBlock) => {
                if Instant::now() >= deadline {
                    return Err(LockError::Locked);
                }
                std::thread::sleep(POLL_INTERVAL);
            }
            Err(TryLockError::Error(source)) => {
                return Err(LockError::Unavailable {
                    path: path.to_path_buf(),
                    message: source.to_string(),
                });
            }
        }
    }
}
