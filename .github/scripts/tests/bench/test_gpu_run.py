#!/usr/bin/env python3
"""#2934: a green `make test-gpu PR=` run deletes the build; a hardware-less disk refuses."""

from __future__ import annotations

import sys
import unittest

from bench import gpu_tree, space
from tests.bench.test_gpu_tree import Repo

GIB = space.GIB


class Run(unittest.TestCase):
    def run_tests(self, tree, code):
        (tree / "target" / "debug").mkdir(parents=True)
        return gpu_tree.run_tests(tree, [sys.executable, "-c", f"raise SystemExit({code})"])

    def test_a_green_run_deletes_the_build_and_a_red_one_keeps_it(self):
        tree, _ = Repo().run()
        self.assertEqual(self.run_tests(tree, 0), 0)
        self.assertFalse((tree / "target" / "debug").exists())
        self.assertEqual(self.run_tests(tree, 3), 3)
        self.assertTrue((tree / "target" / "debug").exists())

    def test_a_disk_without_room_for_the_cold_build_refuses_before_any_checkout(self):
        repo = Repo()
        with self.assertRaisesRegex(RuntimeError, "refused.*needs 14.0 GiB"):
            gpu_tree.prepare(repo.root, 7, free=lambda _: 3 * GIB)
        self.assertFalse(repo.tree.exists())


if __name__ == "__main__":
    unittest.main()
