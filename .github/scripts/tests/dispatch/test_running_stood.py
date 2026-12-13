"""#2857: a coder that stood down before its first push frees its slot at once."""

from __future__ import annotations

import unittest

from dispatch import running
from tests.dispatch.test_running import FIRED, SOON, hub, note

AFTER = "2026-11-07T04:00:00Z"
BEFORE = "2026-11-07T03:00:00Z"
DOWN = "Standing down\n\nBlocked by #9."


class StoodDown(unittest.TestCase):
    def test_a_stand_down_after_the_fire_frees_the_slot(self):
        got = running.state(FIRED, hub(comments={2: [note(DOWN, AFTER)]}))
        self.assertEqual(got, ("ended", running.STOOD_DOWN))
        self.assertTrue(running.named(*got))

    def test_an_earlier_rounds_stand_down_does_not(self):
        self.assertEqual(running.state(FIRED, hub(comments={2: [note(DOWN, BEFORE)]})),
                         ("running", "no pull request yet"))

    def test_an_untrusted_stand_down_does_not(self):
        self.assertEqual(running.state(FIRED, hub(comments={2: [note(DOWN, AFTER, who="NONE")]}))[0], "running")

    def test_a_later_brief_is_still_a_hand_back(self):
        later = [note(DOWN, AFTER), note("Brief\n\nBranch: x", "2026-11-07T04:05:00Z")]
        self.assertEqual(running.state(FIRED, hub(comments={2: later})),
                         ("ended", "a newer brief waits for its relaunch"))

    def test_a_draft_pull_request_is_not_stood_down(self):
        self.assertEqual(running.state(FIRED, hub([{"number": 102, "draft": True, "head": {"ref": "2-s"}}],
                                                   {2: [note(DOWN, AFTER)]}))[0], "running")

    def test_unreadable_comments_are_unknown(self):
        github = hub()
        github.comments = lambda n: None
        self.assertEqual(running.state(FIRED, github)[0], "unknown")


if __name__ == "__main__":
    unittest.main()
