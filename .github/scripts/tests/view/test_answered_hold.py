"""#2800: an answered `hold` (the PR's own commits after it, under two rounds) is said when no shepherd takes it.

Must say, under `--no-shepherd`, the "past its `hold` verdict" line on the ready flip and on the poll;
must say that line, with the shepherd on or off, when the hold's record owes a `Needs:`, and start no
shepherd on it; must start a shepherd, and say nothing, with the shepherd on and nothing owed.
"""

from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

from merging.view import quiet
from tests.view.test_quiet import Effects, ready, said_by
from tests.view.test_shepherd_polls import Case, Ready

OWED = ("a desktop look",)


class Answered(Ready):
    """A ready pull request whose newest record is a `hold`, with commits of its own after it."""

    def __init__(self, on: bool, owed=()):
        super().__init__(on)
        self.pull = ready(verdict="hold", current=False, owed=owed)

    def read(self, number: int):
        pull, _ = super().read(number)
        return pull, [said_by("hold")]


class AnsweredHold(Case):
    def said(self, github: Ready, flip: bool) -> list[str]:
        self.effects = Effects(Path(tempfile.mkdtemp(dir=self.dir.name)) / quiet.STATE)  # nothing kept from a subtest
        self.effects.pull, self.effects.notes = github.read(7)  # what the flip's own read sees
        stream = self.stream(github)
        if flip:
            stream.line("queue: watch: #7 turned ready.")
        else:
            stream.poll()
        return self.effects.said

    def test_no_shepherd_says_the_past_hold_line(self):
        for flip in (True, False):
            with self.subTest(flip=flip):
                said = self.said(Answered(on=False), flip)
                self.assertEqual(len(said), 1, said)
                self.assertIn("past its `hold` verdict", said[0])

    def test_an_owed_answered_hold_is_said_with_the_shepherd_on_or_off(self):
        for on in (True, False):
            for flip in (True, False):
                with self.subTest(on=on, flip=flip):
                    github = Answered(on=on, owed=OWED)
                    said = self.said(github, flip)
                    self.assertEqual(github.started, [])
                    self.assertEqual(len(said), 1, said)
                    self.assertIn("past its `hold` verdict", said[0])

    def test_with_the_shepherd_on_and_nothing_owed_it_starts_and_says_nothing(self):
        github = Answered(on=True)
        self.assertEqual((self.said(github, flip=True), github.started), ([], [7]))


if __name__ == "__main__":
    unittest.main()
