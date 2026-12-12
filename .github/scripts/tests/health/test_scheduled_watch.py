"""The one schedule is watched (#2756): `main-health` files the scheduler's own red,
and the scheduler replays its dispatched runs through `main-health` the next night,
so a red scheduled run is filed whether or not GitHub fires `workflow_run` for a
run its `GITHUB_TOKEN` dispatched.
"""

from __future__ import annotations

import re
import unittest
from unittest import mock

import scheduled_sweep
from tests import SCRIPTS
from tests.health.test_scheduled_filter import SCHEDULED, health
from tests.workflows import read


def watch_faults(yml: str, sh: str) -> list[str]:
    """Where main-health.yml's `workflow_run.workflows` and main-health.sh's
    `WATCHED` disagree, or leave out the scheduler."""
    listed = re.search(r"^    workflows: \[(.*)\]$", yml, re.M)
    watched = re.search(r"^WATCHED='(.*)'$", sh, re.M)
    if not listed or not watched:
        return ["cannot read the watched workflows"]
    yml_set = {w.strip() for w in listed.group(1).split(",")}
    sh_set = set(watched.group(1).split())
    faults = [] if yml_set == sh_set else [f"the workflow lists {sorted(yml_set)}, the script {sorted(sh_set)}"]
    return faults + ([] if "scheduled" in yml_set & sh_set else ["`scheduled` is not watched"])


class Watched(unittest.TestCase):
    def test_main_health_watches_the_scheduler_in_both_lists(self):
        self.assertEqual(watch_faults(read("main-health.yml"), (SCRIPTS / "main-health.sh").read_text()), [])

    def test_the_check_flags_a_drift_and_a_missing_scheduler(self):
        sh = "WATCHED='ci scheduled'\n"
        self.assertEqual(watch_faults("    workflows: [ci, scheduled]\n", sh), [])
        self.assertNotEqual(watch_faults("    workflows: [ci, lint, scheduled]\n", sh), [])
        self.assertNotEqual(watch_faults("    workflows: [ci]\n", "WATCHED='ci'\n"), [])
        self.assertNotEqual(watch_faults("", sh), [])

    def test_the_schedulers_own_run_is_filed(self):
        self.assertIn("state=red", health({**SCHEDULED, "name": "scheduled", "event": "schedule"}))

    def test_the_scheduler_step_after_the_replay_runs_even_when_it_failed(self):
        text = read("scheduled.yml")
        replay, start = text.index("scheduled_sweep.py"), text.index("scheduled.py\n")
        self.assertLess(replay, start)
        self.assertIn("if: ${{ !cancelled() }}", text[replay:start])


TUE, WED = "2026-12-08T03:07:00Z", "2026-12-09T03:07:00Z"


def run(id_: int, done: str, event: str = "workflow_dispatch") -> dict:
    return {"id": id_, "event": event, "updated_at": done}


class Replay(unittest.TestCase):
    def test_a_run_the_previous_night_already_replayed_is_not_replayed_again(self):
        tuesdays_red = run(1, "2026-12-08T04:30:00Z")
        self.assertEqual(scheduled_sweep.to_replay({"cargo-test.yml": [tuesdays_red]}, TUE), [1])
        self.assertEqual(scheduled_sweep.to_replay({"cargo-test.yml": [tuesdays_red]}, WED), [])

    def test_each_workflows_newest_dispatched_run_in_the_window_is_replayed(self):
        runs = {"ci.yml": [run(5, "2026-12-09T09:00:00Z", "push"), run(3, "2026-12-08T05:00:00Z"),
                           run(2, "2026-12-07T05:00:00Z")],
                "lint.yml": [run(4, "2026-12-08T04:00:00Z"), run(1, "2026-12-08T03:30:00Z")],
                "coverage.yml": None, "board.yml": []}
        self.assertEqual(scheduled_sweep.to_replay(runs, TUE), [3, 4])
        self.assertEqual(scheduled_sweep.to_replay(runs, None), [3, 4])
        self.assertEqual(scheduled_sweep.to_replay({}, TUE), [])

    def test_the_query_asks_for_dispatched_runs_so_a_later_push_run_hides_none(self):
        asked = []
        with mock.patch.object(scheduled_sweep, "gh", lambda *a: asked.append(a[-1]) or '{"workflow_runs": []}'):
            self.assertEqual(scheduled_sweep.dispatched_runs("o/r", "ci.yml"), [])
        self.assertIn("event=workflow_dispatch", asked[0])
        self.assertIn("branch=main", asked[0])
        with mock.patch.object(scheduled_sweep, "gh", lambda *a: None):
            self.assertIsNone(scheduled_sweep.dispatched_runs("o/r", "ci.yml"))

    def test_the_window_starts_at_the_previous_successful_scheduler_run(self):
        prev = {"id": 9, "run_started_at": TUE, "created_at": "2026-12-08T03:06:00Z"}
        with mock.patch.object(scheduled_sweep, "previous_run", lambda *a: prev):
            self.assertEqual(scheduled_sweep.window_start("o/r", "10"), TUE)
        with mock.patch.object(scheduled_sweep, "previous_run", lambda *a: None):
            self.assertIsNone(scheduled_sweep.window_start("o/r", "10"))


if __name__ == "__main__":
    unittest.main()
