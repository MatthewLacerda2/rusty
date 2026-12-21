"""`make test-gpu PR=<n>`'s one warm tree (#2934).

It used to check each PR's head out in a `pr-<n>-head` tree and delete that tree's
`target/debug` after a green run, so seven runs in a batch were seven cold builds
of the `dev` test profile, about 45 minutes each on the desktop. Now one tree,
[`trees.GPU_TREE`], is re-pointed to each PR's head and its build is kept, so the
next run recompiles only what the two heads differ by (as `bench-main` is kept
for `make bench-ab`; `make reclaim` keeps it by name).

**The run proves the PR's head merged with `main`, exactly.** The head and `main`
are fetched by sha ([`trees.fetch`]), the head is checked out and `main`
merged in, locally and never pushed ([`trees.merge_main`]), and [`prove`] checks
both commits are ancestors of the tree's `HEAD` *before* any test starts. A
conflict refuses, saying to update the branch.

**Two runs never share the tree** ([`hold`]): an `flock` on `test-gpu.lock` in the
git directory, held for the whole run, tests included, because the run executes
the tests as a child of this process. A second run refuses at once naming the
first's PID and PR, rather than swapping sources under a build. A live `make
bench-ab` lock on the tree refuses too.

**Disk:** a green run no longer deletes the build. Before a run the free space
is checked as for any heavy build ([`space.refusal`]), the warm `target/debug`
counted as built; only when the disk is short for that does the run delete the
warm `target/debug` ([`free_if_short`]), say so, and check again from cold.
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
from pathlib import Path

from bench import space, trees
from merging.watch import lock as flock

LOCK = "test-gpu.lock"


def hold(root: Path, pr: int):
    """The lock handle with this run's PID and PR written in it, or raises naming the holder."""
    path = trees.common_dir(root) / LOCK
    handle, pid = flock.hold(path)
    if handle is None:
        raise RuntimeError(f"another `make test-gpu PR=` run holds the one warm tree ({pid}): wait for it "
                           f"to end, then run `make test-gpu PR={pr}` again")
    handle.seek(0)
    handle.truncate()
    handle.write(f"PID {os.getpid()} (PR #{pr})\n")
    handle.flush()
    return handle


def free_if_short(root: Path, tree: Path, what: str, run, free=None) -> str | None:
    """Disk check for the run; the warm build is deleted, said, only when that alone makes room.

    Returns the line to print when it deleted, `None` when nothing was needed;
    raises the refusal when even a cold build would not fit."""
    if not space.refusal(root, [(tree, "debug")], what, run, free):
        return None
    debug = tree / "target" / "debug"
    if debug.exists():
        shutil.rmtree(debug, ignore_errors=True)
        said = space.refusal(root, [(tree, "debug")], what, run, free)
        if said:
            raise RuntimeError(f"refused: {said}")
        return f"the disk was short, so the warm {debug} (the dev test build) was deleted: this run builds it cold"
    raise RuntimeError(f"refused: {space.refusal(root, [(tree, 'debug')], what, run, free)}")


def prove(tree: Path, pr_sha: str, main_sha: str, git=trees.run) -> str:
    """The tree's `HEAD`, once it holds both the PR's head and `main`'s; else raises."""
    head = git(["git", "-C", str(tree), "rev-parse", "HEAD"]).strip()
    for name, sha in (("the PR's head", pr_sha), ("main", main_sha)):
        try:
            git(["git", "-C", str(tree), "merge-base", "--is-ancestor", sha, head])
        except RuntimeError:
            raise RuntimeError(f"{tree} is at {head[:9]}, which does not hold {name} {sha[:9]}: not running") from None
    return head


def prepare(root: Path, pr: int, git=trees.run) -> tuple[Path, str]:
    """The warm tree at PR `pr`'s head merged with `main`, proved; `(tree, merged sha)`."""
    tree = trees.path(root, trees.GPU_TREE)
    owner = trees.held_by_run(root, tree)
    if owner is not None:
        raise RuntimeError(f"{tree} is locked by a live `make bench-ab` run ({trees.LOCK_REASON} {owner}): "
                           f"wait for it to end")
    said = free_if_short(root, tree, f"`make test-gpu PR={pr}`'s dev test build", subprocess.run)
    if said:
        print(f"pr-tree: {said}", flush=True, file=sys.stderr)
    main_sha, pr_sha = trees.fetch(pr, git, again=f"`make test-gpu PR={pr}`")
    trees.checkout(root, trees.GPU_TREE, pr_sha, git)
    trees.merge_main(tree, pr, main_sha, git)
    return tree, prove(tree, pr_sha, main_sha, git)


def run_tests(tree: Path, argv: list[str]) -> int:
    """`argv` in `tree`, building into its own `target/` (never an exported shared dir)."""
    env = trees.build_env()
    env["CARGO_TARGET_DIR"] = str(tree / "target")
    return subprocess.run(argv, cwd=tree, env=env).returncode
