#!/usr/bin/env python3
"""`shader_cache.py CMD...` — CMD with the GPU tests' own NVIDIA shader cache (#3411).

Each GPU test is a process of its own, and the engine's pipeline cache is not opened in a
test, so the driver's disk cache is all that keeps a compiled pipeline between two of them.
Its default folder is shared with every program on the machine and stops taking entries once
full. The tests get their own, in the user's cache folder for rusty, which outlives the tree
and the run. The variables are CMD's alone.

The driver is told to skip its cleanup, so nothing but this bounds the folder: a run that finds
it past [`SIZE`] empties it. `make test-gpu` wraps its hardware run in this, never lavapipe's.
"""

from __future__ import annotations

import os
import shutil
import sys
from pathlib import Path

SIZE = 4_000_000_000  # 4 GB, and under 2^32


def folder(env) -> Path | None:
    """`$XDG_CACHE_HOME/rusty/gpu-test-shaders`, else under `~/.cache` (the engine's
    `user_cache`); `None` with neither variable set."""
    base = env.get("XDG_CACHE_HOME") or (env.get("HOME") and os.path.join(env["HOME"], ".cache"))
    return Path(base).absolute() / "rusty" / "gpu-test-shaders" if base else None


def used(path: Path) -> int:
    total = 0
    for parent, _, files in os.walk(path):
        for name in files:
            try:
                total += os.lstat(os.path.join(parent, name)).st_size
            except OSError:  # another run's driver moved it
                pass
    return total


def prepare(path: Path, size: int = SIZE) -> None:
    """The folder, made, and first emptied when it holds more than `size` bytes."""
    held = used(path)
    if held > size:
        shutil.rmtree(path, ignore_errors=True)
        print(f"shader-cache: {path} held {held / 1e9:.1f} GB, past its size: emptied, so this run "
              f"compiles every pipeline again", file=sys.stderr)
    path.mkdir(parents=True, exist_ok=True)


def variables(path: Path) -> dict[str, str]:
    return {"__GL_SHADER_DISK_CACHE": "1", "__GL_SHADER_DISK_CACHE_PATH": str(path),
            "__GL_SHADER_DISK_CACHE_SIZE": str(SIZE), "__GL_SHADER_DISK_CACHE_SKIP_CLEANUP": "1"}


def main(argv: list[str]) -> int:
    if not argv:
        print("usage: shader_cache.py CMD...", file=sys.stderr)
        return 2
    env = dict(os.environ)
    path = folder(env)
    if path is not None:
        try:
            prepare(path)
            env.update(variables(path))
        except OSError as e:  # a slow run, not a failed one
            print(f"shader-cache: no cache at {path} ({e.strerror or e}): running without", file=sys.stderr)
    os.execvpe(argv[0], argv, env)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
