"""`gate_plan`: a `Makefile` change that moves only text plans quick-gates, not the suite."""

from __future__ import annotations

import unittest

import gate_plan
import gate_run

from .fixtures import CI, MEMBERS, RECIPES

HELP = "help: ## List the verbs\n\t@grep -E '^[a-z-]+:.*## ' $(MAKEFILE)\n"
GATES = "gates: stamp ## Everything CI blocks on\n\t@echo gates\n"


def text_only(old: str | None, new: str | None) -> bool:
    return gate_plan.makefile_text_only(old, new)


def plan_with_makefile(*paths: str) -> gate_plan.Plan:
    return gate_plan.plan(list(paths), MEMBERS, CI, makefile_text=True)


class TextOnly(unittest.TestCase):
    def test_help_text_alone_is_text(self):
        self.assertTrue(text_only(HELP + GATES, HELP.replace("List the verbs", "List them") + GATES))
        self.assertTrue(text_only(GATES, GATES.replace("Everything CI blocks on", "All of it")))

    def test_a_comment_alone_is_text(self):
        self.assertTrue(text_only(HELP, "# a new note\n" + HELP))
        self.assertTrue(text_only("# old\n" + HELP, HELP))

    def test_a_recipe_line_is_not_text(self):
        self.assertFalse(text_only(HELP, HELP.replace("$(MAKEFILE)", "$(OTHER)")))
        self.assertFalse(text_only(GATES, GATES.replace("@echo gates", "@echo other")))

    def test_a_variable_is_not_text(self):
        self.assertFalse(text_only("FOO := a\n", "FOO := b\n"))
        self.assertFalse(text_only("FOO := a ## note\n", "FOO := a ## other\n"))

    def test_a_prerequisite_added_on_a_help_line_is_not_text(self):
        self.assertFalse(text_only(GATES, "gates: stamp extra ## Everything CI blocks on\n\t@echo gates\n"))

    def test_a_tab_indented_hash_line_in_a_recipe_is_not_a_comment(self):
        self.assertFalse(text_only(HELP, HELP + "\t# a shell note\n"))
        self.assertFalse(text_only(HELP + "\t# a shell note\n", HELP))

    def test_a_comment_continuing_a_backslash_line_is_not_a_comment(self):
        self.assertFalse(text_only("FOO := a \\\n# one\n", "FOO := a \\\n# two\n"))
        self.assertFalse(text_only("FOO := a \\\n# one\n", "FOO := a \\\n"))

    def test_a_comment_gaining_a_trailing_backslash_is_not_text(self):
        # make reads the comment onto the next line, so the variable below is no longer set
        self.assertFalse(text_only("# note\nFOO := a\n", "# note \\\nFOO := a\n"))

    def test_a_comment_losing_a_trailing_backslash_is_not_text(self):
        self.assertFalse(text_only("# note \\\nFOO := a\n", "# note\nFOO := a\n"))

    def test_a_comment_above_a_target_gaining_a_backslash_is_not_text(self):
        self.assertFalse(text_only(GATES, "# note \\\n" + GATES))

    def test_a_chain_of_continued_comments_is_kept_whole(self):
        self.assertFalse(text_only("FOO := a\n", "# a \\\n# b\nFOO := a\n"))

    def test_a_define_body_is_not_a_comment(self):
        self.assertFalse(text_only("define X\n# a\nendef\n", "define X\n# b\nendef\n"))

    def test_a_target_added_is_not_text(self):
        self.assertFalse(text_only(HELP, HELP + "extra:\n\t@true\n"))

    def test_an_unreadable_version_plans_everything(self):
        self.assertFalse(text_only(None, HELP))
        self.assertFalse(text_only(HELP, None))


class Plans(unittest.TestCase):
    def test_help_text_alone_plans_quick_gates_and_the_mirror_alone(self):
        p = plan_with_makefile("Makefile")
        self.assertIsNone(p.fallback)
        self.assertEqual(gate_run.steps(p, RECIPES),
                         [(name, [["make", "--no-print-directory", name]]) for name in ("quick-gates", "scripts")])

    def test_help_text_plus_a_rust_file_plans_that_files_gates_too(self):
        with_makefile = gate_run.steps(plan_with_makefile("Makefile", "crates/time/src/clock.rs"), RECIPES)
        rust_only = gate_run.steps(gate_plan.plan(["crates/time/src/clock.rs"], MEMBERS, CI), RECIPES)
        self.assertEqual(with_makefile, rust_only)

    def test_a_plain_comment_edit_plans_quick_gates_and_the_mirror_alone(self):
        p = plan_with_makefile("Makefile")
        self.assertIsNone(p.fallback)
        self.assertEqual(gate_run.steps(p, RECIPES),
                         [(name, [["make", "--no-print-directory", name]]) for name in ("quick-gates", "scripts")])

    def test_a_comment_gaining_a_backslash_plans_everything(self):
        self.assertIsNotNone(gate_plan.plan(["Makefile"], MEMBERS, CI,
                                              makefile_text=text_only("# note\nFOO := a\n", "# note \\\nFOO := a\n")).fallback)

    def test_without_the_text_flag_a_makefile_still_falls_back(self):
        self.assertIn("Makefile", gate_plan.plan(["Makefile"], MEMBERS, CI).fallback)


if __name__ == "__main__":
    unittest.main()
