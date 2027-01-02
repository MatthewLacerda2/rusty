#!/usr/bin/env python3
"""`shader-cost.py [--base REF]`: compiled shader size per entry point, and its change against `REF`.

`make shader-cost [BASE=<ref>]` is this. The `shader-cost` binary is built once, from
this checkout; with `--base` it measures this tree's `engine/shaders/` and the **merge
base** of `REF` and `HEAD`'s, so a branch behind `main` never answers for what `main`
changed. `REF` and `HEAD` are the worktree `make` was called from, and the first line
names both commits by sha. The base is a detached worktree under `.claude/worktrees/`
(`bench/trees.py`, taken and locked as `make bench-ab` does) read as a shader directory
by the same binary, so a `REF` from before the binary existed measures too. A shader
that does not measure in one tree reads `failed (head)` or `failed (base)`, never `gone`
or `new`.

A signal, never a gate (CLAUDE.md, *Gates vs. signals*): it runs on request, never in CI.
Exits 0 with a table, 1 when nothing could be measured or a shader failed in the head,
2 on a usage error.
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
from pathlib import Path

from bench import trees
import shadercost

TREE = "shader-cost-base"
ASSEMBLERS = ("crates/postfx/src/effects", "crates/render/src/postfx/effects")


def measure(shaders: str | None) -> tuple[dict, dict]:
    """The binary's rows and failed shaders for a shader directory (this tree's when `None`)."""
    cmd = ["cargo", "run", "--quiet", "--locked", "--features", "dev", "--bin", "shader-cost", "--"]
    done = subprocess.run(cmd + (["--shaders", shaders] if shaders else []), text=True, capture_output=True)
    if done.returncode != 0:
        raise RuntimeError(done.stderr.strip() or "shader-cost failed")
    return shadercost.parse(done.stdout)


def git(*argv: str) -> str:
    """`git` in the worktree `make` was called from: `HEAD` and a branch name are its own."""
    return trees.run(["git", *argv], cwd=Path.cwd()).strip()


def commits(ref: str) -> tuple[str, str, bool]:
    """The merge base of `ref` and `HEAD`, `HEAD`, and whether the tree holds uncommitted changes."""
    head = git("rev-parse", "--verify", "HEAD^{commit}")
    git("rev-parse", "--verify", f"{ref}^{{commit}}")
    changes = git("status", "--porcelain", "--untracked-files=all").splitlines()
    dirty = any(not l.startswith("??") or l.endswith(".wgsl") for l in changes)
    return git("merge-base", ref, "HEAD"), head, dirty


def heading(ref: str, base: str, head: str, dirty: bool) -> str:
    return (f"shader-cost: base {base[:12]} (merge base of {ref} and HEAD) vs head {head[:12]}"
            f"{' (with uncommitted changes)' if dirty else ''}")


def assembler_moved(base: str) -> bool:
    """Whether the Rust assembling the two code-built shaders differs from `base` (tests left out)."""
    names = git("diff", "--name-only", base, "--", *ASSEMBLERS).splitlines()
    return any(not is_test(n) for n in names)


def is_test(name: str) -> bool:
    """A test file by where it is: a `tests`, `pack_tests` or `gpu` directory, or `*tests.rs`, `*fixture.rs`."""
    path = Path(name)
    return (path.name.endswith(("tests.rs", "fixture.rs"))
            or any(d in ("tests", "pack_tests", "gpu") for d in path.parent.parts))


def main(argv=None) -> int:
    p = argparse.ArgumentParser(prog="shader-cost.py")
    p.add_argument("--base", help="a ref (origin/main, a sha); this tree is set against its merge base with HEAD")
    given = p.parse_args(argv)
    root, me, locked = trees.main_checkout(), os.getpid(), []
    try:
        head, head_failed = measure(None)
        base, base_failed, said, skip = None, {}, "", frozenset()
        if given.base:
            sha, head_sha, dirty = commits(given.base)
            tree = trees.take(root, TREE, sha, me, locked)
            base, base_failed = measure(str(tree / "engine" / "shaders"))
            said = heading(given.base, sha, head_sha, dirty)
            skip = frozenset(shadercost.ASSEMBLED) if assembler_moved(sha) else skip
    except RuntimeError as e:
        print(f"shader-cost: {e}", file=sys.stderr)
        return 1
    finally:
        for tree in locked:
            trees.unlock(root, tree, me)
    if base is None:
        print(shadercost.table((s, e, i, n) for (s, e), (i, n) in sorted(head.items())))
        text, flagged = "", []
    else:
        print(said + "\n")
        text, flagged = shadercost.compare(base, head, base_failed, head_failed, skip)
        print(text)
        if flagged:
            print("\nFlagged (paste these rows into the PR):\n")
            print("\n".join(flagged))
    if head_failed:
        print(f"\nshader-cost: {len(head_failed)} shader(s) failed to measure in the head:", file=sys.stderr)
        for shader, why in sorted(head_failed.items()):
            print(f"  {shader}: {why}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
