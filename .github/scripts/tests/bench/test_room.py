#!/usr/bin/env python3
"""#3132: a disk that does not hold every tree whole strips and removes the run's own."""

from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

from bench import room, space
from tests.bench.several import Several
from tests.bench.test_space import machine

GIB = space.GIB


class Plan(unittest.TestCase):
    def plan(self, free: int, made: int):
        root, run = machine({})
        trees = [root / ".claude" / "worktrees" / f"pr-{n}-head" for n in (1, 2, 3)]
        builds = [(tree, "release") for tree in trees]
        original = space.shutil.disk_usage
        space.shutil.disk_usage = lambda _: type("U", (), {"free": free})
        try:
            return room.plan(root, builds, frozenset(trees[:made]), "x", run), trees
        finally:
            space.shutil.disk_usage = original

    def test_room_for_all_strips_nothing(self):
        self.assertEqual(self.plan(9 * GIB, 3)[0], frozenset())

    def test_room_for_one_build_at_a_time_strips_the_trees_made(self):
        found, trees = self.plan(5 * GIB, 3)
        self.assertEqual(found, frozenset(trees))

    def test_no_room_even_so_refuses(self):
        for free, made in ((4 * GIB, 3), (5 * GIB, 0)):
            with self.assertRaisesRegex(RuntimeError, "refused"):
                self.plan(free, made)

    def test_strip_keeps_the_binaries(self):
        tree = Path(tempfile.mkdtemp())
        (tree / "target/release/deps").mkdir(parents=True)
        (tree / "target/release/play").write_text("bin")
        room.strip(tree)
        self.assertEqual([p.name for p in (tree / "target/release").iterdir()], ["play"])


class TightRun(unittest.TestCase):
    def test_each_tree_made_goes_after_its_leg_and_one_that_was_there_stays(self):
        fake = Several()
        there = fake.root / ".claude" / "worktrees" / "pr-1-head"
        (there / ".git").mkdir(parents=True)

        def refusal(root, builds, what, run, stripped=frozenset()):
            return None if stripped else "no room"

        def git(argv):
            if "remove" in argv:
                fake.legs.append("removed " + Path(argv[-1]).name)
            return ""

        code, said = fake.go("1 2 3", over={"space.refusal": refusal, "trees.run": git})
        self.assertEqual(code, 0, said)
        self.assertEqual(fake.legs, ["main", "pr-1", "pr-2", "removed pr-2-head", "pr-3", "removed pr-3-head",
                                     "main-again"])


if __name__ == "__main__":
    unittest.main()
