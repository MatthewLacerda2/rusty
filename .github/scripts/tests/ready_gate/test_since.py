"""What the commits after a full run ask again (#3335): only the branch's own."""

from __future__ import annotations

import unittest

from .repo import Branch


class SmallCommits(Branch):
    def test_no_commit_asks_nothing(self):
        self.assertEqual(self.asked(), [])

    def test_markdown_no_code_reads_asks_quick_gates_alone(self):
        self.commit("README.md", "words")
        self.assertEqual(self.asked(), ["quick-gates"])

    def test_the_api_docs_ask_the_tests_that_read_them(self):
        self.commit("docs/api/Debug.md", "words")
        asked = self.asked()
        self.assertIn("test-default1", asked)
        self.assertNotIn("clippy", asked)
        self.assertNotIn("deny", asked)

    def test_one_crates_rust_asks_that_crates_plan(self):
        self.commit("crates/time/src/lib.rs", "more")
        asked = self.asked()
        self.assertEqual(asked[:4], ["quick-gates", "clippy", "doc", "test-default1"])
        self.assertNotIn("deny", asked)

    def test_the_plans_own_code_voids_everything(self):
        self.commit(".github/scripts/gate_plan.py", "new rule")
        self.assertIsNone(self.asked())

    def test_a_commit_that_is_no_ancestor_voids_everything(self):
        self.git("commit", "-q", "--amend", "-m", "rewritten")
        self.assertIsNone(self.asked())


class MergesOfMain(Branch):
    def merge(self, ref: str = "origin/main") -> None:
        self.git("merge", "-q", "--no-edit", ref)

    def test_a_clean_merge_of_main_asks_nothing(self):
        self.merge()
        self.assertEqual(self.asked(), [])

    def test_what_main_brought_is_not_counted_with_a_commit_after_it(self):
        self.merge()
        self.commit("README.md", "words")
        self.assertEqual(self.asked(), ["quick-gates"])

    def test_an_edit_made_in_the_merge_is_the_branchs_own(self):
        self.git("merge", "-q", "--no-commit", "origin/main")
        (self.root / "crates/physics/src/lib.rs").write_text("edited in the merge")
        self.git("commit", "-q", "-am", "merge, edited")
        self.assertIn("clippy", self.asked())

    def test_a_merge_of_a_branch_not_in_main_is_the_branchs_own(self):
        self.git("checkout", "-q", "-b", "other", "main~1")
        self.commit("crates/time/src/lib.rs", "a sibling")
        self.git("checkout", "-q", "feature")
        self.merge("other")
        self.assertIn("clippy", self.asked())


if __name__ == "__main__":
    unittest.main()
