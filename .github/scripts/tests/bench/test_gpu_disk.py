#!/usr/bin/env python3
"""#2934: the warm tree's disk check deletes the build only when that makes room."""

from __future__ import annotations

import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

from bench import gpu_tree, space

GIB = space.GIB


class Disk(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp())
        self.tree = self.root / ".claude" / "worktrees" / "test-gpu"
        self.debug = self.tree / "target" / "debug"
        self.size = 0

    def build(self, size_gib):
        self.debug.mkdir(parents=True, exist_ok=True)
        self.size = size_gib * GIB

    def du(self, argv, **_):
        kib = self.size // 1024 if Path(argv[-1]).exists() else 0
        return subprocess.CompletedProcess(argv, 0, f"{kib}\t{argv[-1]}\n", "")

    def check(self, free_gib, changed=False):
        """The check on a fake disk whose free space rises by exactly the bytes deleted."""
        return gpu_tree.disk(self.root, self.tree, changed, "x", self.du,
                             lambda _: free_gib * GIB + (0 if self.debug.exists() else self.size))

    def test_a_warm_run_needs_five_gib_and_keeps_the_build(self):
        self.build(11)
        self.assertEqual(self.check(5), [])
        self.assertTrue(self.debug.exists())

    def test_deleting_only_when_it_makes_room(self):
        for built, deletes in ((8, False), (11, True), (13, True)):
            with self.subTest(build=built):
                shutil.rmtree(self.root / ".claude", ignore_errors=True)
                self.build(built)
                if deletes:  # 4 free + 11 or 13 reaches the cold 14
                    said = self.check(4)
                    self.assertIn("deleted", said[0])
                    self.assertFalse(self.debug.exists())
                else:        # 4 free + 8 is 12, short of 14: refuse and keep it
                    with self.assertRaisesRegex(RuntimeError, r"refused.*stays"):
                        self.check(4)
                    self.assertTrue(self.debug.exists())

    def test_a_changed_lock_or_toolchain_needs_the_cold_figure(self):
        self.build(11)
        self.assertEqual(self.check(6, changed=False), [])
        said = self.check(6, changed=True)  # 6 free is short of 14; 6 + 11 reaches it
        self.assertIn("deleted", said[0])

    def test_a_warm_build_over_the_cap_is_deleted_first_and_said(self):
        self.build(21)
        said = self.check(50)
        self.assertIn("over", said[0])
        self.assertFalse(self.debug.exists())

    def test_a_cold_tree_needs_the_cold_figure(self):
        with self.assertRaisesRegex(RuntimeError, "refused"):
            self.check(5)


if __name__ == "__main__":
    unittest.main()
