"""main-health.sh files a run the one schedule started, and never a hand proof run (#2756).

Both are `workflow_dispatch`; `scheduled.yml` dispatches with `scheduled=true`,
whose `run-name` names the run `<workflow>: scheduled run`. The stubbed `gh` is
`test_job_race.py`'s; every run here has a red job, so a run that is evaluated
says `state=red` and one that is filtered out says `nothing to do`.
"""

import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

from tests import SCRIPTS
from tests.health.test_job_race import GH, RUN, jobs

SCHEDULED = {**RUN, "event": "workflow_dispatch", "display_title": "ci: scheduled run"}


def health(run: dict, dry_run: str = "true") -> str:
    with tempfile.TemporaryDirectory() as tmp:
        d = Path(tmp)
        (d / "gh").write_text(GH)
        (d / "gh").chmod(0o755)
        (d / "run.json").write_text(json.dumps(run))
        (d / "jobs.0").write_text(jobs("failure"))
        env = {**os.environ, "PATH": f"{d}:{os.environ['PATH']}", "REPO": "o/r", "RUN_ID": "1",
               "DRY_RUN": dry_run, "JOBS_RETRY_INTERVAL": "0", "JOBS_RETRY_ATTEMPTS": "1"}
        return subprocess.run(["bash", str(SCRIPTS / "main-health.sh")], env=env, text=True,
                              capture_output=True, check=True).stdout


@unittest.skipUnless(shutil.which("jq"), "the stubbed gh filters with jq")
class ScheduledFilter(unittest.TestCase):
    def test_a_scheduled_run_on_main_is_filed(self):
        self.assertIn("state=red", health(SCHEDULED))

    def test_a_hand_dispatch_or_a_mislabelled_one_is_not(self):
        for run in ({**SCHEDULED, "display_title": "ci"},
                    {**SCHEDULED, "display_title": "lint: scheduled run"},
                    {**SCHEDULED, "event": "pull_request"}):
            with self.subTest(run=run):
                self.assertIn("nothing to do", health(run))

    def test_a_dry_run_replays_a_scheduled_run_off_main_and_a_real_one_does_not(self):
        branch = {**SCHEDULED, "head_branch": "2756-one-schedule"}
        out = health(branch)
        self.assertIn("as if it were on main", out)
        self.assertIn("state=red", out)
        self.assertIn("nothing to do", health(branch, dry_run="false"))
        self.assertIn("nothing to do", health({**branch, "display_title": "ci"}))


if __name__ == "__main__":
    unittest.main()
