"""The one schedule is watched (#2756): `main-health` files the scheduler's own red,
and the scheduler replays its dispatched runs through `main-health` the next night,
so a red scheduled run is filed whether or not GitHub fires `workflow_run` for a
run its `GITHUB_TOKEN` dispatched.
"""

from __future__ import annotations

import re
import unittest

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


class Replay(unittest.TestCase):
    def test_each_workflows_newest_run_is_replayed_only_when_it_was_a_dispatch(self):
        newest = {"ci.yml": {"id": 1, "event": "workflow_dispatch"}, "lint.yml": {"id": 2, "event": "push"},
                  "coverage.yml": None, "board.yml": {"id": 4, "event": "workflow_dispatch"}}
        self.assertEqual(scheduled_sweep.to_replay(newest), [1, 4])
        self.assertEqual(scheduled_sweep.to_replay({}), [])


if __name__ == "__main__":
    unittest.main()
