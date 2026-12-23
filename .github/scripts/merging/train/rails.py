"""The train's branch on GitHub: push it, dispatch the gates on it, delete it, and sweep up a restart's leftovers.

`merge-train/*` branches are the queue's own throwaways: nobody else writes
them, one watch at a time holds the lock (#928), and `main-health` reads only
`main`'s runs, so a red train files nothing. Pushing one is never a force: a
branch of the same name left behind is deleted first. The gates run by
`workflow_dispatch` (`ci.yml`, `lint.yml`), the same two workflows a pull request
runs, with the train's `main` as `base`: the diff from it to the tip is the union of
the members', so CI runs the tests any of them can break, and no other (#3007).
"""

from __future__ import annotations

import subprocess
import time

from merging.queue import gitio, outcomes, proof
from merging.train import build
from merging.verdict import github


PREFIX = "merge-train/"

# The workflows dispatched on a train: the ones whose gates the ruleset requires,
# in [`queue.proof.FILES`]' order (`lint` first). Cancelling a run instead of
# finishing it would need its id, which a dispatch does not return and the
# listing may not show yet (#1785's review).
DISPATCHED = tuple(proof.FILES.values())


def branch(train: build.Train) -> str:
    """`merge-train/<main>-<a>-<b>…`: one name per (main, members), readable in the Actions list."""
    return f"{PREFIX}{train.base[:7]}-{'-'.join(str(n) for n in train.numbers)}"


def left_behind(listing: str) -> list[str]:
    """The `merge-train/*` branches in `git ls-remote` output."""
    names = [line.split("\t", 1)[1] for line in listing.splitlines() if "\t" in line]
    return [n.removeprefix("refs/heads/") for n in names if n.startswith(f"refs/heads/{PREFIX}")]


def sweep(root: str) -> list[str]:
    """Delete every `merge-train/*` branch on GitHub; the names deleted. Called
    at a watch's launch, when no train can be in flight (the lock, #928).
    Housekeeping: GitHub not answering is a line said, and the watch goes on
    (#1785's review: it was a traceback, relaunched without limit)."""
    try:
        listed = gitio.remote("ls-remote", "origin", f"refs/heads/{PREFIX}*", cwd=root)
    except github.Unreachable as down:
        outcomes.say(f"could not list the merge trains left behind, so none was swept: {down}")
        return []
    gone = left_behind(listed.stdout) if listed.returncode == 0 else []
    return [name for name in gone if delete(name, root)]


def delete(name: str, root: str) -> bool:
    """Delete branch `name` on GitHub; whether it is gone. Never raises: it runs
    in a `finally` after the wait, and must not turn a verdict into a stop."""
    try:
        return gitio.remote("push", "--quiet", "origin", f":refs/heads/{name}", cwd=root).returncode == 0
    except github.Unreachable:
        return False


def push(train: build.Train, root: str) -> str | None:
    """Push the train's tip to its branch; why not, or `None`."""
    name = branch(train)
    if gitio.remote_head(name, root) is not None:
        delete(name, root)
    done = gitio.remote("push", "--quiet", "origin", f"{train.tip}:refs/heads/{name}", cwd=root)
    return None if done.returncode == 0 else f"could not push {name}: {done.stderr.strip()}"


def dispatch(repo: str, name: str, base: str, runner=subprocess.run, sleep=time.sleep) -> str | None:
    """Run the gating workflows on branch `name`, planned from its diff against
    `base` ([`queue.proof.dispatch`]); why not, or `None`."""
    return proof.dispatch(repo, name, DISPATCHED, (("base", base),), runner=runner, sleep=sleep)
