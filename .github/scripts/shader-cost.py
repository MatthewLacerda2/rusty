#!/usr/bin/env python3
"""`shader-cost.py [--base REF]`: compiled shader size per entry point, and its change against `REF`.

`make shader-cost [BASE=<ref>]` is this. The `shader-cost` binary is built once, from
this checkout; with `--base` it measures this tree's `engine/shaders/` and `REF`'s,
the latter a detached worktree under `.claude/worktrees/` (`bench/trees.py`, as `make
bench-ab` uses) read as a shader directory by the same binary, so a `REF` from before
the binary existed measures too. A shader the head's composer cannot compose from
`REF`'s files is a `failed` line, not a row.

A signal, never a gate (CLAUDE.md, *Gates vs. signals*): it runs on request, never in CI.
Exits 0 with a table, 1 when nothing could be measured, 2 on a usage error.
"""

from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path

from bench import trees
import shadercost

TREE = "shader-cost-base"


def measure(shaders: str | None) -> tuple[dict, str]:
    """The binary's rows for a shader directory (this tree's when `None`), and its stderr."""
    cmd = ["cargo", "run", "--quiet", "--locked", "--features", "dev", "--bin", "shader-cost", "--"]
    done = subprocess.run(cmd + (["--shaders", shaders] if shaders else []), text=True, capture_output=True)
    if done.returncode != 0:
        raise RuntimeError(done.stderr.strip() or "shader-cost failed")
    return shadercost.parse(done.stdout), done.stderr.strip()


def base_dir(ref: str) -> str:
    """`ref`'s `engine/shaders` in a detached worktree (the tree is reused by the next run)."""
    root = trees.main_checkout()
    sha = trees.run(["git", "rev-parse", "--verify", f"{ref}^{{commit}}"], cwd=root).strip()
    return str(trees.checkout(root, TREE, sha) / "engine" / "shaders")


def main(argv=None) -> int:
    p = argparse.ArgumentParser(prog="shader-cost.py")
    p.add_argument("--base", help="a ref (origin/main, a sha) to set this tree's sizes against")
    given = p.parse_args(argv)
    try:
        head, head_err = measure(None)
        base, base_err = measure(base_dir(given.base)) if given.base else (None, "")
    except RuntimeError as e:
        print(f"shader-cost: {e}", file=sys.stderr)
        return 1
    for line in (head_err, base_err):
        if line:
            print(line, file=sys.stderr)
    if base is None:
        print(shadercost.table((s, e, i, n) for (s, e), (i, n) in sorted(head.items())))
        return 0
    text, flagged = shadercost.compare(base, head)
    print(text)
    if flagged:
        print("\nFlagged (paste these rows into the PR):\n")
        print("\n".join(flagged))
    return 0


if __name__ == "__main__":
    sys.exit(main())
