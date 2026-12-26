"""`make test-gpu PR=<n>`'s one tree (#2934).

It used to check each PR's head out in a `pr-<n>-head` tree. Now one tree,
[`trees.GPU_TREE`], is re-pointed to each PR's head and `make reclaim` keeps it by
name, as it keeps `bench-main`. Its `target/debug` is **not** kept after a green run
(about 14 GB on a disk that runs near full, for under 4 minutes saved: the run is
its tests, 43 minutes at two at a time and about 22 at four, `make test-gpu`'s
`desktop` profile). A red run keeps the build for the fix's re-run, and only for
that PR's: `target/test-gpu-pr` names the PR the build is for, and another PR's run
deletes it first, saying so ([`stale_build`]), so its disk check charges the cold figure.

**The run proves the PR's head merged with `main`, exactly.** The head and `main`
are fetched by sha ([`trees.fetch`]), the merge commit is built without touching
the tree (`git merge-tree --write-tree`, then `git commit-tree` with both parents:
[`merge_commit`]), and that one commit is checked out. A conflict refuses, saying to
update the branch. Before the checkout the tree
is made clean ([`clean`]: a leftover `index.lock`, an open merge, `reset --hard`,
then `clean -ffdx -e /target`, which also removes ignored files, so none of the
previous PR's seeded files reach the next PR's tests; `target/` alone is kept), and
[`prove`] asks that `HEAD` holds both commits and `git status --porcelain --ignored`
shows nothing but `target/` *before* any test starts.

**Two runs never share the tree** ([`hold`]): an `flock` on `test-gpu.lock` in the
git directory, held for the whole run, tests included: the tests run as a child
that inherits the lock's descriptor ([`run_tests`]), so a killed parent leaves
the lock held until the build and the tests have ended. A second run refuses at
once naming the first's PID and PR, rather than swapping sources under a build.
Any live `make bench-ab` (its timed-run lock), whatever PR it measures, refuses
too: a build beside timed legs spoils them. Its `BUILD=1`, which only compiles,
does not (`bench/ahead.py`), but beside one the memory floor is asked and what it
still has to write is counted ([`beside_a_build`]).

**Disk**: checked after the lock, the fetch and the merge commit (a wrong number,
no network or a conflict costs nothing) and before the checkout, as the cold
`dev` build's figure less what an unfinished run left built (`space.refusal`).
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
from pathlib import Path

from bench import refuse, space, trees
from merging.watch import lock as flock

LOCK = "test-gpu.lock"
BUILD_FOR = "test-gpu-pr"  # inside `target/`: the PR the kept `target/debug` was built for


def hold(root: Path, pr: int):
    """The lock handle with this run's PID and PR written in it, or raises naming the holder or the OS error."""
    path = trees.common_dir(root) / LOCK
    try:
        handle, pid = flock.hold(path)
    except OSError as e:
        raise RuntimeError(f"could not take the lock {path} ({e.strerror or e}): fix that, then run "
                           f"`make test-gpu PR={pr}` again") from None
    if handle is None:
        raise RuntimeError(f"another `make test-gpu PR=` run holds the one warm tree ({pid}): wait for it "
                           f"to end, then run `make test-gpu PR={pr}` again")
    handle.seek(0)
    handle.truncate()
    handle.write(f"PID {os.getpid()} (PR #{pr})\n")
    handle.flush()
    return handle


def bench_refusal(root: Path) -> str | None:
    """Why a live `make bench-ab` (any PR's) stops this run, or `None`. A `BUILD=1` does
    not: it times nothing (`refuse.only_builds`, #3131)."""
    holder = flock.holder(root / refuse.LOCK)
    if holder is not None and not refuse.only_builds(holder):
        return (f"a `make bench-ab` run (PID {holder}) holds {root / refuse.LOCK}: a build beside timed "
                f"legs spoils them, so wait for it to end")
    return None


def beside_a_build(root: Path) -> list[tuple]:
    """A live `BUILD=1`'s builds, to fit on the disk beside this run's (`space.refusal`'s
    shape), `[]` with none; raises when the two runs lack memory to run side by side."""
    prs = refuse.built_prs(flock.holder(root / refuse.LOCK))
    if not prs:
        return []
    left = space.short_of_memory()
    if left is not None:
        spaced = " ".join(map(str, prs))
        named = f"PR={prs[0]}" if len(prs) == 1 else f'PRS="{spaced}"'
        raise RuntimeError(f"refused: a `make bench-ab {named} BUILD=1` is going and {space.gib(left)} of memory "
                           f"is available, under the {space.gib(space.MEMORY)} the tests need beside it: "
                           f"run them after it")
    names = (trees.MAIN_TREE, *map(trees.pr_tree, prs))
    return [(trees.path(root, name), "release", trees.BUILT) for name in names]


def clean(tree: Path, git=trees.run) -> None:
    """The tree back to its last commit, `target/` kept: a half-switched checkout, an open merge,
    a leftover `index.lock` and untracked files never reach the run."""
    if not (tree / ".git").exists():
        return
    gitdir = Path(git(["git", "-C", str(tree), "rev-parse", "--absolute-git-dir"]).strip())
    (gitdir / "index.lock").unlink(missing_ok=True)
    if (gitdir / "MERGE_HEAD").exists():
        git(["git", "-C", str(tree), "merge", "--abort"])
    git(["git", "-C", str(tree), "reset", "--quiet", "--hard"])
    git(["git", "-C", str(tree), "clean", "--quiet", "-ffdx", "-e", "/target"])


