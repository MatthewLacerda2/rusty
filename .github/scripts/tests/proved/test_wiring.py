"""The workflows wire `proved_tree.py` the way its skip relies on (#1784).

Text checks over the workflow files: the job and step names `BUILT` reads
exist, each `changes` job asks and folds the answer into `code`, a broken
lookup cannot fail `changes`, and every workflow that skips on a push is one
the scheduler starts every night `main` moved, by a dispatch its built jobs run
on in full (the only other run that re-saves `main`'s cache; #2756).
"""

from __future__ import annotations

import re
import unittest

import proved_tree
import scheduled
from tests import SCRIPTS


def body(workflow: str) -> str:
    return (SCRIPTS.parent / "workflows" / workflow).read_text(encoding="utf-8")


def job(text: str, base: str) -> str:
    """The job called `base`, up to the next job."""
    start = text.index(f"\n  {base}:\n")
    end = re.search(r"\n  \S", text[start + 1:])
    return text[start:start + 1 + end.start()] if end else text[start:]


def step(text: str, name: str) -> str:
    """The step called `name`, up to the next step or job."""
    start = text.index(f"- name: {name}\n")
    end = re.search(r"\n\s*- (uses|name):|\n  \S", text[start + 1:])
    return text[start:start + 1 + end.start()] if end else text[start:]


class Wiring(unittest.TestCase):
    def test_built_names_match_the_workflows(self):
        for workflow, jobs in proved_tree.BUILT.items():
            text = body(workflow)
            for base, names in jobs.items():
                with self.subTest(workflow=workflow, job=base):
                    self.assertIn(f"\n  {base}:\n", text)
                    for name in names:
                        self.assertIn(f"- name: {name}\n", job(text, base))

    def test_each_changes_job_asks_and_folds_the_answer_into_code(self):
        for workflow in proved_tree.BUILT:
            with self.subTest(workflow=workflow):
                text = body(workflow)
                self.assertIn(f"proved_tree.py --workflow {workflow}", text)
                self.assertIn("code: ${{ steps.proved.outputs.proved == 'true' && 'false' ||", text)

    def test_a_broken_lookup_fails_the_step_not_the_job(self):
        for workflow in proved_tree.BUILT:
            with self.subTest(workflow=workflow):
                asks = step(body(workflow), "Was this tree already proved?")
                self.assertIn("continue-on-error: true", asks)
                self.assertRegex(asks, r"timeout-minutes: [1-4]\n")
                self.assertIn("steps.filter.outputs.code != 'false'", asks)

    def test_a_ready_pull_request_asks_with_its_event_and_a_draft_does_not(self):
        # #2333: the script reads the merge on `pull_request` only when told the event.
        ready = "(github.event_name == 'pull_request' && !github.event.pull_request.draft)"
        for workflow in proved_tree.BUILT:
            with self.subTest(workflow=workflow):
                text = job(body(workflow), "changes")
                asks = step(text, "Was this tree already proved?")
                self.assertIn(f"if: (github.event_name == 'push' || {ready}) &&", asks)
                self.assertIn('--event "${{ github.event_name }}" --sha "${{ github.sha }}"', asks)
                self.assertIn(f"- uses: actions/checkout@v7\n        if: github.event_name == 'push' || {ready}"
                              " || inputs.base != ''\n", text)

    def test_the_queues_dispatch_filters_against_its_base(self):
        # #2789: `queue.proof.ensure` passes `base`, and `changes` diffs against it,
        # so a Markdown-only pull request skips its build on the queue's run too.
        for workflow in proved_tree.BUILT:
            with self.subTest(workflow=workflow):
                text = body(workflow)
                self.assertRegex(text, r"\n      base:\n        description: .*\n        type: string\n")
                changes = job(text, "changes")
                self.assertIn("if: github.event_name == 'pull_request' || github.event_name == 'push' || inputs.base != ''\n",
                              changes)
                self.assertIn("base: ${{ inputs.base }}\n          ref: ${{ inputs.base != '' && github.sha || '' }}\n",
                              changes)

    def test_a_pull_request_decider_change_never_asks_the_script(self):
        # #2333: a PR's step runs the PR's own copy, so the YAML holds this, not the script;
        # a push runs `main`'s copy, whose `keyed()` holds `DECIDER`, so the clause is PR-only.
        # What the `decider:` filter lists is `test_decider.py`'s.
        for workflow in proved_tree.BUILT:
            with self.subTest(workflow=workflow):
                asks = step(job(body(workflow), "changes"), "Was this tree already proved?")
                self.assertIn("&& (github.event_name != 'pull_request' || steps.filter.outputs.decider != 'true')\n",
                              asks)

    def test_the_scheduler_starts_each_workflow_by_a_dispatch_its_built_jobs_run_on(self):
        nightly = {d.workflow for d in scheduled.NIGHTLY}
        for workflow, jobs in proved_tree.BUILT.items():
            text = body(workflow)
            with self.subTest(workflow=workflow):
                self.assertIn(workflow, nightly)
                self.assertIn("\n  workflow_dispatch:\n", text)
            for base in jobs:
                with self.subTest(workflow=workflow, job=base):
                    self.assertIn("github.event_name == 'workflow_dispatch'", job(text, base))


if __name__ == "__main__":
    unittest.main()
