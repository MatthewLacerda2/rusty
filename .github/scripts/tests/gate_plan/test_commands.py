"""The commands the planned steps run, the recipes they come from, and the line a run ends on."""

from __future__ import annotations

import re
import subprocess
import unittest
from unittest import mock

import gate_mirror
import gate_plan
import gate_run

from .fixtures import CI, MAKEFILE, RECIPES, plan


def tests_of(*crates: str) -> dict:
    return dict(gate_run.test_steps(gate_plan.Plan(crates=list(crates)), RECIPES))


class Recipes(unittest.TestCase):
    def test_the_suite_seed_and_hint_are_the_makefiles_and_cis(self):
        suite = re.search(r"^DEFAULT_SUITE := -E '(.*)'$", MAKEFILE, re.M)[1]
        self.assertEqual(RECIPES.suite, suite)
        self.assertIn(f"'{RECIPES.seed}'", CI)
        self.assertIn(RECIPES.hint, MAKEFILE)
        self.assertIn("cargo install --locked cargo-nextest", RECIPES.hint)

    def test_tools_lints_clippy_is_the_makefiles_line(self):
        self.assertEqual(RECIPES.lint_clippy[:2], ["cargo", "clippy"])
        self.assertIn(" ".join(RECIPES.lint_clippy), MAKEFILE)


class Commands(unittest.TestCase):
    def test_make_tests_runs_on_the_workspaces_feature_sets_in_its_parts(self):
        self.assertEqual(list(RECIPES.shards), RECIPES.parts[:-1])
        parts = tests_of("rusty-physics", "rusty-time")
        self.assertEqual(list(parts), [f"test-{p}" for p in RECIPES.parts])
        picked = "package(=rusty-physics) | package(=rusty-time)"
        self.assertEqual(parts["test-default2"][0][-4:],
                         ["--partition", "count:2/2", "-E", f"({RECIPES.suite}) & ({picked})"])
        self.assertEqual(parts["test-dev2"][0],
                         [*gate_mirror.SHARD_RUNNER, "--partition", "count:2/12", *gate_run.NEXTEST,
                          "--features", "dev", "-E", picked])
        doc, doc_dev = parts["test-doc"]
        self.assertEqual(doc, ["cargo", "test", "--doc", "--locked"])
        self.assertEqual(doc_dev, [*doc, "--features", "dev"])

    def test_no_run_selects_by_package_so_no_crate_builds_alone(self):
        # A `-p` build loses the features the rest of the workspace unifies in.
        for crate in ("rusty-time", "rusty-physics", "rusty"):
            for cmds in tests_of(crate).values():
                for cmd in cmds:
                    with self.subTest(crate=crate, cmd=cmd):
                        self.assertNotIn("-p", cmd)
                        self.assertFalse(any(f.startswith(crate + "/") for f in cmd))

    def test_plan_prints_one_command_that_stamps_each_step(self):
        printed = gate_run.shown(plan("crates/time/src/clock.rs"), RECIPES)
        self.assertIn("make gates STEP=test-dev1  # python3 .github/scripts/shard_run.py", printed)
        self.assertIn("make gates STEP=clippy  # make --no-print-directory clippy", printed)


class Fallback(unittest.TestCase):
    def test_a_full_run_is_every_gate_one_step_per_heavy_gate_and_part(self):
        names = [name for name, _ in gate_run.full(RECIPES)]
        parts = [f"test-{p}" for p in ("default1", "default2", *(f"dev{k}" for k in range(1, 13)), "doc")]
        self.assertEqual(names, ["quick-gates", "scripts", "clippy", "doc", *parts, "fuzz-check", "deny"])
        commands = dict(gate_run.full(RECIPES))
        self.assertEqual(commands["test-dev1"][0][-2:], ["test", "PART=dev1"])
        self.assertEqual(commands["fuzz-check"][0][-1], "FUZZ_CHECK=--if-changed")
        self.assertEqual(gate_run.steps(gate_plan.Plan(fallback="x"), RECIPES), gate_run.full(RECIPES))


class Stamps(unittest.TestCase):
    """A step leaves the stamp the ready hook asks for."""

    def run_step(self, cmd: list[str], code: int) -> tuple[list, list]:
        done = subprocess.CompletedProcess(cmd, code)
        with mock.patch.object(gate_run.gate_stamp, "begin") as begin, \
             mock.patch.object(gate_run.gate_stamp, "end") as end, \
             mock.patch.object(gate_run.gate_stamp, "state", return_value="s"), \
             mock.patch.object(gate_run.subprocess, "run", return_value=done), mock.patch("builtins.print"):
            gate_run.run_step("test-dev1", [cmd], "1")
        return begin.call_args_list, end.call_args_list

    def test_a_narrowed_run_is_stamped_only_when_it_passes(self):
        begun, ended = self.run_step(["cargo", "nextest"], 0)
        self.assertEqual((len(begun), len(ended)), (1, 1))
        self.assertEqual(ended[0].args[0], ["test-dev1"])
        self.assertEqual(self.run_step(["cargo", "nextest"], 1)[1], [])

    def test_a_make_verb_stamps_itself(self):
        self.assertEqual(self.run_step(["make", "clippy"], 0), ([], []))


class Summary(unittest.TestCase):
    def test_it_names_what_ran_and_what_ci_still_runs(self):
        line = gate_run.summary(plan("crates/time/src/pause.rs"), "abc1234")
        self.assertTrue(line.startswith("Gates on abc1234: ran quick-gates; clippy; doc; every test of rusty-time"))
        self.assertIn("Left to CI: deny.", line)
        self.assertIn("Skipped by CI too: every other engine test, fuzz-check, scripts.", line)

    def test_a_diff_ci_does_not_build_leaves_nothing_to_it(self):
        line = gate_run.summary(plan("docs/ui.md"), "abc")
        self.assertIn("Left to CI: nothing.", line)
        self.assertIn("Skipped by CI too: clippy, doc, deny, every engine test, fuzz-check, scripts.", line)

    def test_a_fuzz_change_runs_fuzz_check_and_says_nothing_of_skipping_it(self):
        line = gate_run.summary(plan("crates/core/src/lib.rs"), "abc")
        self.assertIn("fuzz-check", line.split("Left to CI")[0])
        self.assertNotIn("fuzz-check", line.split("Skipped by CI too")[1])


if __name__ == "__main__":
    unittest.main()
