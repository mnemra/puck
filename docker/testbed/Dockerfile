# TEST IMAGE for the puck Claude Code plugin testbed.
#
# No Rust toolchain, no cargo, no source tree — if this image can compile
# anything, the design is wrong. It receives an already-assembled plugin
# payload (COPY'd in, never mounted from the host) built by the separate
# Linux-build step in `just test-plugin`, and installs the Claude Code CLI.
# Build and test are deliberately two different images: a test image that
# compiles its own binary would test a path no adopter takes — an adopter
# receives a payload, they do not build one.
#
# Guards against three ways a plugin test can pass and prove nothing (detail in
# docker/testbed/README.md):
#   1. A directory-source plugin runs from its source tree, so the payload is
#      always a COPY, never a mount back to the host repository.
#   2. A run directory inside a checkout inherits CLAUDE.md by walk-up, so this
#      image creates none.
#   3. `claude plugin update` compares `version`, not content, so this image is
#      never updated in place.
#
# Build: requires docker/testbed/.build/payload/ to already exist (the
# Linux-build step in `just test-plugin` stages it) — `docker build -f
# docker/testbed/Dockerfile -t puck-testbed .` alone, from a fresh checkout,
# has nothing to COPY.
# Run: just test-plugin

FROM debian:bookworm-slim

RUN apt-get update && apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
    && rm -rf /var/lib/apt/lists/*

# Native installer — no Node.js, no credentials needed to install (only to
# run `claude` interactively, which this image never does). Piping curl into
# bash fails OPEN on a network error (empty stdin, bash exits 0), so the next
# line proves install actually happened rather than trusting this layer's
# exit code.
RUN curl -fsSL https://claude.ai/install.sh | bash
ENV PATH="/root/.local/bin:${PATH}"
RUN claude --version

# This image must never be able to compile anything — if a Rust toolchain
# leaks in (e.g. a base-image change), fail the build instead of shipping a
# silently bloated image.
RUN if command -v cargo >/dev/null 2>&1 || command -v rustc >/dev/null 2>&1; then \
        echo "ERROR: Rust toolchain present in test image" >&2; \
        exit 1; \
    fi

# The plugin payload — COPY'd from the staged, already-assembled directory,
# never mounted from the host repo. Single-binary layout (plugin/bin/puck).
COPY docker/testbed/.build/payload/ /opt/puck-plugin/

ENV PATH="/opt/puck-plugin/plugin/bin:${PATH}"
RUN puck --version

# Run directory. Nothing is ever written under it, and no CLAUDE.md exists in
# any of its ancestors — hazard 2 is closed by construction. See
# docker/testbed/README.md for the `find` check.
WORKDIR /workspace

CMD ["sh", "-c", "which puck && puck --version && claude --version"]
