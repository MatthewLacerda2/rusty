"""A helper the fix adds or edits does not keep the fix's test from running (#3121)."""

from __future__ import annotations

import unittest

import fix_proof
from fixproof import runs, tree
from tests.fix_proof.rust_repo import LIB, NOTHING, PROVES, proved, repo

SRC = "crates/a/src/"
GATED = LIB + "#[cfg(test)]\nmod cases;\n#[cfg(test)]\nmod help;\n"
NEEDS_FIX = "fn h() {\n    fixed_only();\n}\n"
OLD = {SRC + "lib.rs": LIB + "#[cfg(test)]\nmod help;\n", SRC + "help.rs": "fn h() {}\n"}


class Helper(unittest.TestCase):
    def proves(self, base: dict[str, str], head: dict[str, str], test: str = "cases::adds"):
        status, out = proved(base, head)
        self.assertEqual(status, 0, out)
        self.assertIn(f"fails on the merge base: {test}", out)
        self.assertIn("taken back out", out)

    def test_beside_a_new_one_the_test_runs_and_proves(self):
        self.proves({}, {SRC + "lib.rs": GATED, SRC + "cases.rs": PROVES, SRC + "help.rs": NEEDS_FIX})

    def test_beside_an_edited_one_the_test_runs_and_proves(self):
        self.proves(OLD, {SRC + "lib.rs": GATED, SRC + "cases.rs": PROVES, SRC + "help.rs": NEEDS_FIX})

    def test_an_edited_one_beside_a_test_that_passes_is_refused(self):
        status, out = proved(OLD, {SRC + "lib.rs": GATED, SRC + "cases.rs": NOTHING, SRC + "help.rs": NEEDS_FIX})
        self.assertEqual(status, 1, out)
        self.assertIn("pass without the fix", out)


class TakenBack(unittest.TestCase):
    """What is left where a helper was."""

    def left(self, base: dict[str, str]) -> str:
        head = {SRC + "help.rs": "mod cases;\n" + NEEDS_FIX, SRC + "help/cases.rs": PROVES}
        keep, root, at_base, at_head = repo(base, head)
        with keep:
            tree.take_back(fix_proof.git, root, at_base, at_head, SRC + "help.rs", [SRC + "help/cases.rs"])
            return (root / SRC / "help.rs").read_text()

    def test_an_edited_one_keeps_the_mod_line_of_a_test_it_declares(self):
        self.assertEqual(self.left(OLD), "fn h() {}\n\nmod cases;\n")

    def test_a_new_one_is_left_with_that_line_alone(self):
        self.assertEqual(self.left({}), "\nmod cases;\n")


class Errors(unittest.TestCase):
    def test_a_warning_points_at_no_error(self):
        out = "warning: unused\n  --> a/x.rs:1:1\n\nerror[E0425]: gone\n  --> a/y.rs:2:2\n"
        self.assertEqual(runs.errors_at(out), {"a/y.rs"})


if __name__ == "__main__":
    unittest.main()
