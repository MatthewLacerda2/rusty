#!/usr/bin/env python3
"""#2934: `make test-gpu PR=` runs in one warm tree, head merged with main, one run at a time."""

from __future__ import annotations

import subprocess
import tempfile
import unittest
from pathlib import Path

from bench import gpu_tree, space, trees

GIB = space.GIB


def repo() -> Path:
    root = Path(tempfile.mkdtemp())
    (root / ".git").mkdir()
    return root


class Lock(unittest.TestCase):
    def test_a_second_run_refuses_naming_the_first(self):
        root = repo()
        first = gpu_tree.hold(root, 7)
        try:
            with self.assertRaisesRegex(RuntimeError, r"warm tree \(PID \d+ \(PR #7\)\).*PR=9"):
                gpu_tree.hold(root, 9)
        finally:
            first.close()
        gpu_tree.hold(root, 9).close()  # released when the first ended


class Proof(unittest.TestCase):
    def git(self, held):
        def run(argv, **_):
            if "rev-parse" in argv:
                return "headsha1234\n"
            if "--is-ancestor" in argv and argv[-2] not in held:
                raise RuntimeError("not ancestor")
            return ""
        return run

    def test_the_head_must_hold_both_the_pr_and_main(self):
        tree = Path("/t/test-gpu")
        self.assertEqual(gpu_tree.prove(tree, "pr", "main", self.git({"pr", "main"})), "headsha1234")
        for missing in ("pr", "main"):
            held = {"pr", "main"} - {missing}
            with self.assertRaisesRegex(RuntimeError, "does not hold"):
                gpu_tree.prove(tree, "pr", "main", self.git(held))

    def test_the_tree_is_one_name_for_every_pr_and_main_is_merged_in(self):
        root, calls = repo(), []

        def git(argv, **_):
            calls.append(argv)
            if argv[:2] == ["git", "ls-remote"]:
                return f"mmm\t{trees.MAIN_REF}\nppp\t{trees.pull_ref(7)}\n"
            return "headsha1234\n" if "rev-parse" in argv else ""
        free = lambda _: 100 * GIB
        orig = gpu_tree.free_if_short
        gpu_tree.free_if_short = lambda *a, **k: orig(*a, free=free, **k)
        try:
            tree, head = gpu_tree.prepare(root, 7, git)
        finally:
            gpu_tree.free_if_short = orig
        self.assertEqual(tree, root / ".claude" / "worktrees" / "test-gpu")
        self.assertEqual(head, "headsha1234")
        self.assertTrue(any("merge" in c and c[-1] == "mmm" for c in calls), "main is merged in")
        self.assertFalse(any("push" in c for c in calls))


class Disk(unittest.TestCase):
    def tree(self):
        root = repo()
        tree = root / ".claude" / "worktrees" / "test-gpu"
        (tree / "target" / "debug").mkdir(parents=True)
        return root, tree

    def du(self, held_gib):
        """A `du` that reports the warm build's size while its folder exists."""
        def run(argv, **_):
            folder = Path(argv[-1])
            kib = held_gib * GIB // 1024 if folder.exists() else 0
            return subprocess.CompletedProcess(argv, 0, f"{kib}\t{folder}\n", "")
        return run

    def test_room_for_the_increment_keeps_the_warm_build(self):
        root, tree = self.tree()
        said = gpu_tree.free_if_short(root, tree, "x", self.du(11), free=lambda _: 5 * GIB)
        self.assertIsNone(said)
        self.assertTrue((tree / "target" / "debug").exists())

    def test_only_a_short_disk_deletes_it_and_says_so(self):
        root, tree = self.tree()
        free = [1 * GIB, 30 * GIB]  # short with the warm build counted, room once it is gone
        said = gpu_tree.free_if_short(root, tree, "x", self.du(11), free=lambda _: free.pop(0))
        self.assertIn("deleted", said)
        self.assertFalse((tree / "target" / "debug").exists())

    def test_a_disk_short_even_cold_refuses(self):
        root, tree = self.tree()
        with self.assertRaisesRegex(RuntimeError, "refused"):
            gpu_tree.free_if_short(root, tree, "x", self.du(11), free=lambda _: 1 * GIB)


if __name__ == "__main__":
    unittest.main()
