"""The wait: what it starts, when it ends, and what it never calls green."""

from __future__ import annotations

import tempfile
import unittest
from pathlib import Path
from unittest import mock

import ci_wait
from tests.ready_gate.test_ci import PATHS, evidence, planned_ci
from tests.verdict.fixtures import READY, SHA, built, gates_running, job

PULL = {**READY, "isDraft": True, "files": [{"path": p} for p in PATHS]}
GREEN = evidence(planned_ci(), built("lint"))
LIVE = evidence(gates_running(), built("lint"), status="in_progress", conclusion=None)


def drafts() -> tuple[list[dict], dict]:
    """A draft's own runs, still going: they will build nothing."""
    runs, jobs = evidence([job("changes", None)], [job("changes", None)])
    return [{**r, "event": "pull_request", "status": "in_progress", "conclusion": None} for r in runs], jobs


class Wait(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        patch = mock.patch.object(ci_wait, "NOTE", Path(tmp.name, "gates/.ci-wait"))
        patch.start()
        self.addCleanup(patch.stop)
        self.now, self.sent, self.text = 0.0, [], ""

    def wait(self, *polls: tuple, log: str | None = "", refused: str | None = None, seconds: float = 540) -> int:
        left = list(polls)

        def sleep(s: float) -> None:
            self.now += s

        def send(files: list[str]) -> str | None:
            self.sent.append(files)
            return refused

        said: list[str] = []
        status = ci_wait.wait(PULL, lambda _: left.pop(0) if len(left) > 1 else left[0], send, lambda _: log,
                              clock=lambda: self.now, sleep=sleep, seconds=seconds, say=said.append)
        self.text = "\n".join(said)
        return status

    def test_a_green_head_is_green_and_starts_nothing(self):
        self.assertEqual(self.wait(GREEN), ci_wait.GREEN)
        self.assertEqual(self.sent, [])
        self.assertIn(f"green on {SHA[:10]}", self.text)

    def test_no_run_is_dispatched_once_and_never_green(self):
        self.assertEqual(self.wait(([], {}), seconds=200), ci_wait.GOING)
        self.assertEqual(self.sent, [["lint.yml", "ci.yml"]])
        self.assertIn("NOT finished", self.text)
        self.assertEqual(self.wait(([], {}), seconds=60), ci_wait.GOING)  # a second call, or a restarted session
        self.assertEqual(len(self.sent), 1)

    def test_a_dispatch_github_never_listed_is_made_again(self):
        self.assertEqual(self.wait(([], {}), seconds=ci_wait.LISTED_SECONDS + 60), ci_wait.GOING)
        self.assertEqual(len(self.sent), 2)

    def test_a_drafts_own_run_is_not_waited_out_first(self):
        self.assertEqual(self.wait(drafts(), GREEN), ci_wait.GREEN)
        self.assertEqual(self.sent, [["lint.yml", "ci.yml"]])

    def test_a_live_run_is_waited_for_and_named(self):
        self.assertEqual(self.wait(LIVE, GREEN), ci_wait.GREEN)
        self.assertEqual(self.sent, [])
        self.assertIn("still going: ci: build-test", self.text)

    def test_a_red_waits_for_the_other_workflow_then_names_the_job_and_the_test(self):
        red_lint = [job("lint", "failure") | {"id": 9}, job("lint-gate", "failure")]
        runs, jobs = evidence(gates_running(), red_lint, status="in_progress", conclusion=None)
        runs[1]["conclusion"] = "failure"
        done = ([{**runs[0], "status": "completed", "conclusion": "success"}, runs[1]], {**jobs, 1: planned_ci()})
        log = "2026-12-29T20:51:25.98Z         FAIL [ 0.013s] ( 5/9) rusty::integration a::b\n2026-12-29T20:51:25.98Z ok\n"
        self.assertEqual(self.wait((runs, jobs), done, log=log), ci_wait.RED)
        self.assertIn("Red already: lint", self.text)
        self.assertIn("red: lint (failure)", self.text)
        self.assertIn("FAIL [ 0.013s] ( 5/9) rusty::integration a::b", self.text)
        self.assertNotIn("red: lint-gate", self.text)

    def test_a_green_run_of_another_diff_is_not_green(self):
        self.assertEqual(self.wait(evidence(planned_ci(["x"]), built("lint"))), ci_wait.RED)
        self.assertIn("another diff", self.text)

    def test_a_refused_dispatch_says_so(self):
        self.assertEqual(self.wait(([], {}), refused="http 403"), ci_wait.CANNOT)
        self.assertIn("http 403", self.text)


class Log(unittest.TestCase):
    def test_the_names_of_what_failed_each_once(self):
        fail = "FAIL [   0.013s] ( 575/5502) rusty::integration a::b"
        panic = "thread 'a::b' (6799) panicked at tests/a.rs:118:5:"
        log = f"  CACHE_ON_FAILURE: false\n   {fail}\n {panic}\n   {fail}\nFAIL: test_x (t.T.test_x)\nerror[E0308]: mismatched types\n"
        self.assertEqual(ci_wait.failing(log + "##[error]Process completed with exit code 100.\n"),
                         [fail, panic, "FAIL: test_x (t.T.test_x)", "error[E0308]: mismatched types"])

    def test_a_log_that_names_nothing_gives_what_came_before_the_failed_step(self):
        log = "\n".join(f"line {n}" for n in range(100)) + "\n##[error]Process completed with exit code 1.\nafter"
        self.assertEqual(ci_wait.failing(log)[-1], "line 99")
        self.assertEqual(len(ci_wait.failing(log)), ci_wait.SHOWN)


if __name__ == "__main__":
    unittest.main()
