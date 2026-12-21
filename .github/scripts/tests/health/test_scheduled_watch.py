"""The one schedule is watched (#2756): `main-health` lists the scheduler in both its
workflow's `workflow_run.workflows` and its script's `WATCHED`, and files the
scheduler's own red, since a broken scheduler starts nothing.
"""

from __future__ import annotations

import re
import shutil
import unittest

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

    @unittest.skipUnless(shutil.which("jq"), "the stubbed gh filters with jq")
    def test_the_schedulers_own_run_is_filed(self):
        self.assertIn("state=red", health({**SCHEDULED, "name": "scheduled", "event": "schedule"}))


if __name__ == "__main__":
    unittest.main()
