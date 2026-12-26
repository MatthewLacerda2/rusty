"""#3165: a round's brief holds its issue's slot until its launch, for [`running.ROUND_HOLD`]."""

from __future__ import annotations

import unittest
from datetime import timedelta

from dispatch import running
from tests.dispatch.coder_fakes import ROUND, brief_on, busy, drafts
from tests.dispatch.test_drain import line_of
from tests.dispatch.test_coders import free, queued
from tests.dispatch.test_running import FIRED, REVIEWED, hub, note, pr


def held() -> tuple:
    """The state of a held slot, read at call time so the module loads where `running.LAUNCHING` is missing."""
    return ("running", running.LAUNCHING)


WAITING = ("ended", "a newer brief waits for its relaunch")
POSTED = "2026-11-07T05:00:00Z"


def placed(at: str, now: str | None = None, minutes: int = 0, body: str = ROUND, draft: bool = True) -> tuple:
    """#2's coder with `body` posted `at`, read at `now` or `minutes` after [`POSTED`]."""
    when = running.when(now) if now else running.when(at) + timedelta(minutes=minutes)
    threads = {**REVIEWED, 2: [note(body, at)]}
    return running.state(FIRED, hub([pr(2, draft)], threads, now=when))


class RoundBrief(unittest.TestCase):
    def test_it_holds_the_slot_for_ten_minutes(self):
        self.assertEqual(placed(POSTED, minutes=2), held())
        self.assertEqual(placed(POSTED, minutes=10), WAITING)
        self.assertEqual(placed(POSTED, minutes=11), WAITING)

    def test_a_first_brief_frees_the_slot_at_once(self):
        self.assertEqual(placed(POSTED, minutes=0, body="Brief\n\nBranch: x"), WAITING)

    def test_the_slot_3146_lost(self):
        self.assertEqual(placed("2026-12-26T08:35:00Z", now="2026-12-26T08:36:00Z"), held())

    def test_the_slot_3048_lost(self):
        self.assertEqual(placed("2026-12-26T09:59:01Z", now="2026-12-26T10:00:14Z"), held())

    def test_a_queued_pull_request_handed_back_holds_it_too(self):
        self.assertEqual(placed(POSTED, minutes=2, draft=False), held())
        self.assertEqual(placed(POSTED, minutes=11, draft=False), ("ended", "its pull request is ready and queued"))

    def test_the_count_names_the_held_slot(self):
        self.assertIn(running.LAUNCHING, running.describe(FIRED, running.LAUNCHING))


class BeforeTheRelaunch(unittest.TestCase):
    """The launch and the pass: #6's round brief is 2 minutes old, its coder not relaunched yet."""

    def held(self, *line: int):
        fake = queued(*line)
        free(fake, 1)
        fake.open(6, comments=[brief_on(6, at="2026-10-29T14:01:00Z", body=ROUND)])
        fake.routines["data"] += busy(6)["data"][1:]
        fake.pulls += [{**drafts(6)[0], "number": 106}]
        return fake

    def test_a_pass_gives_its_slot_to_nobody_in_line(self):
        fake = self.held(9)
        code, out = fake.coders()
        self.assertEqual((code, fake.created(), line_of(fake)), (0, [], [9]))
        self.assertIn(running.LAUNCHING, out)

    def test_its_own_launch_takes_the_held_slot(self):
        fake = self.held()
        self.assertEqual((fake.run("6")[0], fake.launched()), (0, [6]))


class TwoRounds(unittest.TestCase):
    """#6 and #7 are both held, one slot free: the free slot goes to one, in line order."""

    def held(self, *line: int):
        fake = queued(*line, rounds=line)
        free(fake, 1)
        for number in (6, 7):
            fake.open(number, comments=[brief_on(number, at="2026-10-29T14:01:00Z", body=ROUND)])
            fake.pulls.append({**drafts(number)[0], "number": 100 + number})
        fake.routines["data"] += busy(6, 7)["data"][1:]
        return fake

    def test_a_pass_launches_the_first_in_line_and_only_it(self):
        fake = self.held(6, 7)
        self.assertEqual((fake.coders()[0], fake.launched(), line_of(fake)), (0, [6], [7]))

    def test_a_hand_launch_goes_and_the_next_one_waits(self):
        fake = self.held()
        self.assertEqual((fake.run("6")[0], fake.launched()), (0, [6]))
        self.assertEqual((fake.run("7")[0], fake.launched(), line_of(fake)), (0, [6], [7]))

    def test_a_hand_launch_never_jumps_a_held_round_ahead_in_line(self):
        fake = self.held(6, 7)
        self.assertEqual((fake.run("7")[0], fake.launched(), line_of(fake)), (0, [], [6, 7]))

    def test_a_first_launch_takes_neither_slot(self):
        fake = self.held()
        fake.open(9)
        self.assertEqual((fake.run("9")[0], fake.launched(), line_of(fake)), (0, [], [9]))


if __name__ == "__main__":
    unittest.main()
