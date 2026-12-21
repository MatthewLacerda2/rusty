"""`make test-gpu PR=<n>`'s one warm tree (#2934).

It used to check each PR's head out in a `pr-<n>-head` tree and delete that tree's
`target/debug` after a green run, so seven runs in a batch were seven cold builds
of the `dev` test profile, about 45 minutes each on the desktop. Now one tree,
[`trees.GPU_TREE`], is re-pointed to each PR's head and its build is kept, so the
next run recompiles only what the two heads differ by (as `bench-main` is kept
for `make bench-ab`; `make reclaim` keeps it by name).

**The run proves the PR's head merged with `main`, exactly.** The head and `main`
are fetched by sha ([`trees.fetch`]), the merge commit is built without touching
the tree (`git merge-tree --write-tree`, then `git commit-tree` with both parents:
[`merge_commit`]), and that one commit is checked out, so only the files that
differ from the last run get new modification times and cargo rebuilds no more than
that. A conflict refuses, saying to update the branch. Before the checkout the tree
is made clean ([`clean`]: a leftover `index.lock`, an open merge, `reset --hard`,
`clean -fd`, never `-x`, so `target/` stays), and [`prove`] asks that `HEAD` holds
both commits and `git status --porcelain` is empty *before* any test starts.

**Two runs never share the tree** ([`hold`]): an `flock` on `test-gpu.lock` in the
git directory, held for the whole run, tests included: the tests run as a child
that inherits the lock's descriptor ([`run_tests`]), so a killed parent leaves
the lock held until the build and the tests have ended. A second run refuses at
once naming the first's PID and PR, rather than swapping sources under a build.
Any live `make bench-ab` (its timed-run lock), whatever PR it measures, refuses
too: a build beside timed legs spoils them.

**Disk** ([`disk`]), checked after the lock, the fetch and the merge commit (a
wrong number, no network or a conflict costs nothing) and before the checkout. A
warm run needs [`space.WARM_FREE`] free; a run whose `Cargo.lock` or
`rust-toolchain.toml` differs from the commit the tree was last built at needs
the cold figure, as does one whose warm `target/debug` is over
[`space.WARM_MAX`] (deleted first, and said). When free space is short for the run's
need, the warm build is deleted only if `free + build >= the cold need`, and said;
otherwise the run refuses and keeps it.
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
BUILT_AT = ".built-at"  # in the tree's `target/`: the commit its build was last started at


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
    """Why a live `make bench-ab` (any PR's) stops this run, or `None`."""
    holder = flock.holder(root / refuse.LOCK)
    if holder is not None:
        return (f"a `make bench-ab` run (PID {holder}) holds {root / refuse.LOCK}: a build beside timed "
                f"legs spoils them, so wait for it to end")
    return None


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
    git(["git", "-C", str(tree), "clean", "--quiet", "-fd"])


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


def toolchain_changed(tree: Path, sha: str, git=trees.run) -> bool:
    """Does `Cargo.lock` or `rust-toolchain.toml` differ between the commit the tree was last built at and `sha`?
    Unknown counts as yes."""
    built = tree / "target" / BUILT_AT
    if not (tree / "target" / "debug").exists():
        return False
    try:
        old = built.read_text().strip()
        git(["git", "-C", str(tree), "diff", "--quiet", old, sha, "--", "Cargo.lock", "rust-toolchain.toml"])
    except (OSError, RuntimeError):
        return True
    return False


def disk(root: Path, tree: Path, changed: bool, what: str, run, free=None) -> list[str]:
    """The disk check; returns the lines saying what it deleted, raises `refused: ...` when the run does not fit.

    The warm `target/debug` goes first when over [`space.WARM_MAX`]; then a warm run needs
    [`space.WARM_FREE`] free, a cold one (`changed`, or the build gone) [`space.COLD_FREE`]. Short of its
    need, the build is deleted only when `free + build` reaches the cold figure: else it stays."""
    free = free or (lambda p: shutil.disk_usage(p).free)
    base = root / ".claude" / "worktrees"
    where = base if base.is_dir() else root
    debug = tree / "target" / "debug"
    said = []
    build = space.du(debug, run)
    if build > space.WARM_MAX:
        shutil.rmtree(debug, ignore_errors=True)
        said.append(f"the warm {debug} was {space.gib(build)}, over {space.gib(space.WARM_MAX)}: deleted, "
                    f"this run builds it cold")
        build = 0
    need = space.WARM_FREE if build and not changed else space.COLD_FREE
    left = free(where)
    if left >= need:
        return said
    if build and left + build >= space.COLD_FREE:
        shutil.rmtree(debug, ignore_errors=True)
        said.append(f"{space.gib(left)} free is short for {what} (needs {space.gib(need)}): the warm {debug} "
                    f"({space.gib(build)}) was deleted, this run builds it cold")
        return said
    kept = f"; deleting the warm {debug} ({space.gib(build)}) would not make room, so it stays" if build else ""
    raise RuntimeError(f"refused: {space.gib(left)} free on the disk holding {base}, and {what} needs "
                       f"{space.gib(need)}{kept}: {space.advice(root, run)}")


def prove(tree: Path, pr_sha: str, main_sha: str, git=trees.run) -> str:
    """The tree's `HEAD`, once it holds both the PR's head and `main`'s and the tree is clean; else raises."""
    head = git(["git", "-C", str(tree), "rev-parse", "HEAD"]).strip()
    for name, sha in (("the PR's head", pr_sha), ("main", main_sha)):
        try:
            git(["git", "-C", str(tree), "merge-base", "--is-ancestor", sha, head])
        except RuntimeError:
            raise RuntimeError(f"{tree} is at {head[:9]}, which does not hold {name} {sha[:9]}: not running") from None
    dirty = git(["git", "-C", str(tree), "status", "--porcelain"]).strip()
    if dirty:
        raise RuntimeError(f"{tree} is not exactly the merge ({dirty.splitlines()[0]} ...): not running")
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
    for line in disk(root, tree, toolchain_changed(tree, merged, git), f"`make test-gpu PR={pr}`'s dev test build",
                     run, free):
        print(f"pr-tree: {line}", flush=True, file=sys.stderr)
    trees.checkout(root, trees.GPU_TREE, merged, git)
    head = prove(tree, pr_sha, main_sha, git)
    (tree / "target").mkdir(exist_ok=True)
    (tree / "target" / BUILT_AT).write_text(head + "\n")
    return tree, head


def run_tests(tree: Path, argv: list[str], handle=None) -> int:
    """`argv` in `tree`, building into its own `target/` (never an exported shared dir).

    The child inherits the lock's descriptor, so the lock outlives a killed parent."""
    env = trees.build_env()
    env["CARGO_TARGET_DIR"] = str(tree / "target")
    keep = (handle.fileno(),) if handle is not None else ()
    return subprocess.run(argv, cwd=tree, env=env, pass_fds=keep).returncode
