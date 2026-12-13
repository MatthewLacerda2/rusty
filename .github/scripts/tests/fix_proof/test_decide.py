"""Whether a pull request owes a fix proof."""

from __future__ import annotations

import unittest

from fixproof import decide

LABELS = {3: ["bug"], 4: ["infrastructure"]}


def d(body: str, labels=LABELS.get) -> decide.Decision:
    return decide.decide({"number": 7, "body": body}, labels)


class Decide(unittest.TestCase):
    def test_closing_a_bug_owes_a_proof(self):
        self.assertTrue(d("Closes #3\n").prove)
        self.assertTrue(d("Closes #4\nCloses #3\n").prove)

    def test_closing_no_bug_or_nothing_owes_none(self):
        self.assertFalse(d("Closes #4\n").prove)
        self.assertFalse(d("Refs #3\n").prove)

    def test_an_unread_issue_fails_toward_proving(self):
        self.assertTrue(d("Closes #9\n", lambda n: None).prove)

    def test_the_exception_needs_a_reason_on_its_own_line(self):
        self.assertFalse(d("Closes #3\nFix proof: none: GPU only\n").prove)
        self.assertTrue(d("Closes #3\nFix proof: none:\n").prove)
        self.assertTrue(d("Closes #3\nSee `Fix proof: none: x` in the docs\n").prove)


if __name__ == "__main__":
    unittest.main()
