"""`make test-gpu PRS="a b c"`: several pull requests in one run of the one tree (#3130).

The desktop is one machine and a run is twenty-odd minutes, so approved pull
requests waited in line for it; five heads on one tree once ran in the time of
one. The tree is `main` with each head merged in, in the order given, by
[`gpu_tree`]'s steps for one: fetched by sha, merge commits built without a
worktree, one checkout, proved. A head that conflicts is left out and named.

The tests are the ones the pull requests together can break ([`gpu_plan`]), unless
`FILTER=` or `ALL=1` says otherwise. A green run prints each pull request's `Done:` comment ([`gpu_done`]). A red one
runs only the failed tests again, on `main` and on each pull request merged with
it alone, and names whose they are ([`gpu_results.blame`]). The lock, the disk
check and the kept build are [`gpu_tree`]'s; `target/debug` is deleted only when
the shared run is green, never between the legs of a red one.

Each run's output goes to `target/test-gpu-<leg>.log` in the tree and is echoed
from there: the tests write to a file, so a killed parent leaves them running
with the lock, as a single run's do.
"""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

from bench import gpu_done, gpu_plan, gpu_results, gpu_tree, space, trees
from merging.watch import lock as flock

WHOLE = gpu_plan.WHOLE
VERB = 'make test-gpu PRS="{}"'


def said(text: str) -> None:
    print(f"pr-tree: {text}", file=sys.stderr)


def hold(root: Path, prs: list[int]):
    """[`gpu_tree.hold`]'s lock, naming every pull request of this run."""
    path = trees.common_dir(root) / gpu_tree.LOCK
    again = VERB.format(" ".join(map(str, prs)))
    try:
        handle, pid = flock.hold(path)
    except OSError as e:
        raise RuntimeError(f"could not take the lock {path} ({e.strerror or e}): fix that, then run "
                           f"`{again}` again") from None
    if handle is None:
        raise RuntimeError(f"another `make test-gpu` run holds the one warm tree ({pid}): wait for it "
                           f"to end, then run `{again}` again")
    handle.seek(0)
    handle.truncate()
    handle.write(f"PID {os.getpid()} (PRs {' '.join(f'#{pr}' for pr in prs)})\n")
    handle.flush()
    return handle


def fetch(root: Path, prs: list[int], git) -> tuple[str, dict[int, str]]:
    """`main`'s commit and each PR's head, read in one listing and fetched by sha."""
    wanted = [trees.MAIN_REF, *map(trees.pull_ref, prs)]
    try:
        found = trees.heads(git(["git", "ls-remote", "origin", *wanted], cwd=root))
        missing = [ref for ref in wanted if ref not in found]
        if missing:
            raise RuntimeError(f"origin has no {', '.join(missing)}")
        git(["git", "fetch", "--quiet", "--no-write-fetch-head", "origin", *[found[r] for r in wanted]], cwd=root)
    except RuntimeError as e:
        raise RuntimeError(f"could not fetch main and the heads ({' '.join(str(e).split())}): check each PR "
                           f"number and that origin is reachable") from None
    return found[trees.MAIN_REF], {pr: found[trees.pull_ref(pr)] for pr in prs}


def stack(root: Path, main: str, heads: dict[int, str], git) -> tuple[str, dict[int, str]]:
    """The commit holding `main` and every head that merges, and those heads; a conflict is named."""
    tip, held = main, {}
    for pr, sha in heads.items():
        try:
            tip = gpu_tree.merge_commit(root, pr, sha, tip, git)
            held[pr] = sha
        except RuntimeError:
            try:
                gpu_tree.merge_commit(root, pr, sha, main, git)
                why = f"the pull requests before it ({', '.join(f'#{n}' for n in held)})"
            except RuntimeError:
                why = f"main {main[:9]}"
            said(f"#{pr} left out: it conflicts with {why}")
    return tip, held


class Tree:
    """The one tree under `root`, its lock held by the caller."""

    def __init__(self, root: Path, git=trees.run, run=subprocess.run, free=None):
        self.root, self.run, self.free = root, run, free
        self.git = lambda argv, **kw: git(argv, **{"cwd": root, **kw})
        self.path = trees.path(root, trees.GPU_TREE)

    def refuse(self) -> None:
        busy = gpu_tree.bench_refusal(self.root)
        if busy:
            raise RuntimeError(busy)
        owner = trees.held_by_run(self.root, self.path)
        if owner is not None:
            raise RuntimeError(f"{self.path} is locked by a live `make bench-ab` run ({trees.LOCK_REASON} "
                               f"{owner}): wait for it to end")

    def at(self, sha: str, holds: list[str], what: str) -> None:
        """The tree checked out at `sha`, proved to hold every commit of `holds`."""
        self.refuse()
        gpu_tree.clean(self.path, self.git)
        builds = [(self.path, "debug"), *gpu_tree.beside_a_build(self.root)]
        no_room = space.refusal(self.root, builds, f"{what}'s dev test build", self.run, self.free)
        if no_room:
            raise RuntimeError(f"refused: {no_room}")
        trees.checkout(self.root, trees.GPU_TREE, sha, self.git)
        for held in holds:
            gpu_tree.prove(self.path, held, held, self.git)

    def test(self, argv: list[str], leg: str, handle=None) -> tuple[int, str]:
        """`argv` in the tree, building into its own `target/`: `(status, output)`."""
        env = trees.build_env()
        env["CARGO_TARGET_DIR"] = str(self.path / "target")
        log = self.path / "target" / f"test-gpu-{leg}.log"
        log.parent.mkdir(parents=True, exist_ok=True)
        keep = (handle.fileno(),) if handle is not None else ()
        with open(log, "wb") as out, open(log, "rb") as back:
            child = subprocess.Popen(argv, cwd=self.path, env=env, pass_fds=keep, stdout=out,
                                     stderr=subprocess.STDOUT)
            seen = b""
            while True:
                ended = child.poll() is not None
                new = back.read()
                if new:
                    seen += new
                    sys.stderr.write(new.decode(errors="replace"))
                    sys.stderr.flush()
                if ended:
                    return child.returncode, seen.decode(errors="replace")
                time.sleep(0.2)


