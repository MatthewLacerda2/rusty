"""When the tooling's own tests run (`gate_scripts.py`, #3372)."""

from __future__ import annotations

import unittest

import gate_plan
import gate_run
import gate_scripts
from merging.verdict.planned import TOOLING

from .fixtures import RECIPES, plan

TESTS = {"t/test_a.py": "# reads: engine/icon/, Cargo.toml\nX = 1\n",
         "t/test_b.py": 'from .test_workspace import plan\nplan("crates/a/src/x.rs")\n"""crates/a/src/quoted.rs and more"""\n',
         "t/test_c.py": 'plan("crates/a/src/made_up.rs")\n'}


class Placed(unittest.TestCase):
    def why(self, *paths: str) -> str | None:
        return gate_scripts.why(list(paths), TESTS)

    def test_the_tooling_runs_them(self):
        for path in (".github/scripts/coder.py", ".githooks/pre-push", "Makefile", "tools/lint/src/main.rs", "docs/linting.md",
                     ".claude/skills/x/SKILL.md", ".github/workflows/board.yml"):
            self.assertEqual(self.why("crates/a/src/z.rs", path), path)

    def test_a_file_or_a_folder_a_test_says_it_reads_runs_them(self):
        self.assertIn("t/test_a.py reads", self.why("Cargo.toml"))
        self.assertIn("t/test_a.py reads", self.why("engine/icon/rusty-16.png"))
        self.assertIsNone(self.why("engine/iconic.png"))

    def test_a_source_named_by_a_test_of_today_runs_them_and_one_of_a_made_up_tree_does_not(self):
        self.assertIn("t/test_b.py names", self.why("crates/a/src/x.rs"))
        self.assertIsNone(self.why("crates/a/src/quoted.rs", "crates/a/src/made_up.rs"))

    def test_an_engine_diff_runs_none(self):
        self.assertIsNone(self.why("crates/a/src/y.rs", "docs/api/Camera.md", "README.md"))


class Today(unittest.TestCase):
    """The plan over this repository's own tests."""

    def names(self, *paths: str) -> list[str]:
        return [name for name, _ in gate_run.steps(plan(*paths), RECIPES)]

    def test_an_engine_change_plans_no_scripts_and_each_thing_they_read_does(self):
        self.assertNotIn("scripts", self.names("crates/physics/src/shape/build.rs", "docs/api/Physics.md"))
        for path in (".github/scripts/coder.py", ".claude/hooks/ready-gate.sh", "engine/icon/rusty-16.png",
                     "crates/core/src/storage.rs", "coverage-baseline.txt"):
            with self.subTest(path=path):
                self.assertIn("scripts", gate_plan.Plan(scripts=plan(path).scripts) and self.names(path))
        self.assertIn("scripts", self.names("Makefile"))

    def test_every_path_a_test_says_it_reads_exists(self):
        for path, file in gate_scripts.declared(gate_scripts.load()).items():
            if "gate_plan/test_scripts.py" not in file:
                self.assertTrue((gate_scripts.ROOT / path).exists(), f"{file} reads `{path}`, which does not exist")

    def test_every_sweep_is_a_function_of_today(self):
        for name, function in gate_scripts.SWEEPS:
            [file] = (gate_scripts.ROOT / ".github/scripts").rglob(name)
            self.assertTrue(function == "<module>" or f"def {function}(" in file.read_text(), (name, function))

    def test_the_tooling_is_what_exists(self):
        for path in TOOLING:
            self.assertTrue((gate_scripts.ROOT / path).exists(), path)


if __name__ == "__main__":
    unittest.main()
