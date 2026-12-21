#!/usr/bin/env python3
"""#2934: `make test-gpu PR=` runs in one warm tree, head merged with main, one run at a time."""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

from bench import gpu_tree, refuse, space, trees
from merging.watch import lock as flock

GIB = space.GIB
SCRIPTS = Path(gpu_tree.__file__).resolve().parents[1]
ENV = {**os.environ, "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t",
       "GIT_COMMITTER_EMAIL": "t@t", "GIT_CONFIG_GLOBAL": "/dev/null"}


def git(cwd, *argv) -> str:
    return subprocess.run(["git", *argv], cwd=cwd, env=ENV, text=True, capture_output=True, check=True).stdout.strip()


def commit(cwd, files: dict, msg: str) -> str:
    for name, text in files.items():
        (Path(cwd) / name).write_text(text)
    git(cwd, "add", "-A")
    git(cwd, "commit", "-q", "-m", msg)
    return git(cwd, "rev-parse", "HEAD")


class Repo:
    """An origin with `main` and PR #7 (branched before `main` moved), cloned as the root."""

    def __init__(self):
        base = Path(tempfile.mkdtemp())
        self.origin, self.root = base / "origin", base / "root"
        git(base, "init", "-q", "-b", "main", str(self.origin))
        commit(self.origin, {".gitignore": "target/\n", "a.txt": "a\n", "b.txt": "b\n", "Cargo.lock": "1\n"}, "base")
        git(self.origin, "checkout", "-q", "-b", "pr")
        self.pr = commit(self.origin, {"pr.txt": "pr\n"}, "pr work")
        git(self.origin, "checkout", "-q", "main")
        self.main = commit(self.origin, {"b.txt": "b2\n"}, "main moved")
        git(self.origin, "update-ref", "refs/pull/7/head", self.pr)
        git(base, "clone", "-q", str(self.origin), str(self.root))
        for name in ("user.name", "user.email"):
            git(self.root, "config", name, "t")
        self.tree = trees.path(self.root, trees.GPU_TREE)

    def run(self, **kw):
        return gpu_tree.prepare(self.root, 7, free=lambda _: 100 * GIB, **kw)


class Lock(unittest.TestCase):
    def test_a_second_run_refuses_naming_the_first(self):
        root = Repo().root
        first = gpu_tree.hold(root, 7)
        try:
            with self.assertRaisesRegex(RuntimeError, r"warm tree \(PID \d+ \(PR #7\)\).*PR=9"):
                gpu_tree.hold(root, 9)
        finally:
            first.close()
        gpu_tree.hold(root, 9).close()  # released when the first ended

    def test_an_os_error_is_a_refusal_with_its_reason(self):
        root = Repo().root
        (root / ".git" / gpu_tree.LOCK).mkdir()
        with self.assertRaisesRegex(RuntimeError, "could not take the lock.*Is a directory"):
            gpu_tree.hold(root, 7)

    def test_the_lock_outlives_a_killed_parent(self):
        root = Repo().root
        code = ("import sys\nfrom pathlib import Path\nfrom bench import gpu_tree\n"
                "h = gpu_tree.hold(Path(sys.argv[1]), 7)\n"
                "gpu_tree.run_tests(Path(sys.argv[1]), ['sleep', '30'], h)\n")
        parent = subprocess.Popen([sys.executable, "-c", code, str(root)], cwd=SCRIPTS)
        try:
            time.sleep(1.5)
            parent.kill()
            parent.wait()
            with self.assertRaisesRegex(RuntimeError, "another `make test-gpu"):
                gpu_tree.hold(root, 9)
        finally:
            subprocess.run(["pkill", "-f", "sleep 30"], check=False)
        time.sleep(0.5)
        gpu_tree.hold(root, 9).close()

    def test_any_live_bench_ab_refuses_whatever_pr_it_measures(self):
        repo = Repo()
        held, _ = flock.hold(repo.root / refuse.LOCK)  # `make bench-ab PR=99`'s timed-run lock
        try:
            with self.assertRaisesRegex(RuntimeError, "bench-ab"):
                repo.run()
        finally:
            held.close()
        repo.run()