def stale_build(tree: Path, pr: int) -> None:
    """Deletes `target/debug` unless it was left by a run of PR `pr`, saying so."""
    target = tree / "target"
    note = target / BUILD_FOR
    built_for = note.read_text().strip() if note.exists() else None
    if str(pr) not in (built_for or "").split() and (target / "debug").exists():
        shutil.rmtree(target / "debug", ignore_errors=True)
        print(f"pr-tree: {target}/debug was built for PR #{built_for or '?'}, not #{pr}: deleted, "
              f"so this run builds cold", file=sys.stderr)


def note_build(tree: Path, pr: int) -> None:
    """Notes in `target/` the PR this run's build is for."""
    (tree / "target").mkdir(parents=True, exist_ok=True)
    (tree / "target" / BUILD_FOR).write_text(f"{pr}\n")


def merge_commit(root: Path, pr: int, pr_sha: str, main_sha: str, git=trees.run) -> str:
    """A commit of `main_sha` merged into `pr_sha` (parents: both), built without any worktree; never pushed.

    A conflict refuses: the branch is updated, not the run."""
    try:
        made = git(["git", "-C", str(root), "merge-tree", "--write-tree", pr_sha, main_sha])
    except RuntimeError as e:
        raise RuntimeError(f"PR #{pr} does not merge cleanly with main {main_sha[:9]}: update the branch "
                           f"from main, then run `make test-gpu PR={pr}` again ({e})") from None
    merged = made.split("\n", 1)[0].strip()
    return git(["git", "-C", str(root), *trees.MERGER, "commit-tree", merged, "-p", pr_sha, "-p", main_sha,
                "-m", f"test-gpu: PR #{pr} merged with main {main_sha[:9]}"]).strip()


def prove(tree: Path, pr_sha: str, main_sha: str, git=trees.run) -> str:
    """The tree's `HEAD`, once it holds both the PR's head and `main`'s and the tree is clean; else raises."""
    head = git(["git", "-C", str(tree), "rev-parse", "HEAD"]).strip()
    for name, sha in (("the PR's head", pr_sha), ("main", main_sha)):
        try:
            git(["git", "-C", str(tree), "merge-base", "--is-ancestor", sha, head])
        except RuntimeError:
            raise RuntimeError(f"{tree} is at {head[:9]}, which does not hold {name} {sha[:9]}: not running") from None
    lines = git(["git", "-C", str(tree), "status", "--porcelain", "--ignored"]).splitlines()
    dirty = [ln for ln in lines if ln.strip() != "!! target/"]
    if dirty:
        raise RuntimeError(f"{tree} is not exactly the merge ({dirty[0]} ...): not running")
    return head


def prepare(root: Path, pr: int, git=trees.run, run=subprocess.run, free=None) -> tuple[Path, str]:
    """The warm tree at PR `pr`'s head merged with `main`, proved; `(tree, merged sha)`.

    Every git call runs in the main checkout `root`, wherever this is started from."""
    inner = git
    git = lambda argv, **kw: inner(argv, **{"cwd": root, **kw})  # noqa: E731
    tree = trees.path(root, trees.GPU_TREE)
    busy = bench_refusal(root)
    if busy:
        raise RuntimeError(busy)
    owner = trees.held_by_run(root, tree)
    if owner is not None:
        raise RuntimeError(f"{tree} is locked by a live `make bench-ab` run ({trees.LOCK_REASON} {owner}): "
                           f"wait for it to end")
    main_sha, pr_sha = trees.fetch(pr, git, again=f"`make test-gpu PR={pr}`")
    merged = merge_commit(root, pr, pr_sha, main_sha, git)
    clean(tree, git)
    stale_build(tree, pr)
    builds = [(tree, "debug"), *beside_a_build(root)]
    said = space.refusal(root, builds, f"`make test-gpu PR={pr}`'s dev test build", run, free)
    if said:
        raise RuntimeError(f"refused: {said}")
    trees.checkout(root, trees.GPU_TREE, merged, git)
    note_build(tree, pr)
    head = prove(tree, pr_sha, main_sha, git)
    return tree, head


def run_tests(tree: Path, argv: list[str], handle=None) -> int:
    """`argv` in `tree`, building into its own `target/` (never an exported shared dir).

    The child inherits the lock's descriptor, so the lock outlives a killed parent. A green
    run deletes `target/debug` and says so; a red one keeps it for the fix's re-run."""
    env = trees.build_env()
    env["CARGO_TARGET_DIR"] = str(tree / "target")
    keep = (handle.fileno(),) if handle is not None else ()
    code = subprocess.run(argv, cwd=tree, env=env, pass_fds=keep).returncode
    if code == 0:
        shutil.rmtree(tree / "target" / "debug", ignore_errors=True)
        print(f"pr-tree: green, so {tree}/target/debug (the dev test build) is deleted; a re-run rebuilds it",
              file=sys.stderr)
    return code
