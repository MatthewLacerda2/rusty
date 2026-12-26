"""`make gates` says on a bug's branch that no test can be run, and only there."""

from __future__ import annotations

import unittest

import fix_proof
from fixproof import early
from tests.fix_proof.fixtures import _git
from tests.fix_proof.rust_repo import FIXED, PROVES, repo

SRC = "crates/a/src/"


def said(head: dict[str, str], branch: str = "3-add", labels: tuple[str, ...] = ("bug",)) -> str | None:
    keep, root, base, _ = repo({}, head)
    with keep:
        _git(root, "update-ref", "refs/remotes/origin/main", base)
        _git(root, "checkout", "-q", "-b", branch)
        return early.word(fix_proof.git, root, lambda n: list(labels))


class Early(unittest.TestCase):
    def test_a_fix_with_no_test_is_said(self):
        self.assertIn("#3 is a bug and no committed test of this branch can be run", said({}))

    def test_an_inline_test_names_its_file(self):
        head = {SRC + "calc.rs": f"{FIXED}\n#[cfg(test)]\nmod tests {{\n{PROVES}}}\n"}
        self.assertIn(f"tests changed inside {SRC}calc.rs", said(head))

    def test_a_test_that_can_run_says_nothing(self):
        head = {SRC + "lib.rs": "pub mod calc;\n#[cfg(test)]\nmod cases;\n", SRC + "cases.rs": PROVES}
        self.assertIsNone(said(head))

    def test_no_bug_or_no_issue_branch_says_nothing(self):
        self.assertIsNone(said({}, labels=("feature",)))
        self.assertIsNone(said({}, branch="add"))


if __name__ == "__main__":
    unittest.main()
