#!/usr/bin/env python3
"""`pr-tree.py N [-- CMD...]` — PR #N's head merged with `main` in the one warm GPU-test tree (#2934).

`make test-gpu PR=<n>` runs here: the tree `test-gpu` under `.claude/worktrees/`
is re-pointed to the PR's head (read from origin's `refs/pull/<n>/head` by sha),
`main` is merged in locally (never pushed), both are proved ancestors of the
tree's `HEAD`, and `CMD` then runs in it, building into the tree's own `target/`.
The build is kept for the next PR (`bench/gpu_tree.py` says how, and why a second
run refuses while one holds the tree, and when the disk check deletes the build).
Without `CMD` it prints the tree's path and holds nothing afterwards.

Exits 1 on a refusal or a failed fetch, merge or proof, printing nothing on
stdout, the reason on stderr; with `CMD`, `CMD`'s own status.

A caller that saw exit 1 and no output at all (#2436, twice) had redirected the
run's output into a file on the full disk: the reason could not be written there.
The space check refuses while there is still room to say why.
"""

from __future__ import annotations

import subprocess
import sys

from bench import gpu_tree, space, trees


def main(argv) -> int:
    cmd = argv[argv.index("--") + 1:] if "--" in argv else []
    argv = argv[:argv.index("--")] if "--" in argv else argv
    if len(argv) != 1 or not argv[0].isdigit():
        print("usage: pr-tree.py PR [-- CMD...]", file=sys.stderr)
        return 2
    pr = int(argv[0])
    root = None
    try:
        root = trees.main_checkout()
        handle = gpu_tree.hold(root, pr)
        tree, head = gpu_tree.prepare(root, pr)
    except RuntimeError as e:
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
        return gpu_tree.run_tests(tree, cmd)
    finally:
        handle.close()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
