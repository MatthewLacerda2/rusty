"""The commands the planned steps run, the recipes they come from, and the line a run ends on."""

from __future__ import annotations

import re
import unittest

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
        self.assertEqual(RECIPES.dev_shards, [f"count:{k}/8" for k in range(1, 9)])
        parts = tests_of("rusty-physics", "rusty-time")
        self.assertEqual(list(parts), [f"test-{p}" for p in RECIPES.parts])
        picked = "package(=rusty-physics) | package(=rusty-time)"
        self.assertEqual(parts["test-default"][0][-2:], ["-E", f"({RECIPES.suite}) & ({picked})"])
        self.assertEqual(parts["test-dev2"][0][-6:], ["--features", "dev", "--partition", "count:2/8", "-E", picked])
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
        self.assertIn("make gates STEP=test-dev1  # cargo nextest run", printed)
        self.assertIn("make gates STEP=clippy  # make --no-print-directory clippy", printed)


class Fallback(unittest.TestCase):
    def test_a_full_run_is_every_gate_one_step_per_heavy_gate_and_part(self):
        names = [name for name, _ in gate_run.full(RECIPES)]
        parts = [f"test-{p}" for p in ("default", *(f"dev{k}" for k in range(1, 9)), "doc")]
        self.assertEqual(names, ["quick-gates", "clippy", "doc", *parts, "fuzz-check", "deny"])
        commands = dict(gate_run.full(RECIPES))
        self.assertEqual(commands["test-dev1"][0][-2:], ["test", "PART=dev1"])
        self.assertEqual(commands["fuzz-check"][0][-1], "FUZZ_CHECK=--if-changed")
        self.assertEqual(gate_run.steps(gate_plan.Plan(fallback="x"), RECIPES), gate_run.full(RECIPES))


class Summary(unittest.TestCase):
    def test_it_names_what_ran_and_what_ci_still_runs(self):
        line = gate_run.summary(plan("crates/time/src/clock.rs"), "abc1234", 4)
        self.assertTrue(line.startswith("Gates on abc1234: ran quick-gates; clippy; doc; tests of rusty-time"))
        self.assertIn("package() filter", line)
        self.assertIn("Left to CI: the tests of the other 3 workspace packages, deny.", line)
        self.assertIn("Skipped by CI too: fuzz-check.", line)

    def test_a_diff_ci_does_not_build_leaves_nothing_to_it(self):
        line = gate_run.summary(plan("docs/testing.md"), "abc", 4)
        self.assertIn("Left to CI: nothing.", line)
        self.assertIn("Skipped by CI too: clippy, doc, the tests of all 4 workspace packages, deny, fuzz-check.", line)

    def test_a_fuzz_change_runs_fuzz_check_and_says_nothing_of_skipping_it(self):
        line = gate_run.summary(plan("crates/core/src/lib.rs"), "abc", 4)
        self.assertIn("fuzz-check", line.split("Left to CI")[0])
        self.assertNotIn("Skipped by CI too", line)


if __name__ == "__main__":
    unittest.main()
