#!/usr/bin/env python3
"""`pr-tree.py N [-- CMD...]` — PR #N's head merged with `main` in the one GPU-test tree (#2934).

`make test-gpu PR=<n>` runs here: the tree `test-gpu` under `.claude/worktrees/`
holds the PR's head (read from origin's `refs/pull/<n>/head` by sha) with `main`
merged in, as one commit built locally (never pushed) and checked out once; both are
proved ancestors of the tree's `HEAD` and the tree is clean, and `CMD` then runs in it, building into the tree's own `target/`.
A green run deletes the tree's `target/debug`, a red one keeps it (`bench/gpu_tree.py` says why,
and why a second run refuses while one holds the tree).
Without `CMD` it prints the tree's path and holds nothing afterwards.

`pr-tree.py --shared [--post] N... -- CMD...` is `make test-gpu PRS="..."`: several
heads on that one tree, one run (`bench/gpu_share.py`).

Exits 1 on a refusal or a failed fetch, merge or proof, printing nothing on
stdout, the reason on stderr; with `CMD`, `CMD`'s own status.

A caller that saw exit 1 and no output at all (#2436, twice) had redirected the
run's output into a file on the full disk: the reason could not be written there.
The space check refuses while there is still room to say why.
"""

from __future__ import annotations

import subprocess
import sys

from bench import gpu_share, gpu_tree, space, trees


SHARED_USAGE = "usage: pr-tree.py --shared [--post] PR... -- CMD... -E FILTER"


def main(argv) -> int:
    cmd = argv[argv.index("--") + 1:] if "--" in argv else []
    argv = argv[:argv.index("--")] if "--" in argv else argv
    if argv[:1] == ["--shared"]:
        prs = [a for a in argv[1:] if a != "--post"]
        if not prs or not all(a.isdigit() for a in prs) or "-E" not in cmd:
            print(SHARED_USAGE, file=sys.stderr)
            return 2
        return gpu_share.command(list(dict.fromkeys(map(int, prs))), cmd, "--post" in argv)
    if len(argv) != 1 or not argv[0].isdigit():
        print("usage: pr-tree.py PR [-- CMD...]", file=sys.stderr)
        return 2
    pr = int(argv[0])
    root = None
    try:
        root = trees.main_checkout()
        handle = gpu_tree.hold(root, pr)
    except RuntimeError as e:
        print(f"pr-tree: {e}", file=sys.stderr)
        return 1
    try:
        tree, head = gpu_tree.prepare(root, pr)
    except RuntimeError as e:
        handle.close()
        said = str(e)
        if root is not None and space.said_full(said) and not said.startswith("refused"):
            said = space.full(said, root, subprocess.run)
        print(f"pr-tree: {said}", file=sys.stderr)
        return 1
    print(f"pr-tree: PR #{pr} merged with main at {head[:9]} in {tree}", file=sys.stderr)
    if not cmd:
        print(tree)
        return 0
    try:
        return gpu_tree.run_tests(tree, cmd, handle)
    finally:
        handle.close()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
