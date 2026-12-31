"""`make full-run` (#3288): what it dispatches, that it waits, and that nothing it lost reads as green."""

from __future__ import annotations

import re
import unittest

import full_run
import proved_tree
from tests.workflows import read


def run(conclusion: str | None = "success", status: str = "completed") -> dict:
    return {"status": status, "conclusion": conclusion, "html_url": "https://gh/runs/1"}


def told(ids: dict, runs: dict, jobs: list[dict] | None = None) -> tuple[str, bool]:
    lines, green = full_run.report(ids, runs, lambda _: jobs)
    return "\n".join(lines), green


class Dispatch(unittest.TestCase):
    def test_main_draws_random_seeds_and_a_branchs_proof_keeps_the_gates(self):
        seed = "inputs[random_seed]=true"
        self.assertIn(seed, full_run.fields("main", full_run.WORKFLOWS["ci.yml"]))
        self.assertNotIn(seed, full_run.fields("3288-x", full_run.WORKFLOWS["ci.yml"]))

    def test_no_run_passes_a_base_so_each_runs_everything(self):
        for workflow, inputs in full_run.WORKFLOWS.items():
            self.assertNotIn("inputs[base]", " ".join(full_run.fields("main", inputs)), workflow)

    def test_it_runs_the_gating_workflows_on_inputs_they_declare(self):
        self.assertEqual(set(full_run.WORKFLOWS), set(proved_tree.BUILT))
        for workflow, inputs in full_run.WORKFLOWS.items():
            text = read(workflow)
            self.assertNotRegex(text, r"(?m)^run-name:", "the merge scripts find its runs by the workflow's name")
            for name in inputs:
                self.assertRegex(text, rf"(?m)^      {re.escape(name)}:$")


class Wait(unittest.TestCase):
    def poll(self, answers: dict[int, list], limit: float = 600.0) -> tuple[dict, float]:
        now = [0.0]

        def sleep(seconds: float) -> None:
            now[0] += seconds

        def ask(run_id: int) -> dict | None:
            return answers[run_id].pop(0) if len(answers[run_id]) > 1 else answers[run_id][0]

        return full_run.wait({f"{i}.yml": i for i in answers}, ask, lambda: now[0], sleep, limit), now[0]

    def test_it_waits_for_every_run(self):
        runs, waited = self.poll({1: [run(None, "queued"), run(None, "in_progress"), run()], 2: [run()]})
        self.assertEqual((runs["1.yml"]["conclusion"], waited), ("success", 2 * full_run.POLL_SECONDS))

    def test_a_failed_read_keeps_the_run_and_is_asked_again(self):
        runs, _ = self.poll({1: [run(None, "in_progress"), None, run("failure")]})
        self.assertEqual(runs["1.yml"]["conclusion"], "failure")

    def test_it_stops_at_the_limit(self):
        runs, waited = self.poll({1: [run(None, "in_progress")]}, limit=300)
        self.assertEqual((runs["1.yml"]["status"], waited), ("in_progress", 300))


class Report(unittest.TestCase):
    def test_all_green_is_green(self):
        self.assertTrue(told({"ci.yml": 1, "lint.yml": 2}, {"ci.yml": run(), "lint.yml": run()})[1])

    def test_a_red_run_names_its_failed_jobs_and_only_those(self):
        jobs = [{"name": "deny", "conclusion": "failure", "html_url": "https://gh/job/7"},
                {"name": "blender", "conclusion": "success"}, {"name": "fix-proof", "conclusion": "skipped"}]
        text, green = told({"ci.yml": 1}, {"ci.yml": run("failure")}, jobs)
        self.assertFalse(green)
        self.assertIn("deny (failure) https://gh/job/7", text)
        self.assertNotRegex(text, "blender|fix-proof")

    def test_a_run_cancelled_unfinished_unread_or_never_started_is_not_green(self):
        lost = {"cancelled": run("cancelled"), "still in_progress": run(None, "in_progress"), "still unread": {}}
        for word, found in lost.items():
            with self.subTest(word=word):
                text, green = told({"ci.yml": 1}, {"ci.yml": found})
                self.assertFalse(green)
                self.assertIn(word, text)
        text, green = told({"ci.yml": None, "lint.yml": 2}, {"lint.yml": run()})
        self.assertFalse(green)
        self.assertIn("ci.yml: not started", text)


if __name__ == "__main__":
    unittest.main()
