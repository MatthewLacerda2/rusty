"""A red `scheduled` run files the runs it started that failed, by name (#2778).

Those runs fire no `workflow_run` (the scheduler's `GITHUB_TOKEN` dispatched
them), so the scheduler's `results` job goes red with one `scheduled-run`
annotation per run not green, and `main-health.sh` reads them through the
check-runs API. The stubbed `gh` is `test_job_race.py`'s, with the annotations
endpoint answered from a file; the script runs dry, as the workflow's replay does.
"""

import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

from tests import SCRIPTS
from tests.health.test_job_race import GH, RUN

SCHEDULER = {**RUN, "name": "scheduled", "event": "schedule"}
ANNOTATIONS = '  *"/check-runs/"*"/annotations"*) jq -r "$jq_expr" "$dir/annotations.json" ;;\n'
STUB = GH.replace('  *"/actions/runs/"*)', ANNOTATIONS + '  *"/actions/runs/"*)')
JOBS = {"jobs": [{"id": 7, "name": "dispatch", "conclusion": "success"},
                 {"id": 8, "name": "results", "conclusion": "failure"}]}
NOTES = [{"title": "scheduled-run", "message": "cargo-test (failure) https://gh/runs/41"},
         {"title": "scheduled-run", "message": "lint (never found)"},
         {"title": "other", "message": "Process completed with exit code 1."}]


def health(run: dict, notes: list) -> str:
    with tempfile.TemporaryDirectory() as tmp:
        d = Path(tmp)
        (d / "gh").write_text(STUB)
        (d / "gh").chmod(0o755)
        (d / "run.json").write_text(json.dumps(run))
        (d / "jobs.0").write_text(json.dumps(JOBS))
        (d / "annotations.json").write_text(json.dumps(notes))
        env = {**os.environ, "PATH": f"{d}:{os.environ['PATH']}", "REPO": "o/r", "RUN_ID": "1",
               "DRY_RUN": "true", "JOBS_RETRY_INTERVAL": "0", "JOBS_RETRY_ATTEMPTS": "1"}
        return subprocess.run(["bash", str(SCRIPTS / "main-health.sh")], env=env, text=True,
                              capture_output=True, check=True).stdout


@unittest.skipUnless(shutil.which("jq"), "the stubbed gh filters with jq")
class Nightly(unittest.TestCase):
    def test_the_issue_names_each_failed_run_with_its_link(self):
        out = health(SCHEDULER, NOTES)
        self.assertIn("The nightly `cargo-test`, `lint` failed on `main` (started by the `scheduled` workflow).", out)
        self.assertIn("  - the nightly `cargo-test`: failure (run https://gh/runs/41)", out)
        self.assertIn("  - the nightly `lint`: never found", out)
        self.assertNotIn("exit code 1", out)

    def test_the_signature_names_the_runs_but_not_their_links(self):
        out = health(SCHEDULER, NOTES)
        self.assertIn("jobs=results (failure);nightly cargo-test (failure);nightly lint (never found);", out)
        self.assertNotIn("nightly cargo-test (failure) https", out.split("main-health:")[1].split("|end")[0])

    def test_another_workflows_annotations_are_not_read(self):
        out = health({**RUN, "conclusion": "failure"}, NOTES)
        self.assertNotIn("nightly", out)
        self.assertIn("The `ci` workflow went red", out)


if __name__ == "__main__":
    unittest.main()
