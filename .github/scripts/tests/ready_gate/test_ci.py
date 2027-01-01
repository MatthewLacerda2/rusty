"""A CI run in place of the stamps (#3372): which one the hook takes, and which it refuses."""

from __future__ import annotations

import contextlib
import io
import unittest
from unittest import mock

import ready_gate
from merging.verdict import github, head, planned
from tests.verdict.fixtures import READY, SHA, built, drafted, gate, gates_running, job, run

from .repo import Branch

PATHS = ["crates/time/src/clock.rs"]
OTHER = "d" * 40


def planned_ci(paths=PATHS, runs=True) -> list[dict]:
    return [j for j in built("ci") if j["name"] != "ci-gate"] + [gate(planned.line(paths, runs))]


def linted(line: str) -> list[dict]:
    return [job("changes", "success"), job("lint", "success"), job("lint-gate", "success", [{"name": line, "conclusion": "success"}])]


def evidence(ci: list[dict] | None, lint: list[dict] | None, **fields: object) -> tuple[list[dict], dict]:
    runs = [run(w, **(fields if w == "ci" else {})) for w, jobs in (("ci", ci), ("lint", lint)) if jobs is not None]
    return runs, {1: ci or [], 2: lint or []}


class Hook(unittest.TestCase):
    """`ready_gate.check`, its checkout clean and at [`SHA`], GitHub answering `by`."""

    def check(self, by: dict[str, tuple], gaps=("clippy", "test-dev1"), paths=PATHS, merged=(), number=7) -> str | None:
        pull = {**READY, "isDraft": True, "files": [{"path": p} for p in paths]}
        fakes = {"git": lambda *a, **_: SHA if a[0] == "rev-parse" else "", "pr_head": lambda _: SHA,
                 "needed_here": lambda: list(gaps), "merged": lambda _: list(merged),
                 "missing": lambda *_: [(g, "not stamped", None) for g in gaps]}
        with contextlib.ExitStack() as stack:
            for name, fake in fakes.items():
                stack.enter_context(mock.patch.object(ready_gate, name, fake))
            stack.enter_context(mock.patch.object(ready_gate.ci, "number_of", lambda *_: number))
            stack.enter_context(mock.patch.object(ready_gate.gate_plan.fuzz_gate, "changed_paths", lambda: paths))
            stack.enter_context(mock.patch.object(github, "pull", lambda *_: pull))
            stack.enter_context(mock.patch.object(github, "evidence", lambda _, sha: by.get(sha, ([], {}))))
            stack.enter_context(contextlib.redirect_stderr(io.StringIO()))
            return ready_gate.check(ready_gate.Ready("o/r", branch="b"))

    def test_a_green_built_run_of_this_diffs_plan_passes(self):
        self.assertIsNone(self.check({SHA: evidence(planned_ci(), built("lint"))}))

    def test_a_skipped_run_and_a_drafts_empty_one_do_not(self):
        why = self.check({SHA: evidence(drafted("ci"), drafted("lint"))})
        self.assertIn("nothing on", why)
        self.assertIn("make ci-wait", why)
        self.assertIn("make gates STEP=clippy", why)

    def test_one_workflow_alone_does_not(self):
        self.assertIn("nothing on", self.check({SHA: evidence(planned_ci(), None)}))

    def test_a_run_of_another_head_or_for_another_diff_does_not(self):
        self.assertIn("nothing on", self.check({OTHER: evidence(planned_ci(), built("lint"))}))
        self.assertIn("another diff", self.check({SHA: evidence(planned_ci(["crates/ui/src/lib.rs"]), built("lint"))}))

    def test_a_run_in_flight_does_not(self):
        going = evidence(gates_running(), built("lint"), status="in_progress", conclusion=None)
        self.assertIn("going on", self.check({SHA: going}))

    def test_a_red_run_refuses_even_with_every_stamp(self):
        red = evidence([*planned_ci(), job("build-test (dev, 1/6)", "failure")], built("lint"), conclusion="failure")
        for gaps in (("clippy",), ()):
            self.assertIn("CI is red", self.check({SHA: red}, gaps=gaps) or "")

    def test_a_runner_outage_is_no_answer(self):
        out = [job("changes", "success"), job("build-test", "cancelled"), job("ci-gate", "failure")]
        down = {SHA: evidence(out, built("lint"), conclusion="failure")}
        self.assertIsNone(self.check(down, gaps=()))
        self.assertIn("outage on", self.check(down))

    def test_the_stamps_alone_still_pass(self):
        self.assertIsNone(self.check({}, gaps=()))
        self.assertIsNone(self.check({}, gaps=(), number=None))
        self.assertIn("no pull request is open", self.check({}, number=None))

    def test_a_run_before_a_clean_merge_of_main_counts(self):
        by = {OTHER: evidence(planned_ci(), built("lint"))}
        by[OTHER] = ([{**r, "head_sha": OTHER} for r in by[OTHER][0]], by[OTHER][1])
        self.assertIsNone(self.check(by, merged=[OTHER]))
        red = evidence(planned_ci(), built("lint"), conclusion="failure")
        self.assertIn("CI is red", self.check({SHA: red, **by}, merged=[OTHER]))

    def test_github_not_answering_refuses_and_says_so(self):
        for error in (github.Unreachable("no such host"), SystemExit("http 403")):
            with mock.patch.object(ready_gate, "ci_says", side_effect=error):
                self.assertIn("GitHub could not say", self.check({}, gaps=()))

    def test_markdown_alone_still_asks_the_quick_gates_stamp(self):
        docs = ["docs/ui.md"]
        green = {SHA: evidence(planned_ci(docs, runs=False), linted(planned.line(docs, False)))}
        self.assertIn("quick-gates", self.check(green, gaps=("quick-gates",), paths=docs))
        self.assertIsNone(self.check(green, gaps=("scripts",), paths=docs))


class Lint(unittest.TestCase):
    """A `lint` run that skipped the tooling's tests answers only for a diff that may."""

    def state(self, line: str, paths=PATHS) -> str:
        pull = {**READY, "files": [{"path": p} for p in paths]}
        return head.said(pull, *evidence(planned_ci(paths), linted(line))).state

    def test_the_diffs_own_skip_and_any_run_of_them_pass(self):
        for line in (planned.line(PATHS, False), planned.line(["x"], True), "Plan whole: x."):
            self.assertEqual(self.state(line), head.GREEN, line)

    def test_a_skip_for_another_diff_or_of_the_tooling_does_not(self):
        self.assertEqual(self.state(planned.line(["x"], False)), head.UNFIT)
        tooling = [".github/scripts/coder.py"]
        self.assertEqual(self.state(planned.line(tooling, False), tooling), head.UNFIT)


class Merged(Branch):
    def test_only_clean_merges_of_main_are_walked_back(self):
        self.git("merge", "-q", "--no-edit", "origin/main")
        self.assertEqual(ready_gate.merged(self.git("rev-parse", "HEAD"), self.root), [self.stamped])
        mine = self.commit("README.md", "words")
        self.assertEqual(ready_gate.merged(mine, self.root), [])

    def test_a_merge_edited_by_hand_is_not(self):
        self.git("merge", "-q", "--no-commit", "origin/main")
        (self.root / "crates/physics/src/lib.rs").write_text("edited in the merge")
        self.git("commit", "-q", "-am", "merge, edited")
        self.assertEqual(ready_gate.merged(self.git("rev-parse", "HEAD"), self.root), [])


if __name__ == "__main__":
    unittest.main()
