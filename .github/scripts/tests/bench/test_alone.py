#!/usr/bin/env python3
"""#3131: a compiler planted during a leg marks it; the leg is timed again once, and the
table's header says so."""

from __future__ import annotations

import tempfile
import threading
import unittest
from pathlib import Path
from unittest import mock

from bench import alone, legs, refuse, stress

RUSTC = ["rustc (PID 9)"]


class Machine:
    """A leg that lasts until the watch has sampled it `samples` times; `builds` says, per
    attempt, what each sample finds."""

    def __init__(self, *builds, retime=True):
        self.builds, self.attempts, self.found, self.said = builds, 0, [], []
        self.enough = threading.Event()
        self.alone = alone.Alone(None, self.find, self.said.append, retime)

    def find(self):
        self.found.append(1)
        if len(self.found) >= 4:
            self.enough.set()
        planted = self.builds[min(self.attempts, len(self.builds)) - 1] if self.attempts else []
        return planted

    def start(self):
        """`Alone` asks this before each attempt, before the watch takes its first sample:
        the attempt is counted here, so that sample reads the attempt it belongs to."""
        self.attempts += 1
        self.found, self.enough = [], threading.Event()
        return None

    def go(self):
        assert self.enough.wait(10), "the watch stopped sampling"
        return 0

    def time(self):
        with mock.patch.object(alone, "EVERY", 0.001):
            return self.alone("the pr leg", self.start, self.go)


class Disturbed(unittest.TestCase):
    def test_a_quiet_leg_is_timed_once_and_says_nothing(self):
        machine = Machine([])
        self.assertEqual(machine.time(), (None, 0))
        self.assertEqual((machine.attempts, machine.alone.notes, machine.said), (1, [], []))

    def test_a_compiler_during_a_leg_times_it_again_and_is_noted(self):
        machine = Machine(RUSTC, [])
        self.assertEqual(machine.time(), (None, 0))
        self.assertEqual(machine.attempts, 2)
        self.assertEqual(machine.alone.notes, ["- **disturbed**: rustc (PID 9) ran beside the pr leg: timed again"])

    def test_a_leg_disturbed_twice_is_not_timed_a_third_time(self):
        machine = Machine(RUSTC)
        machine.time()
        self.assertEqual(machine.attempts, 2)
        self.assertIn("disturbed again", machine.alone.notes[-1])

    def test_under_force_it_is_noted_and_not_timed_again(self):
        machine = Machine(RUSTC, retime=False)
        machine.time()
        self.assertEqual(machine.attempts, 1)
        self.assertIn("not timed again under FORCE=1", machine.alone.notes[0])

    def test_one_sample_of_a_formatter_disturbs_nothing(self):
        finds = iter([[], ["cargo-fmt (PID 3)"], []])
        with mock.patch.object(alone, "EVERY", 60):
            self.assertEqual(alone.watched(lambda: 0, lambda: next(finds)), (0, []))
        both = iter([RUSTC, RUSTC])
        with mock.patch.object(alone, "EVERY", 60):
            self.assertEqual(alone.watched(lambda: 0, lambda: next(both)), (0, RUSTC))

    def test_only_builds_count_never_the_legs_own_bench(self):
        ps = "1 bench-scenes\n2 play\n3 cargo\n4 cargo-nextest\n5 rustc\n"
        self.assertEqual(refuse.compilers(ps, 0), ["cargo (PID 3)", "cargo-nextest (PID 4)", "rustc (PID 5)"])


class RefusedAgain(unittest.TestCase):
    """The second attempt is refused (the build outlasts the wait): the first one stands."""

    def run_one(self, run, plan):
        machine, asks = alone.Alone(None, lambda: [], lambda line: None), []

        def before_each(leg):
            asks.append(leg.name)
            return "a build runs on the machine\nmore" if len(asks) > 1 else None

        with mock.patch.object(alone, "watched", lambda go, find: (go(), RUSTC)):
            done = run(plan, before_each, machine)
        self.assertEqual(len(asks), 2, "asked before the second attempt")
        self.assertEqual(done, [(plan[0], 0)])
        self.assertEqual(len(machine.notes), 1)
        self.assertIn("could not be timed again (a build runs on the machine)", machine.notes[0])

    def writes(self, out: Path):
        def runner(argv):
            out.mkdir(parents=True)
            (out / "report").write_text("x")
            return 0
        return runner

    def test_a_scenes_leg_keeps_its_first_result(self):
        root = Path(tempfile.mkdtemp())
        plan = legs.plan(Path("/main"), Path("/pr"), root)[2:]
        self.run_one(lambda plan, before, timing: legs.run(plan, legs.Ask(root), [], self.writes(plan[0].out),
                                                           before, timing), plan)
        self.assertTrue((plan[0].out / "report").exists())

    def test_the_yard_keeps_its_first_result(self):
        root = Path(tempfile.mkdtemp())
        tree = (root, root / "play")
        plan = stress.plan(tree, tree, root, 1)[2:]
        self.run_one(lambda plan, before, timing: stress.run(plan, [], self.writes(plan[0].runs[0]),
                                                             before, timing), plan)
        self.assertTrue((plan[0].runs[0] / "report").exists())


class Legs(unittest.TestCase):
    def twice(self, what, before, go):
        go()
        return None, go()

    def test_a_leg_timed_again_starts_from_an_empty_folder_and_cache(self):
        root, seen = Path(tempfile.mkdtemp()), []
        plan = legs.plan(Path("/main"), Path("/pr"), root)[:1]

        def runner(argv):
            cache = Path(next(a for a in argv if a.startswith("MESA_")).split("=", 1)[1])
            seen.append((list(cache.iterdir()), plan[0].out.exists()))
            (cache / "compiled").write_text("x")
            plan[0].out.mkdir()
            return 0

        done = legs.run(plan, legs.Ask(root), [], runner, alone=self.twice)
        self.assertEqual(seen, [([], False), ([], False)])
        self.assertEqual(done, [(plan[0], 0)], "one leg in the table however often it was timed")

    def test_the_yard_takes_a_disturbed_run_again_not_the_leg(self):
        root, asked = Path(tempfile.mkdtemp()), []

        def timing(what, before, go):
            asked.append(what)
            return None, go()

        tree = (root, root / "play")
        stress.run(stress.plan(tree, tree, root, 2)[:1], [], lambda argv: 0, alone=timing)
        self.assertEqual(asked, ["run 1 of the stress main leg", "run 2 of the stress main leg"])


if __name__ == "__main__":
    unittest.main()
