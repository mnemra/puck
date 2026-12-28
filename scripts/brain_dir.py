#!/usr/bin/env -S python3 -B
"""Where the `brain` checkout is: `$HOME/work/projects/brain`, or `$PUCK_BRAIN_DIR`.

This is the one reader of `PUCK_BRAIN_DIR` and the one place the default path is built.
`scripts/brain-dist-check`, `scripts/brain-source-check`, `just stage-plugin` and the
tests that need a real `brain` all take the directory from here, and hold it to their
own checks whichever way it was named.

Run alone it takes no arguments and prints the directory on stdout (exit 0), or a
`REFUSED:` line on stderr (exit 1).

`PUCK_BRAIN_DIR` set at all replaces the default: empty, relative, holding a newline or
not an existing directory is refused, never a fall back (control-integrity CI1).
"""

import os
import sys

VAR = "PUCK_BRAIN_DIR"
DEFAULT = "$HOME/work/projects/brain"


def checkout():
    """The brain checkout's absolute path; `ValueError` says why there is none."""
    value = os.environ.get(VAR)
    if value is None:
        home = os.environ.get("HOME", "")
        if not home or not os.path.isabs(home):
            raise ValueError(f"HOME is unset, empty or relative ({home!r}); cannot resolve {DEFAULT}")
        return os.path.join(home, "work", "projects", "brain")
    if not value:
        raise ValueError(f"{VAR} is set but empty; unset it to use {DEFAULT}")
    if not os.path.isabs(value):
        raise ValueError(f"{VAR} is relative ({value!r}); give an absolute path")
    # A shell's `$(...)` drops trailing newlines, so the recipe would copy from a
    # different directory than the one checked.
    if "\n" in value or "\r" in value:
        raise ValueError(f"{VAR} holds a newline ({value!r})")
    if not os.path.isdir(value):
        raise ValueError(f"{VAR} is not an existing directory: {value!r}")
    return value


def main():
    try:
        print(checkout())
    except ValueError as why:
        print(f"brain_dir: REFUSED: {why}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
