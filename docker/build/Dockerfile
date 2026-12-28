# The ONE build image for puck. Pinned to the toolchain version in
# rust-toolchain.toml (1.94.1) — rebuild this image (`just build-image`)
# whenever that pin moves, or when the tool versions below need bumping.
# Not rebuilt on every source change: source is bind-mounted at `docker run`
# time (see the `build-linux` justfile recipe), never COPY'd in here.
#
# This is a BUILD container only — it never ships and is never run as a
# runtime artifact. docker/testbed/ is the separate runtime test image; it
# receives a compiled binary as a COPY and never compiles anything itself
# (see docker/testbed/README.md — the two-image split is load-bearing).
#
# The workspace needs a C compiler: Cargo.lock carries `cc`, the vendored
# `libgit2-sys` and `ring`, which compile C. Both musl targets are added via
# plain `rustup target add`; no musl-tools and no cross-gcc toolchain is
# installed.

FROM rust:1.94.1-bookworm

# Toolchain components + both musl targets. rustup here is the same rustup
# rust-toolchain.toml drives on a dev machine — components/targets install
# against the 1.94.1 toolchain baked into this base image tag.
RUN rustup component add rustfmt clippy \
    && rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl

RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
        git \
    && rm -rf /var/lib/apt/lists/*

# just: official installer fetches a prebuilt binary for this platform —
# no compile step, no cargo-install wait.
RUN curl --proto '=https' --tlsv1.2 -sSf https://just.systems/install.sh \
    | bash -s -- --to /usr/local/bin

# cargo-deny: already required by `just ci` (cargo deny check) per this
# repo's CLAUDE.md — not a new dependency, no dependency-gate needed.
# Installed via `cargo install`, not a prebuilt release tarball: it runs as a
# HOST (glibc) tool inside this image, never cross-compiled to musl, and the
# base image already carries a host C toolchain for its own gnu target — so
# the missing musl C compiler (see the file header) does not affect it.
RUN cargo install --locked cargo-deny

WORKDIR /repo
