//! R1, S-HOOK-5: installs the exit-zero panic hook, then panics — a
//! black-box test drives this example binary (via `cargo run --example
//! panic_probe`, see `libs/upstream-core/tests/panic_hook_test.rs`) and
//! observes exit 0 with stderr starting `puck upstream drift:`, proving
//! R1's guarantee end to end without needing to panic inside the real
//! `puck` binary.

#[expect(
    clippy::panic,
    reason = "the whole purpose of this example is to panic, deliberately, to prove R1's \
              exit-zero guarantee holds even then (S-HOOK-5)"
)]
fn main() {
    upstream_core::install_exit_zero_panic_hook("puck upstream drift");
    panic!("panic_probe: deliberate panic for S-HOOK-5");
}
