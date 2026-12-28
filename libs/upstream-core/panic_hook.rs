//! R1: `puck upstream drift` must exit 0 even when it panics — a
//! SessionStart hook that takes a session down is a defect no `?` chain
//! can express, because a panic unwinds past every `Result` on its way
//! out, never reaching `cmd/puck/main.rs`'s own `Err` -> exit-code
//! mapping. This installs a process-wide panic hook that intercepts the
//! panic before unwinding proceeds, prints one line, and exits directly.

use std::panic;

/// Installs a panic hook that, on any panic anywhere on this process,
/// prints one line to stderr — `<prefix>: <panic payload and location>` —
/// then calls `std::process::exit(0)` (S-HOOK-5).
///
/// This is `upstream-core`'s only direct `std::process::exit` call, an
/// intentional exception to `cmd/puck/main.rs`'s "sole call site"
/// convention: a panic hook runs *during* the panic, before any unwinding
/// happens, and it cannot return a value for `main` to map into an exit
/// code — the only way to guarantee exit 0 from inside the hook itself is
/// to exit from inside the hook itself.
pub fn install_exit_zero_panic_hook(prefix: &'static str) {
    panic::set_hook(Box::new(move |info| {
        eprintln!("{prefix}: {info}");
        std::process::exit(0);
    }));
}
