"""A throwaway origin with three pull requests and a stand-in for nextest (#3130)."""

from __future__ import annotations

import contextlib
import io
import json
import sys

from bench import gpu_done, gpu_share, space
from tests.bench.test_gpu_tree import Repo, commit, git

# Prints nextest's lines for the tree it runs in: `main_red` always fails once `main`
# has `red.txt`, `culprit` fails with #8's file, `together` only with #7's and #9's both.
NEXTEST = """
import pathlib, re, sys
at = lambda name: pathlib.Path(name).exists()
red = {"main_red": at("red.txt"), "culprit": at("eight.txt"), "together": at("pr.txt") and at("nine.txt")}
asked = re.findall(r"test\\(=(\\w+)\\)", sys.argv[sys.argv.index("-E") + 1]) or list(red)
pathlib.Path("target/debug").mkdir(exist_ok=True)
pathlib.Path("target/legs").open("a").write(",".join(asked) + "\\n")
print("[gpu] adapter: NVIDIA RTX (Vulkan, 1)")
for name in asked:
    print(f"        {'FAIL' if red[name] else 'PASS'} [   0.009s] (1/3) rusty::main {name}")
print(f"     Summary [   2.500s] {len(asked)} tests run: some")
sys.exit(100 if any(red[n] for n in asked) else 0)
"""
ARGV = [sys.executable, "-c", NEXTEST, "WGPU_ADAPTER_NAME=NVIDIA", "-E", gpu_share.WHOLE]


def pull(repo: Repo, pr: int, files: dict) -> str:
    """Pull request `pr`, branched from `main` as it is now, changing `files`."""
    git(repo.origin, "checkout", "-q", "-B", f"pr{pr}", "main")
    sha = commit(repo.origin, files, f"pr {pr}")
    git(repo.origin, "update-ref", f"refs/pull/{pr}/head", sha)
    git(repo.origin, "checkout", "-q", "main")
    return sha


class GitHub(gpu_done.GitHub):
    """Comments and posts in memory; `owed` and `head` stay the real ones."""

    def __init__(self, root, needs: dict, moved=()):
        super().__init__(root, self.fake)
        self.needs, self.moved, self.posted = needs, moved, {}

    def fake(self, argv, cwd=None):
        if argv[:2] == ["git", "ls-remote"]:
            pr = int(argv[-1].split("/")[2])
            return f"{'0' * 40 if pr in self.moved else git(cwd, *argv[1:]).split()[0]}\t{argv[-1]}\n"
        pr = int(argv[2].split("/issues/")[1].split("/")[0])
        if "-f" in argv:
            self.posted[pr] = argv[-1].removeprefix("body=")
            return "{}"
        body = "Independent review\n" + "".join(f"Needs: {n}\n" for n in self.needs.get(pr, []))
        return json.dumps([{"body": body, "author_association": "OWNER", "created_at": "1"}])


def share(repo: Repo, prs: list[int], github, post=True) -> tuple[int, str, gpu_share.Tree]:
    """The shared run of `prs`: status, everything it said, and the tree."""
    tree = gpu_share.Tree(repo.root, free=lambda _: 100 * space.GIB)
    out = io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
        code = gpu_share.run(tree, prs, ARGV, None, post, github)
    return code, out.getvalue(), tree