def only(argv: list[str], filterset: str) -> list[str]:
    """`argv` running `filterset` in place of its `-E`, every pass printed; a test no tree has is no error."""
    at = len(argv) - 1 - argv[::-1].index("-E")
    return [*argv[:at], "-E", filterset, *argv[at + 2:], "--status-level", "pass", "--no-tests=pass"]


def rerun(tree: Tree, argv, tests, sha, holds, leg: str, handle) -> dict | None:
    """The failed `tests` run again at `sha`, or `None` when that ran no tests to a summary."""
    said(f"running the {len(tests)} failed test(s) again on {leg}")
    try:
        tree.at(sha, holds, f"the re-run on {leg}")
    except RuntimeError as e:
        said(str(e))
        return None
    _, out = tree.test(only(argv, gpu_results.filterset(tests)), leg.lstrip("#"), handle)
    return gpu_results.results(out) if gpu_results.summary(out) else None


def blame(tree: Tree, argv, tests, main: str, heads: dict[int, str], handle) -> list[str]:
    on_main = rerun(tree, argv, tests, main, [main], "main", handle)
    left = [t for t in tests if on_main is None or on_main.get(t) is not False]
    alone = {}
    for pr, sha in heads.items() if left else ():
        merged = gpu_tree.merge_commit(tree.root, pr, sha, main, tree.git)
        alone[pr] = rerun(tree, argv, left, merged, [sha, main], f"#{pr}", handle)
    return gpu_results.blame(tests, on_main, alone)


def adapter_asked(argv: list[str]) -> str:
    return next((a.partition("=")[2] for a in argv if a.startswith("WGPU_ADAPTER_NAME=")), "")


def run(tree: Tree, prs: list[int], argv: list[str], handle, post: bool, github, planned: bool = False) -> int:
    """The whole shared run; the status is the tests' own, or 1 for a refusal or a failed post."""
    tree.refuse()
    main, heads = fetch(tree.root, prs, tree.git)
    tip, heads = stack(tree.root, main, heads, tree.git)
    if not heads:
        raise RuntimeError("no pull request merges: nothing to run")
    note = tree.path / "target" / gpu_tree.BUILD_FOR
    built_for = note.read_text().split() if note.exists() else []
    gpu_tree.stale_build(tree.path, next((pr for pr in prs if str(pr) in built_for), prs[0]))
    tree.at(tip, [main, *heads.values()], f"`{VERB.format(' '.join(map(str, prs)))}`")
    gpu_tree.note_build(tree.path, " ".join(map(str, heads)))
    said(f"{', '.join(f'#{pr}' for pr in heads)} merged with main {main[:9]} at {tip[:9]} in {tree.path}")
    filtered = argv[len(argv) - argv[::-1].index("-E")]  # what was asked for, before the plan narrows it
    whole, narrowed = argv, False
    if planned:
        argv = gpu_plan.narrowed(argv, tree.path, main, tree.git)
        if argv is None:
            return 0
        narrowed = argv != whole  # what the plan cannot place runs the whole group
    code, out = tree.test(argv, "shared", handle)
    if code == 0:
        shutil.rmtree(tree.path / "target" / "debug", ignore_errors=True)
        said(f"green, so {tree.path}/target/debug (the dev test build) is deleted; a re-run rebuilds it")
        seconds, counts = gpu_results.summary(out) or ("?", "counts not read")
        if narrowed and gpu_plan.canary_alone(counts):
            said("the plan's pick holds no GPU test but the canary, so nothing is answered (ALL=1 runs the whole group)")
            return 0
        verb = VERB.format(" ".join(map(str, prs)))
        asked = adapter_asked(argv)
        result = {"main": main, "heads": heads, "seconds": seconds, "counts": counts,
                  "adapter": gpu_results.adapter(out) or asked, "command": f"{verb}{'' if planned or filtered != WHOLE else ' ALL=1'} ADAPTER={asked}",
                  "filtered": None if filtered == WHOLE else filtered,
                  "planned": narrowed}
        return gpu_done.report(result, github, post)
    tests = gpu_results.failed(out)
    if not tests or not gpu_results.summary(out):
        said("red without a finished test run (a build that failed, or a stop), so nobody is blamed: "
             "read the output above; `make test-gpu PR=<n>` runs one alone")
        return code
    lines = blame(tree, whole, tests, main, heads, handle)
    print("\nred, so nothing is posted. Whose each failed test is:\n" + "\n".join(f"- {line}" for line in lines))
    return code


def command(prs: list[int], argv: list[str], post: bool, planned: bool = False) -> int:
    """`pr-tree.py --shared`: the lock taken, the run, a refusal said."""
    root = None
    try:
        root = trees.main_checkout()
        handle = hold(root, prs)
        try:
            return run(Tree(root), prs, argv, handle, post, gpu_done.GitHub(root), planned)
        finally:
            handle.close()
    except RuntimeError as e:
        text = str(e)
        if root is not None and space.said_full(text) and not text.startswith("refused"):
            text = space.full(text, root, subprocess.run)
        said(text)
        return 1
