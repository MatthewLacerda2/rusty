"""`lint.yml` runs the tooling's tests when the plan says, and its gate holds a skip to it (#3372)."""

from __future__ import annotations

import re
import subprocess
import unittest

import ci_plan
from merging.verdict import planned
from tests.ci_plan.test_trains import read_once
from tests.ci_plan.test_wiring import script
from tests.proved.test_wiring import body, job, step

LINT = body("lint.yml")
CHANGES, RUN, GATE = (job(LINT, name) for name in ("changes", "lint", "lint-gate"))
STEP = "Tooling tests (.github/scripts, tools/launcher, tools/breaker)"
SOME, NONE = planned.line(["a"], True), planned.line(["a"], False)


def agrees(plan: str, ran: str = "success", lint: str = "success", proved: str = "false") -> bool:
    env = {"PLAN": plan, "RAN": ran, "LINT": lint, "PROVED": proved, "PATH": "/usr/bin:/bin"}
    text = script(GATE, "The tooling's tests ran when the plan says")
    return subprocess.run(["bash", "-e", "-c", text], env=env, capture_output=True).returncode == 0


class Gate(unittest.TestCase):
    def test_a_skip_is_green_only_when_the_plan_says_so(self):
        self.assertTrue(agrees(NONE, ran="skipped"))
        self.assertFalse(agrees(SOME, ran="skipped"))
        self.assertFalse(agrees("Plan whole: x.", ran="skipped"))
        self.assertFalse(agrees(SOME, ran=""))
        self.assertFalse(agrees("", ran="success"))

    def test_a_run_of_them_a_proved_tree_and_a_drafts_skipped_lint_are_green(self):
        self.assertTrue(agrees(SOME))
        self.assertTrue(agrees(SOME, ran="skipped", proved="true"))
        self.assertTrue(agrees("Plan whole: x.", ran="", lint="skipped"))

    def test_its_first_step_is_named_by_the_plan(self):
        first = re.sub(r"^ *#.*\n", "", GATE.split("    steps:\n", 1)[1], flags=re.M)
        self.assertTrue(first.startswith('      - name: "${{ needs.changes.outputs.plan }}"\n'), first[:80])


class Wiring(unittest.TestCase):
    def test_no_plan_runs_them(self):
        default = re.search(r"plan: \"\$\{\{ steps\.plan\.outputs\.lint \|\| '([^']+)' \}\}\"\n", CHANGES)[1]
        self.assertEqual(planned.parse(default).kind, planned.WHOLE)
        self.assertIn("|| steps.plan.outputs.scripts || 'true' }}", CHANGES)
        asks = step(CHANGES, "Plan the tooling's tests")
        self.assertIn("continue-on-error: true", asks)
        self.assertIn("steps.filter.outputs.tooling != 'true'\n", asks)
        self.assertIn("            tooling:\n              - '.github/**'\n", CHANGES)

    def test_the_step_follows_the_plan_and_not_the_markdown_filter(self):
        runs = step(RUN, STEP)
        self.assertIn("id: scripts\n        if: needs.changes.outputs.scripts != 'false'\n", runs)
        self.assertIn("scripts: ${{ steps.scripts.outcome }}", RUN)


class Planned(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        read_once(cls)

    def test_the_plan_says_whether_they_run_and_why(self):
        unnamed = "crates/navigation/src/" + "corridor.rs"  # whole, this test would name it (`gate_scripts.named`)
        engine = ci_plan.decide([unnamed, "README.md"], "")
        self.assertEqual((engine["scripts"], planned.parse(engine["lint"]).kind), ("false", planned.NONE))
        tooling = ci_plan.decide([".claude/skills/x/SKILL.md"], "")
        self.assertEqual((tooling["scripts"], planned.parse(tooling["lint"]).kind), ("true", planned.SOME))
        self.assertIn(".claude/skills/x/SKILL.md", tooling["scripts_report"])
        whole = ci_plan.decide(None, "")
        self.assertEqual((whole["scripts"], planned.parse(whole["lint"]).kind), ("true", planned.WHOLE))

    def test_another_runs_tree_proves_them_only_if_it_ran_them(self):
        def jobs(line: str) -> list[dict]:
            return [{"name": "lint-gate", "steps": [{"name": line}]}]

        for ran, needs, proved in ((SOME, SOME, True), ("Plan whole: x.", SOME, True), (NONE, SOME, False),
                                   ("Set up job", SOME, False), (NONE, NONE, True)):
            with self.subTest(ran=ran, needs=needs):
                self.assertEqual(planned.answers("lint.yml", jobs(ran), planned.parse(needs)), proved)


if __name__ == "__main__":
    unittest.main()
