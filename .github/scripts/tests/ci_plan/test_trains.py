"""A merge train's plan answers for its last squash's, both as `ci_plan.py` writes them:
the push to `main` that leaves the tree the train proved builds nothing (`proved_tree.py`)."""

from __future__ import annotations

import unittest
from unittest import mock

import ci_plan
from merging.verdict import planned

SHADER = "engine/shaders/forward/bindings.wgsl"
#: (a member's file, the last squash's, how the train ran what the last one needs)
TRAINS = [
    ("crates/physics/src/world.rs", "tests/tweens.rs", "the root suite whole, for a crate under it"),
    ("crates/render/src/lib.rs", "games/city/recipe.lua", "the same, a game's play test"),
    ("crates/render/src/lib.rs", "tests/gpu/taa_quality.rs", "the same, a GPU test"),
    ("crates/core/src/lib.rs", SHADER, "a changed crate whole, for a reader in it"),
    ("src/lib.rs", "tests/tweens.rs", "the root suite whole, itself changed"),
    ("tests/layout.rs", "tests/tweens.rs", "by name, both"),
]


class Trains(unittest.TestCase):
    @classmethod
    def setUpClass(cls):  # read once: every plan here is of this checkout
        packages, readers = ci_plan.gate_plan.metadata(), ci_plan.gate_plan.gate_readers
        sources = readers.load(ci_plan.ROOT, ci_plan.gate_plan.members_of(packages))
        for where, name, value in ((ci_plan.gate_plan, "metadata", packages), (readers, "load", sources)):
            patch = mock.patch.object(where, name, return_value=value)
            patch.start()
            cls.addClassCleanup(patch.stop)

    def record(self, *paths: str) -> planned.Record:
        got = planned.parse(ci_plan.decide(list(paths), "")["line"])
        self.assertEqual(got.kind, planned.SOME, paths)
        return got

    def test_a_train_covers_its_last_squash_however_it_ran_its_tests(self):
        for member, last, how in TRAINS:
            with self.subTest(how):
                self.assertTrue(planned.covers(self.record(member, last), self.record(last)))

    def test_a_run_without_the_last_squash_does_not_cover_it(self):
        self.assertFalse(planned.covers(self.record("tests/layout.rs"), self.record("tests/tweens.rs")))

    def test_root_tests_run_without_the_gpu_ones_are_named_one_by_one(self):
        with mock.patch.object(ci_plan.gate_plan.gate_gpu, "reached", return_value={"rusty-render"}):
            train = self.record("crates/physics/src/world.rs", "tests/tweens.rs")
        self.assertEqual(train.tests, {"rusty::layout", "rusty::tweens"})
        self.assertFalse(train.gpu)


if __name__ == "__main__":
    unittest.main()
