"""`ci.yml` follows the plan, and falls back to every test wherever it is missing."""

from __future__ import annotations

import re
import subprocess
import unittest

import scheduled
from merging.verdict import planned
from tests import SCRIPTS
from tests.proved.test_decider import imported, matches
from tests.proved.test_wiring import body, job, step

CI = body("ci.yml")
CHANGES, BUILD, GATE = (job(CI, name) for name in ("changes", "build-test", "ci-gate"))
AGREE = "The shards ran what the plan says"


def script(text: str, name: str) -> str:
    """The `run: |` body of step `name`."""
    return step(text, name).split("run: |\n", 1)[1]


def agrees(plan: str, code: str = "true", engine: str = "true") -> bool:
    env = {"PLAN": plan, "CODE": code, "ENGINE": engine, "PATH": "/usr/bin:/bin"}
    return subprocess.run(["bash", "-e", "-c", script(GATE, AGREE)], env=env, capture_output=True).returncode == 0


class Fallbacks(unittest.TestCase):
    def test_no_plan_is_the_whole_suite(self):
        default = re.search(r"plan: \"\$\{\{ steps\.plan\.outputs\.line \|\| '([^']+)' \}\}\"\n", CHANGES)[1]
        self.assertEqual(planned.parse(default).kind, planned.WHOLE)
        self.assertIn("|| steps.plan.outputs.engine || 'true' }}", CHANGES)
        self.assertIn("steps.plan.outputs.doctests || 'true' }}", CHANGES)

    def test_a_broken_plan_fails_the_step_not_the_job(self):
        self.assertIn("continue-on-error: true", step(CHANGES, "Plan the tests"))

    def test_a_change_to_the_planner_is_never_asked_of_it(self):
        self.assertIn("steps.filter.outputs.planner != 'true'\n", step(CHANGES, "Plan the tests"))
        block = re.search(r"\n            planner:\n((?: {14}- .*\n)+)", CHANGES)[1]
        globs = re.findall(r"'([^']+)'", block)
        source = SCRIPTS / "ci_plan.py"
        for path in imported(source.read_text(encoding="utf-8")) | {source, SCRIPTS.parent / "workflows/ci.yml"}:
            name = path.relative_to(SCRIPTS.parent.parent).as_posix()
            self.assertTrue(any(matches(name, g) for g in globs), name)

    def test_an_empty_filter_runs_the_suite_and_a_given_one_is_followed(self):
        for name, var in (("Test (engine, default)", "TESTS_DEFAULT"), ("Test (engine, dev features)", "TESTS_DEV")):
            narrowed, whole = script(BUILD, name).split("elif", 1)
            self.assertIn(f'[ -n "${var}" ]; then', narrowed)
            self.assertIn(f'-E "${var}" --partition', narrowed)
            self.assertNotIn(var, whole)
            self.assertIn("cargo nextest run --profile ci", whole)

    def test_the_nightly_run_of_main_passes_no_base(self):
        ci = next(d for d in scheduled.NIGHTLY if d.workflow == "ci.yml")
        self.assertNotIn("base", repr(ci))


class Shards(unittest.TestCase):
    def test_a_dev_shard_with_nothing_to_run_does_nothing(self):
        steps = re.split(r"\n      - ", BUILD)[1:]
        for text in steps:
            guard = re.search(r"\n        if: (.*)", text)[1]
            if "needs.changes.outputs.engine != 'false'" not in guard:
                self.assertIn("matrix.features == 'default'", guard, text[:60])


class Gate(unittest.TestCase):
    def test_the_gates_first_step_is_named_by_the_plan(self):
        first = GATE.split("    steps:\n", 1)[1]
        first = re.sub(r"^ *#.*\n", "", first, flags=re.M)
        self.assertTrue(first.startswith('      - name: "${{ needs.changes.outputs.plan }}"\n'), first[:80])

    def test_a_plan_with_tests_and_no_shard_that_ran_one_is_red(self):
        some = planned.line(["a"], ["rusty"], [], False)
        self.assertTrue(agrees(some))
        self.assertFalse(agrees(some, engine="false"))
        self.assertFalse(agrees("Plan whole: x.", engine="false"))
        self.assertTrue(agrees(some, code="false", engine="false"))  # Markdown alone, or a proved tree

    def test_no_plan_is_red_and_an_empty_one_is_not(self):
        self.assertFalse(agrees(""))
        self.assertTrue(agrees(planned.line(["a"], [], [], False), engine="false"))


if __name__ == "__main__":
    unittest.main()
