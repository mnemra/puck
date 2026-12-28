# Plugin testbed

A container-based check of the `puck` binary inside a plugin-shaped payload. Run it with
`just test-plugin` from the repo root, after `just stage-plugin` (the recipe copies the staged
`plugin/.claude-plugin/plugin.json`). `just stage-plugin` needs a `brain` checkout with its `dist/`;
see [CONTRIBUTING.md](../../CONTRIBUTING.md#the-brain-checkout).

## Why a container, not a directory

A test in a host directory can pass and prove nothing in three ways:

1. **A directory-source plugin executes from its source tree, not the install cache.** A testbed
   pointed at the live repository runs the live binary while appearing isolated. Here the payload is
   never mounted: `docker/testbed/Dockerfile` `COPY`s `docker/testbed/.build/payload/` into the image.
2. **A run directory inside a checkout inherits its `CLAUDE.md`** by parent-directory walk-up, so a
   pass cannot tell "the plugin supplied this" from "an ancestor instruction did". Nothing in the image
   build creates a `CLAUDE.md`.
3. **`claude plugin update` compares `version`, not content**, and does nothing on an unchanged
   version. The recipe never calls it: it rebuilds the binary and the payload on each run.

## Two images, not one

The test image has no Rust toolchain, no `cargo` and no source tree. An adopter receives a plugin
payload and does not build one, so the Linux binary is compiled in a separate, throwaway official
`rust` container that mounts this checkout read-only and follows `rust-toolchain.toml`. The cargo
target directory under `docker/testbed/.build/` is kept between runs as a cache.

```
docker/testbed/
├── Dockerfile               # test image: no toolchain, receives the payload
├── Dockerfile.dockerignore  # keeps the build context small (repo root)
├── .gitignore               # .build/ (staged binary and payload) is never committed
└── README.md                # this file
```

The payload is single-architecture: `plugin/bin/puck` and the two manifests, nothing else.
`plugin/bin/` is a documented plugin component: the
[plugins reference](https://code.claude.com/docs/en/plugins/manifest-reference) lists `bin/` as executables
added to the Bash tool's `PATH` while the plugin is enabled.

## What this does, and does not, prove

It proves: the compiled Linux binary runs, it sits at the expected path in the payload, `PATH`
resolves `puck` to it, the Claude Code CLI installs and runs in the same image, and none of this
reaches back into the workspace that built it.

It does **not** prove that the plugin installs through Claude Code, or that its skills, agents, rules
or hooks load: none of them is in the payload and no plugin command is run.

## Run it

```
just stage-plugin
just test-plugin                    # builds for the host architecture
just test-plugin linux/amd64        # override
```

The run prints `which puck`, `puck --version` and `claude --version`.

To build the test image directly, after a `just test-plugin` run has staged the payload:

```
docker build -f docker/testbed/Dockerfile -t puck-testbed .
```

To check the no-`CLAUDE.md` property:

```
docker run --rm puck-testbed find / -name CLAUDE.md -not -path '*/node_modules/*'
docker run --rm puck-testbed sh -c 'ls -la ~/.claude ~/.claude/rules 2>&1'
```

## Authentication

`just test-plugin` wires no authentication, secret or token. Installing the CLI needs none; only
running `claude` interactively does.
