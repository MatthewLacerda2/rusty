"""A merge train's plan answers for its last squash's, both as `ci_plan.py` writes them:
the push to `main` that leaves the tree the train proved builds nothing (`proved_tree.py`)."""

from __future__ import annotations

import unittest
from unittest import mock

import ci_plan
from merging.verdict import planned

SHADER = "engine/shaders/forward/bindings.wgsl"
#: (a member's file, the last squash's)
TRAINS = [
    ("crates/physics/src/world.rs", "tests/tweens.rs"),
    ("crates/render/src/lib.rs", "games/city/recipe.lua"),
    ("crates/core/src/lib.rs", SHADER),
    ("src/lib.rs", "crates/render/src/ibl/realtime/refresh.rs"),
]


def read_once(cls) -> None:
    """The workspace and its sources read once for the whole class `cls`: a plan's costly half."""
    packages, readers = ci_plan.gate_plan.metadata(), ci_plan.gate_plan.gate_readers
    sources = readers.load(ci_plan.ROOT, ci_plan.gate_plan.members_of(packages))
    for where, name, value in ((ci_plan.gate_plan, "metadata", packages), (readers, "load", sources)):
        patch = mock.patch.object(where, name, return_value=value)
        patch.start()
        cls.addClassCleanup(patch.stop)


class Trains(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        read_once(cls)

    def record(self, *paths: str) -> planned.Record:
        got = planned.parse(ci_plan.decide(list(paths), "")["line"])
        self.assertEqual(got.kind, planned.SOME, paths)
        return got

    def test_a_train_covers_its_last_squash(self):
        for member, last in TRAINS:
            with self.subTest(last):
                self.assertTrue(planned.covers(self.record(member, last), self.record(last)))

    def test_a_trains_tests_hold_its_last_squashs(self):
        """What the plan's line rests on: a plan is the union of its paths'."""
        asked = lambda *paths: ci_plan.gate_plan.of(list(paths), ci_plan.gate_plan.metadata())  # noqa: E731
        for member, last in TRAINS:
            with self.subTest(last):
                train, alone = asked(member, last), asked(last)
                self.assertLessEqual(set(alone.crates), set(train.crates))
                ran = {(r.crate, r.module) for r in train.readers}
                self.assertFalse([r for r in alone.readers if (r.crate, r.module) not in ran and r.crate not in train.crates])
                self.assertLessEqual(alone.games, train.games)

    def test_a_run_without_the_last_squash_does_not_cover_it(self):
        self.assertFalse(planned.covers(self.record("tests/layout.rs"), self.record("tests/tweens.rs")))


if __name__ == "__main__":
    unittest.main()
