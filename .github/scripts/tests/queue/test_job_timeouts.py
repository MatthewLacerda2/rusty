"""Every gated job times out before the queue gives up on its run (#1976).

A job past its `timeout-minutes` is a cancelled run, which the queue re-runs
(#869); a run still going at the queue's `DEADLINE_MINUTES` is a stall, which
it hands back. So every job a gate's `needs:` lists, after the `changes` job it
waits on, must time out below that deadline, and raising a job's limit past it
fails here.
"""

from __future__ import annotations

import re
import unittest

from merging.queue import cli
from tests import SCRIPTS

GATES = {"ci.yml": "ci-gate", "lint.yml": "lint-gate"}


def timeout(workflow: str, job: str) -> int:
    """`job`'s `timeout-minutes` in the workflow text."""
    start = workflow.index(f"\n  {job}:\n")
    end = re.search(r"\n  \S", workflow[start + 1:])
    body = workflow[start:start + 1 + end.start()] if end else workflow[start:]
    return int(re.search(r"\n    timeout-minutes: (\d+)\b", body).group(1))


def needs(workflow: str, gate: str) -> list[str]:
    """The jobs `gate`'s one-line `needs: [...]` lists."""
    body = workflow[workflow.index(f"\n  {gate}:\n"):]
    return [n.strip() for n in re.search(r"\n    needs: \[([^\]]*)\]", body).group(1).split(",")]


class JobTimeouts(unittest.TestCase):
    def test_every_gated_job_times_out_before_the_queue_deadline(self):
        for name, gate in GATES.items():
            text = (SCRIPTS.parent / "workflows" / name).read_text(encoding="utf-8")
            jobs = needs(text, gate)
            self.assertIn("changes", jobs)
            for job in jobs:
                with self.subTest(workflow=name, job=job):
                    after = 0 if job == "changes" else timeout(text, "changes")
                    self.assertLess(after + timeout(text, job), cli.DEADLINE_MINUTES)

    def test_a_timeout_is_read_from_its_own_job(self):
        text = "jobs:\n  a:\n    timeout-minutes: 10\n  b:\n    timeout-minutes: 50\n"
        self.assertEqual(timeout(text, "a"), 10)
        self.assertEqual(timeout(text, "b"), 50)
        self.assertFalse(timeout(text, "b") < cli.DEADLINE_MINUTES)

    def test_a_gates_needs_are_read_from_its_own_job(self):
        text = "jobs:\n  a:\n    needs: [x]\n  gate:\n    needs: [changes, a, b]\n"
        self.assertEqual(needs(text, "gate"), ["changes", "a", "b"])


if __name__ == "__main__":
    unittest.main()
