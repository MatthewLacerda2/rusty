"""#2754: a coder's run finished with its pull request still a draft and no word is said once; nothing else is."""

from __future__ import annotations

import unittest
from datetime import datetime, timezone

from merging.view import ended

NOW = datetime(2026, 12, 10, 12, 0, tzinfo=timezone.utc)
ROUTINE = {"name": "rusty #7", "created_at": "2026-12-10T08:00:00Z",
           "last_run": {"fired_at": "2026-12-10T09:00:00Z", "finished_at": "2026-12-10T10:00:00Z", "status": "SUCCEEDED"}}


def draft(updated="2026-12-10T10:00:00Z", draft=True) -> dict:
    return {"number": 70, "draft": draft, "updated_at": updated, "head": {"ref": "7-x"}}


def run(routine=ROUTINE, pulls=None, comments=(), told=()):
    return ended.lines("Q:", [routine], [draft()] if pulls is None else pulls, lambda n: list(comments), list(told), NOW)


class Ended(unittest.TestCase):
    def test_a_finished_run_on_a_silent_draft_is_said_once(self):
        said, told = run()
        self.assertEqual(said, ["Q: #70: its coder ended at 2026-12-10 10:00Z and the pull request is still a draft"])
        self.assertEqual(run(told=told)[0], [])

    def test_silent_for_a_running_coder_a_ready_pull_request_or_a_reason_given(self):
        running = {**ROUTINE, "last_run": {"fired_at": "2026-12-10T09:00:00Z"}}
        recent = {**ROUTINE, "last_run": {**ROUTINE["last_run"], "finished_at": "2026-12-10T11:55:00Z"}}
        for case in (run(running), run(recent), run(pulls=[draft(draft=False)]), run(pulls=[]),
                     run(pulls=[draft(updated="2026-12-10T11:00:00Z")]),
                     run(comments=[{"created_at": "2026-12-10T10:01:00Z"}])):
            self.assertEqual(case[0], [])

    def test_a_comment_older_than_the_fire_is_no_reason(self):
        self.assertEqual(len(run(comments=[{"created_at": "2026-12-10T08:30:00Z"}])[0]), 1)

    def test_unread_comments_wait_for_the_next_poll(self):
        said, told = ended.lines("Q:", [ROUTINE], [draft()], lambda n: None, [], NOW)
        self.assertEqual((said, told), ([], []))


if __name__ == "__main__":
    unittest.main()
