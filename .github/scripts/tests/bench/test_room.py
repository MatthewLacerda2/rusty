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
    def tight(self, *argv, fail=(), broken=(), there=()) -> tuple[int, list]:
        """A run on a disk that holds the trees only stripped: its exit and what was built,
        run and removed, in order. `broken`: trees whose build fails; `there`: trees that
        were on the disk before."""
        fake = Several(fail=set(fail))
        for name in there:
            (fake.root / ".claude" / "worktrees" / name / ".git").mkdir(parents=True)

        def refusal(root, builds, what, run, stripped=frozenset()):
            return None if stripped else "no room"

        def git(argv):
            if "remove" in argv:
                fake.legs.append("removed " + Path(argv[-1]).name)
            return ""

        def build(tree, bins, jobs=None):
            fake.legs.append("built " + tree.name)
            if tree.name in broken:
                raise RuntimeError("the build failed")
            return tree / "target/release" / bins[0]

        code, said = fake.go("1 2 3", *argv, over={"space.refusal": refusal, "trees.run": git, "trees.build": build})
        return code, fake.legs

    def test_each_tree_made_goes_after_its_leg_and_one_that_was_there_stays(self):
        code, did = self.tight(there=["pr-1-head"])
        self.assertEqual(code, 0, did)
        self.assertEqual([d for d in did if not d.startswith("built")],
                         ["main", "pr-1", "pr-2", "removed pr-2-head", "pr-3", "removed pr-3-head", "main-again"])

    def test_a_tree_whose_yard_leg_is_skipped_goes_when_the_run_ends(self):
        code, did = self.tight("--stress", "--runs", "1", fail=["pr-2"])
        self.assertEqual(code, 1, did)
        self.assertNotIn("stress pr-2", did)
        self.assertEqual(did.count("removed pr-2-head"), 1, did)

    def test_a_tree_whose_build_fails_goes_before_the_next_build(self):
        code, did = self.tight(broken=["pr-1-head"])
        self.assertEqual(code, 1, did)
        at = did.index("built pr-1-head")
        self.assertEqual(did[at + 1:at + 3], ["removed pr-1-head", "built pr-2-head"])

    def test_a_build_ahead_removes_only_what_failed(self):
        code, did = self.tight("--build", broken=["pr-2-head"])
        self.assertEqual(code, 1, did)
        self.assertEqual([d for d in did if d.startswith("removed")], ["removed pr-2-head"])


if __name__ == "__main__":
    unittest.main()