class Tree(unittest.TestCase):
    def test_the_tree_is_exactly_the_merge(self):
        repo = Repo()
        tree, head = repo.run()
        self.assertEqual(tree, repo.tree)
        self.assertEqual(git(tree, "rev-parse", "HEAD"), head)
        self.assertEqual(git(tree, "rev-list", "--parents", "-n1", head).split()[1:], [repo.pr, repo.main])
        self.assertEqual((tree / "b.txt").read_text(), "b2\n")
        self.assertTrue((tree / "pr.txt").exists())
        self.assertEqual(git(repo.root, "ls-remote", "origin", "refs/heads/main").split()[0], repo.main)

    def test_a_conflict_refuses_and_touches_nothing(self):
        repo = Repo()
        commit(repo.origin, {"pr.txt": "main's\n"}, "main takes pr.txt")
        with self.assertRaisesRegex(RuntimeError, "does not merge cleanly"):
            repo.run()
        self.assertFalse(repo.tree.exists())

    def test_dirt_from_an_earlier_run_never_reaches_this_one(self):
        repo = Repo()
        tree, _ = repo.run()
        (tree / "target").mkdir(exist_ok=True)
        (tree / "target" / "debug").mkdir()
        (tree / "pr.txt").write_text("half-switched\n")          # another PR's edit of a tracked file
        (tree / "other-pr.rs").write_text("x\n")                  # a file only another PR has
        git(tree, "add", "other-pr.rs")
        (tree / "proptest-regressions").mkdir()
        (tree / "proptest-regressions" / "x.txt").write_text("seed\n")  # untracked, written by a test
        gitdir = Path(git(tree, "rev-parse", "--absolute-git-dir"))
        (gitdir / "index.lock").write_text("")                    # a killed git
        tree, _ = repo.run()
        self.assertEqual((tree / "pr.txt").read_text(), "pr\n")
        self.assertFalse((tree / "other-pr.rs").exists())
        self.assertFalse((tree / "proptest-regressions").exists())
        self.assertTrue((tree / "target" / "debug").exists())     # the build is kept
        self.assertEqual(git(tree, "status", "--porcelain", "--untracked-files=all"), "")

    def test_an_unmerged_index_is_cleared(self):
        repo = Repo()
        tree, _ = repo.run()
        git(tree, "checkout", "-q", "--detach", repo.pr)
        subprocess.run(["git", "merge", "--no-edit", repo.main], cwd=tree, env=ENV, capture_output=True)
        (tree / "b.txt").write_text("<<<<<<< conflict\n")
        (Path(git(tree, "rev-parse", "--absolute-git-dir")) / "MERGE_HEAD").write_text(repo.main + "\n")
        tree, _ = repo.run()
        self.assertEqual((tree / "b.txt").read_text(), "b2\n")
        self.assertFalse((Path(git(tree, "rev-parse", "--absolute-git-dir")) / "MERGE_HEAD").exists())

    def test_prove_wants_a_clean_tree(self):
        repo = Repo()
        tree, _ = repo.run()
        (tree / "stray.txt").write_text("x\n")
        with self.assertRaisesRegex(RuntimeError, "not exactly the merge"):
            gpu_tree.prove(tree, repo.pr, repo.main)

    def test_a_file_main_changed_keeps_its_mtime_on_a_rerun(self):
        repo = Repo()
        tree, _ = repo.run()
        old = (tree / "b.txt").stat().st_mtime_ns
        time.sleep(1.1)
        repo.run()
        self.assertEqual((tree / "b.txt").stat().st_mtime_ns, old)

    def test_cargo_lock_changing_since_the_last_build_is_seen(self):
        repo = Repo()
        tree, head = repo.run()
        (tree / "target" / "debug").mkdir()
        self.assertFalse(gpu_tree.toolchain_changed(tree, head))
        new = commit(repo.origin, {"Cargo.lock": "2\n"}, "lock bump")
        git(repo.root, "fetch", "-q", "origin", new)
        self.assertTrue(gpu_tree.toolchain_changed(tree, new))


if __name__ == "__main__":
    unittest.main()
