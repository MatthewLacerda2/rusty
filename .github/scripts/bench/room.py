"""Room on the disk for a run's trees, and what gives it back when they do not all fit
(#3132).

Every tree is built before the first leg, so a run of several pull requests holds all
their `target/`s at once. When they do not fit, each pull request's tree **this run
made** is stripped to its binaries as soon as it is built ([`strip`]: cargo's
intermediates are most of a tree, and nothing builds in it again), and removed once
its last leg is done, or once it is left out, and any still there when a timed run ends
(a leg skipped or never reached) ([`remove`]). The disk then holds one full build at a time beside
the binaries already made. A tree that was there before the run is never stripped or
removed, whatever it holds: another run's, a `BUILD=1`'s, or one with local changes.
`bench-main` is kept whoever made it.
"""

from __future__ import annotations

import shutil
import subprocess
from pathlib import Path

from bench import built, space, trees

# Cargo's intermediates under `target/release`; the binaries beside them stay.
INTERMEDIATES = ("deps", "build", ".fingerprint", "incremental", "examples")


def plan(root: Path, builds: list[tuple], made: frozenset, what: str, run) -> frozenset:
    """The trees to strip and remove: none when every build fits as it is, `made` when
    they fit only that way; raises with the refusal when not even then."""
    short = space.refusal(root, builds, what, run)
    if not short:
        return frozenset()
    if made:
        short = space.refusal(root, builds, what, run, stripped=made)
        if not short:
            return made
    raise RuntimeError(f"refused: {short}")


def strip(tree: Path) -> None:
    """`tree`'s release build down to its binaries."""
    for name in INTERMEDIATES:
        shutil.rmtree(tree / "target" / "release" / name, ignore_errors=True)


def remove(root: Path, tree: Path, pid: int, locked: list, say, git=None) -> None:
    """Removes `tree`, which this run made and locked (`locked`); git refuses one with
    local changes, which is then left, locked no longer, and said."""
    if tree not in locked:
        return
    git = git or trees.run
    trees.unlock(root, tree, pid)
    locked.remove(tree)
    try:
        git(["git", "-C", str(root), "worktree", "remove", str(tree)])
    except RuntimeError as e:
        say(f"bench-ab: {tree} not removed: {e}")


def check(root: Path, prs: list[int], bins: tuple, shas: dict, main_sha: str | None, beside: list,
          asked: str) -> frozenset:
    """The disk check for every build a run still has to make ([`plan`]): the PR trees to
    strip and remove. `prs`: the ones being built; `asked`: how the run was asked for. With
    several, a tree already built at its heads asks for nothing, and `shas` is read."""
    wanted = [(trees.path(root, trees.MAIN_TREE), [main_sha])]
    wanted += [(trees.path(root, trees.pr_tree(pr)), [main_sha, shas.get(pr)]) for pr in prs]
    several = asked.startswith("PRS=")
    if several:
        wanted = [(tree, heads) for tree, heads in wanted if not set(bins) <= built.noted(tree, heads)]
    made = frozenset(tree for tree, _ in wanted
                     if several and tree.name != trees.MAIN_TREE and not (tree / ".git").exists())
    # every binary the invocation links, the first included: a yard-only run's `play` in a
    # profile folder an earlier `bench-scenes` build filled is still counted (`space.EXTRA`)
    builds = [(tree, "release", bins) for tree, _ in wanted] + beside
    count = len(wanted) if several else "two"
    return plan(root, builds, made, f"`make bench-ab {asked}`'s {count} release builds", subprocess.run)
