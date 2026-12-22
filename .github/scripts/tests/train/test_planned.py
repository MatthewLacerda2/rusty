"""A train is tested over its members' union (#3007)."""

from __future__ import annotations

import unittest
from unittest import mock

import gate_plan
from merging.queue import outcomes
from merging.train import ride, world
from merging.verdict import github, planned
from tests.train.fakes import Fx, pr
from tests.verdict.fixtures import SHA, built, gate, run

DIFF = ["crates/logging/src/lib.rs", "crates/render/src/lib.rs"]


def waited(plan: str) -> str:
    jobs = {1: [*[j for j in built("ci") if j["name"] != "ci-gate"], gate(plan)], 2: built("lint")}
    with mock.patch.object(github, "evidence", return_value=([run("ci"), run("lint")], jobs)), \
            mock.patch.object(github, "rollup", return_value=[]):
        return ride.wait("o/r", SHA, 0.0, 0, say=lambda *a: None, files=["other"], diff=DIFF)[0]


class Union(unittest.TestCase):
    def test_a_train_is_dispatched_against_the_main_it_is_built_on(self):
        fx = Fx([pr(1), pr(2)])
        train = fx.ns.start()
        fx.yard().test(train, "merge-train/x", None)
        self.assertEqual(fx.dispatched, ("merge-train/x", train.base))

    def test_the_trains_diff_is_read_from_its_two_commits(self):
        asked = []

        def git(*args):
            asked.append(args)
            return 0, "a\0b c\0"

        self.assertEqual(world.diff(git, "main", "tip"), ["a", "b c"])
        self.assertEqual(asked[0][-2:], ("main", "tip"))
        self.assertIn("--no-renames", asked[0])
        self.assertEqual(world.diff(lambda *a: (128, ""), "main", "tip"), [])

    def test_a_run_over_the_union_lands_and_one_over_a_member_does_not(self):
        self.assertEqual(waited(planned.line(DIFF, ["rusty-logging", "rusty-render"], [], True)), outcomes.GO)
        self.assertEqual(waited(planned.line(DIFF[:1], ["rusty-logging"], [], False)), ride.STALLED)

    def test_the_union_runs_every_members_dependents(self):
        packages = gate_plan.metadata()
        ci = (gate_plan.ROOT / gate_plan.CI).read_text()
        crates = lambda *paths: set(gate_plan.plan(list(paths), gate_plan.members_of(packages), ci,
                                                   uses=gate_plan.uses_of(packages)).crates)
        self.assertEqual(crates(*DIFF), crates(DIFF[0]) | crates(DIFF[1]))


if __name__ == "__main__":
    unittest.main()
