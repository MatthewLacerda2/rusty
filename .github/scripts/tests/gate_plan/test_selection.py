"""Which gates a round's paths select, and which paths fall back to `every gate."""

from __future__ import annotations

import unittest

import gate_plan
import gate_run

from .fixtures import RECIPES, plan, steps

QUICK = [("quick-gates", [["make", "--no-print-directory", "quick-gates"]])]
TOOLING = [*QUICK, ("scripts", [["make", "--no-print-directory", "scripts"]])]
GATES = gate_run.full(RECIPES)


class Selection(unittest.TestCase):
    def test_a_changed_file_runs_its_crates_tests(self):
        p = plan("crates/physics/src/shape/build.rs")
        self.assertIsNone(p.fallback)
        self.assertEqual(p.crates, ["rusty-physics"])
        self.assertTrue(p.clippy and p.doc and p.code)

    def test_a_leaf_crate_change_skips_the_root_tests(self):
        p = plan("crates/time/src/lib.rs", "crates/time/src/clock.rs")
        self.assertEqual(p.crates, ["rusty-time"])

    def test_the_roots_library_runs_the_smoke_set(self):
        self.assertIn("the crate's root", plan("src/lib.rs").smoke)

    def test_a_docs_only_diff_runs_quick_gates_alone(self):
        p = plan("docs/ui.md", "crates/render/src/CLAUDE.md", "README.md")
        self.assertEqual(gate_run.steps(p, RECIPES), QUICK)
        self.assertFalse(p.code)

    def test_tooling_outside_rust_runs_quick_gates_and_its_own_tests(self):
        self.assertEqual(steps(".github/scripts/coder.py", ".claude/skills/x/SKILL.md"), TOOLING)
        p = plan(".cargo/mutants.toml")
        self.assertEqual((p.fallback, p.crates, p.clippy), (None, [], False))

    def test_the_root_gitignore_runs_quick_gates_alone(self):
        self.assertIsNone(plan(".gitignore").fallback)
        self.assertEqual(steps(".gitignore"), QUICK)

    def test_a_rust_file_beside_the_gitignore_keeps_its_steps(self):
        self.assertEqual(steps(".gitignore", "crates/time/src/clock.rs"), steps("crates/time/src/clock.rs"))

    def test_a_tools_lint_change_runs_its_clippy_not_the_workspaces(self):
        p = plan("tools/lint/src/main.rs")
        self.assertTrue(p.lint_clippy)
        self.assertEqual((p.clippy, p.crates, p.doc), (False, [], False))
        names = [name for name, _ in steps("tools/lint/src/main.rs")]
        self.assertEqual(names, ["quick-gates", "scripts", "clippy"])
        self.assertEqual(steps("tools/lint/src/main.rs")[2][1], [RECIPES.lint_clippy])

    def test_a_workspace_change_beside_tools_lint_runs_make_clippy_once(self):
        names = [name for name, _ in steps("tools/lint/src/main.rs", "crates/time/src/clock.rs")]
        self.assertEqual(names.count("clippy"), 1)
        self.assertEqual(dict(steps("tools/lint/src/main.rs", "crates/time/src/clock.rs"))["clippy"][0][-1], "clippy")

    def test_markdown_code_reads_runs_its_readers(self):
        p = plan("crates/core/src/project/game_claude.md")
        self.assertEqual((p.fallback, p.crates, p.clippy, p.code), (None, ["rusty-core"], False, True))

    def test_fuzz_and_deny_follow_what_they_read(self):
        self.assertTrue(plan("crates/core/src/lib.rs").fuzz)
        self.assertFalse(plan("crates/time/src/clock.rs").fuzz)
        p = plan("deny.toml")
        self.assertTrue(p.deny and not p.clippy)


class Fallback(unittest.TestCase):
    def test_unplaceable_changes_run_everything(self):
        for path in ("Makefile", ".github/workflows/ci.yml", "Cargo.lock", "Cargo.toml",
                     "crates/core/Cargo.toml", "build.rs", "crates/core/build.rs",
                     ".config/nextest.toml", "rust-toolchain.toml",
                     ".cargo/config.toml", "engine/new/a.bin", "games/notes.txt"):
            with self.subTest(path=path):
                p = plan("crates/time/src/clock.rs", path)
                self.assertIn(path, p.fallback)
                self.assertEqual(gate_run.steps(p, RECIPES), GATES)
                self.assertIn("every gate", gate_run.summary(p, "abc"))

    def test_a_fixture_falls_back_wherever_it_lives(self):
        for path in ("tests/fixtures/scene.json", "crates/physics/tests/fixtures/box.gltf",
                     "crates/core/src/fixtures/a.ron", "fixtures/x.bin"):
            with self.subTest(path=path):
                self.assertIn("fixtures are read by tests", plan(path).fallback)

    def test_a_module_named_build_is_not_a_build_script(self):
        self.assertIsNone(plan("crates/physics/src/build.rs").fallback)


if __name__ == "__main__":
    unittest.main()
