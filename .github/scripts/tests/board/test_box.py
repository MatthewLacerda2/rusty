#!/usr/bin/env python3
"""#2703: one open `Decisions for the operator [date]` issue at most."""

from __future__ import annotations

import unittest

from tests.board.test_board import NOW, Issue, board


def check(*titles: str) -> str:
    issues = [Issue(n, t, {"human", "infrastructure"}, "Human: questions") for n, t in enumerate(titles, 10)]
    return "\n".join(board.issue_findings(issues, [], [], NOW, 24))


class DecisionBoxes(unittest.TestCase):
    def test_flags_two_open_boxes(self):
        self.assertIn("two decision boxes open: #10, #11: move the newer one's comments into the older and close it",
                      check("Decisions for the operator [2026-12-03]", "Decisions for the operator [2026-12-10]"))

    def test_passes_one_box_or_none(self):
        self.assertEqual(check("Decisions for the operator [2026-12-10]", "Other issue"), "")
        self.assertEqual(check("Other issue"), "")


if __name__ == "__main__":
    unittest.main()
