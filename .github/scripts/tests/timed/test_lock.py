#!/usr/bin/env python3
"""#3131: a held leg lock makes a queue compile wait and a released one lets it go on, past
the limit it goes on saying so, and a leg starts only once no compile wants the machine."""

from __future__ import annotations

import fcntl
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from merging import timed
from merging.queue import checks


class Clock:
    """A fake clock a sleep moves forward; `at` runs a callback at a given sleep."""

    def __init__(self):
        self.now, self.sleeps, self.at = 0.0, 0, {}

    def sleep(self, s):
        self.now += s
        self.sleeps += 1
        self.at.pop(self.sleeps, lambda: None)()

    def patch(self, case):
        for name, fake in (("CLOCK", lambda: self.now), ("SLEEP", self.sleep)):
            patcher = mock.patch.object(timed, name, fake)
            patcher.start()
            case.addCleanup(patcher.stop)


def held(path: Path, mode: int):
    handle = timed._open(path)
    assert timed._take(handle, mode), f"{path} is taken"
    return handle


def is_held(path: Path) -> bool:
    with timed._open(path) as handle:
        return not timed._take(handle, fcntl.LOCK_EX)


class Base(unittest.TestCase):
    def setUp(self):
        self.common, self.clock, self.said = Path(tempfile.mkdtemp()), Clock(), []
        self.clock.patch(self)


class Queue(Base):
    def test_with_no_bench_it_compiles_at_once_and_says_nothing(self):
        with timed.compiling(self.common, self.said.append):
            self.assertTrue(is_held(self.common / timed.LEG))
            self.assertTrue(is_held(self.common / timed.WANTED))
        self.assertEqual((self.said, self.clock.sleeps), ([], 0))
        self.assertFalse(is_held(self.common / timed.LEG), "released after the compile")

    def test_a_held_leg_makes_it_wait_and_its_release_lets_it_go_on(self):
        leg = held(self.common / timed.LEG, fcntl.LOCK_EX)
        self.clock.at[3] = leg.close
        with timed.compiling(self.common, self.said.append):
            self.assertEqual(self.clock.sleeps, 3, "compiles only once the leg has ended")
        self.assertIn("waiting for a timed leg", self.said[0])
        self.assertIn(f"ended after {3 * timed.POLL:.0f} s", self.said[1])

    def test_past_the_limit_it_compiles_anyway_and_says_so(self):
        leg = held(self.common / timed.LEG, fcntl.LOCK_EX)
        self.addCleanup(leg.close)
        ran = []
        with timed.compiling(self.common, self.said.append):
            ran.append(True)
        self.assertEqual(ran, [True])
        self.assertGreaterEqual(self.clock.now, timed.LIMIT)
        self.assertLess(self.clock.now, timed.LIMIT + 2 * timed.POLL)
        self.assertIn("compiling anyway", self.said[-1])

    def test_two_compiles_do_not_wait_for_each_other(self):
        with timed.compiling(self.common, self.said.append), timed.compiling(self.common, self.said.append):
            pass
        self.assertEqual(self.said, [])


class Bench(Base):
    def test_a_quiet_machine_starts_the_leg_and_holds_it(self):
        with timed.leg(self.common, self.said.append, 600):
            self.assertTrue(is_held(self.common / timed.LEG))
        self.assertEqual((self.said, self.clock.sleeps), ([], 0))
        self.assertFalse(is_held(self.common / timed.LEG))

    def test_a_waiting_compile_goes_first_though_the_leg_lock_is_free(self):
        wanted = held(self.common / timed.WANTED, fcntl.LOCK_SH)
        self.clock.at[2] = wanted.close
        with timed.leg(self.common, self.said.append, 600):
            self.assertEqual(self.clock.sleeps, 2)
        self.assertIn("the next leg starts after it", self.said[0])

    def test_a_compile_past_the_limit_does_not_stop_the_leg(self):
        wanted = held(self.common / timed.WANTED, fcntl.LOCK_SH)
        self.addCleanup(wanted.close)
        ran = []
        with timed.leg(self.common, self.said.append, 600):
            ran.append(True)
        self.assertEqual(ran, [True])
        self.assertIn("going on to the busy check", self.said[-1])


class Checks(Base):
    def test_the_local_check_compiles_under_the_lock_of_its_repository(self):
        repo = Path(tempfile.mkdtemp())
        subprocess.run(["git", "init", "--quiet", str(repo)], check=True)
        seen = []

        def runner(argv, **_):
            seen.append(is_held(repo / ".git" / timed.LEG))
            return subprocess.CompletedProcess(argv, 0, "", "")

        self.assertEqual(checks.verify(str(repo), str(repo / "target"), runner), [])
        self.assertEqual(seen, [True] * len(checks.LOCAL_CHECKS))


if __name__ == "__main__":
    unittest.main()
