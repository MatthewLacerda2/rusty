"""#3322: a coder whose run is idle on a still draft is said once per head and launch; nothing else is."""

from __future__ import annotations

import argparse
import json
import tempfile
import unittest
from datetime import datetime, timedelta, timezone
from pathlib import Path

import coders
from dispatch import running
from merging.view import ended

NOW = datetime(2026, 12, 10, 12, 0, tzinfo=timezone.utc)
ROUTINE = {"id": "trig_1", "name": "rusty #7", "created_at": "2026-12-10T08:00:00Z",
           "last_run": {"fired_at": "2026-12-10T09:00:00Z"}}
IDLE = {"data": [{"created_at": "2026-12-10T09:00:00Z", "worker_status": "idle"}]}


def draft(updated="2026-12-10T11:00:00Z", draft=True, sha="aaa", who="OWNER") -> dict:
    return {"number": 70, "draft": draft, "updated_at": updated, "head": {"ref": "7-x", "sha": sha},
            "author_association": who, "body": "Closes #7\n\n## What\n\nThe sky.\n\n**Draft:** the stars need a decision."}


def run(pulls=None, told=(), asked=None, now=NOW, **effects):
    fx = argparse.Namespace(**{"coders": lambda: [ROUTINE], "runs": lambda i: IDLE, "waiting": set,
                               "thread": lambda n: [], "blockers": lambda n: [], **effects})
    return ended.lines("Q:", [draft()] if pulls is None else pulls, fx, {} if asked is None else asked, list(told), now)


class Ended(unittest.TestCase):
    def test_an_idle_run_on_a_draft_is_said_once_with_why(self):
        said, told = run()
        self.assertEqual(said, ["Q: #70: its coder ended and the pull request is still a draft:"
                                " Draft: the stars need a decision."])
        self.assertEqual(run(told=told)[0], [])
        self.assertTrue(ended.waits(ROUTINE, [draft()], told))

    def test_a_new_commit_or_a_new_launch_is_said_again_and_clears_the_wait(self):
        told = run()[1]
        again = {**ROUTINE, "id": "trig_2", "created_at": "2026-12-10T10:00:00Z"}
        self.assertEqual(len(run(pulls=[draft(sha="bbb")], told=told)[0]), 1)
        self.assertEqual(len(run(told=told, coders=lambda: [ROUTINE, again])[0]), 1)
        self.assertFalse(ended.waits(again, [draft()], told))
        unfired = {**again, "last_run": None, "enabled": True}
        self.assertEqual(run(told=told, coders=lambda: [ROUTINE, unfired])[0], [])

    def test_silent_for_a_working_run_a_ready_one_or_one_not_counted(self):
        working = {"data": [{"worker_status": "running"}]}
        young = {**ROUTINE, "last_run": {"fired_at": "2026-12-10T11:55:00Z"}}
        brief = {"body": "Brief\nx", "author_association": "OWNER", "created_at": "2026-12-10T10:00:00Z"}
        for case in (run(runs=lambda i: working), run(runs=lambda i: {"data": []}), run(pulls=[draft(draft=False)]),
                     run(pulls=[draft(updated="2026-12-10T11:55:00Z")]), run(pulls=[draft(who="NONE")]),
                     run(coders=lambda: [young]), run(waiting=lambda: {7}), run(blockers=lambda n: [3]),
                     run(thread=lambda n: [brief])):
            self.assertEqual(case[0], [])

    def test_a_failed_read_says_nothing_and_is_made_again(self):
        for effects in ({"coders": lambda: None}, {"runs": lambda i: None}, {"waiting": lambda: None},
                        {"thread": lambda n: None}, {"blockers": lambda n: None}):
            asked = {}
            self.assertEqual((run(asked=asked, **effects)[0], asked), ([], {}), effects)

    def test_the_runs_are_read_at_most_once_in_five_minutes(self):
        read, asked = [], {}
        working = lambda i: read.append(i) or {"data": [{"worker_status": "running"}]}
        for minutes in (0, 2, 5):
            run(asked=asked, runs=working, now=NOW + timedelta(minutes=minutes))
        self.assertEqual(read, ["trig_1", "trig_1"])

    def test_make_coders_names_it_waiting_and_it_stays_counted(self):
        with tempfile.TemporaryDirectory() as folder:
            line = Path(folder) / "coders-waiting.json"
            line.with_name("quiet.json").write_text(json.dumps({"ended": run()[1]}))
            places = coders.drafts_waiting([(ROUTINE, "running", "draft pull request")], [draft()], line)
        self.assertEqual(places, [(ROUTINE, "running", "waiting: its session ended on a draft")])

    def test_a_round_about_to_launch_is_not_said_to_have_ended(self):
        brief = {"body": "Brief\nRound: review", "author_association": "OWNER", "created_at": "2026-12-10T11:58:00Z"}
        self.assertEqual(run(thread=lambda n: [brief])[0], [])

    def test_make_coders_leaves_a_readied_draft_and_a_rounds_hold_as_they_are(self):
        with tempfile.TemporaryDirectory() as folder:
            line = Path(folder) / "coders-waiting.json"
            line.with_name("quiet.json").write_text(json.dumps({"ended": run()[1]}))
            for why, pull in ((running.REVIEWING, draft(draft=False)), (running.LAUNCHING, draft())):
                places = [(ROUTINE, "running", why)]
                self.assertEqual(coders.drafts_waiting(places, [pull], line), places)

    def test_runs_without_a_worker_status_are_said_once(self):
        asked, odd = {}, lambda i: {"data": [{"id": "cse_1"}]}
        said = run(asked=asked, runs=odd)[0] + run(asked=asked, runs=odd, now=NOW + timedelta(minutes=5))[0]
        self.assertEqual(len(said), 1)
        self.assertIn("worker_status", said[0])


if __name__ == "__main__":
    unittest.main()
