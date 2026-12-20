#!/usr/bin/env python3
"""#2666, #2702: an open `human` issue says why it is held, in a `Human:` line that is
the first line of its body; comments are not read."""

from __future__ import annotations

import contextlib
import io
import json
import subprocess
import unittest

from tests.board.test_board import NOW, Issue, board

FLAG = "no human reason: #7 t: ask the operator why it is held and put `Human: <his reason>` as the first line of the body"
MOVE = "no human reason: #7 t: move the `Human:` line to the first line of the body"


def check(body: str, labels=("human", "infrastructure")) -> str:
    issue = Issue(7, "t", set(labels), body)
    return "\n".join(board.issue_findings([issue], [], [], NOW, 24))


class HumanReason(unittest.TestCase):
    def test_flags_a_human_issue_without_the_line(self):
        self.assertIn(FLAG, check("Needs a real window."))
        self.assertIn(FLAG, check(""))

    def test_flags_an_empty_reason(self):
        self.assertIn(FLAG, check("Human:   \n\nwhy"))

    def test_flags_a_line_below_the_first(self):
        self.assertIn(MOVE, check("A paragraph.\n\nHuman: needs a real window"))
        self.assertIn(MOVE, check("# Heading\nHuman: x"))

    def test_passes_the_first_line(self):
        self.assertEqual(check("Human: needs a real window\n\nWhy"), "")
        self.assertEqual(check("\n \nHuman: after blank lines"), "")
        self.assertEqual(check("**Human:** parked behind the batch"), "")
        self.assertEqual(check("> - `Human:` x\n"), "")

    def test_ignores_a_line_in_a_fenced_block(self):
        self.assertIn(FLAG, check("```\nHuman: an example\n```"))

    def test_only_human_issues_are_checked(self):
        self.assertEqual(check("", labels=("infrastructure",)), "")


class Gather(unittest.TestCase):
    def test_reads_no_comments(self):
        asked = []
        answers = {
            "repos/o/r/branches": [{"name": "main"}],
            "repos/o/r/issues?state=open": [
                {"number": 3, "title": "t3", "labels": [{"name": "human"}, {"name": "feature"}],
                 "assignees": [], "body": "Human: speakers"},
                {"number": 5, "title": "t5", "labels": [{"name": "feature"}], "assignees": []}],
            "repos/o/r/pulls?state=open": [],
            "repos/o/r/labels": [],
        }

        def gh(argv, **_):
            path = argv[2].split("&per_page=")[0].split("?per_page=")[0]
            asked.append(path)
            return subprocess.CompletedProcess(argv, 0, json.dumps(answers[path]), "")
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(board.main([], board.Gh(gh), repo="o/r", now=NOW, claude_md="\n### Labels\n"), 0)
        self.assertFalse([p for p in asked if p.endswith("/comments")])


if __name__ == "__main__":
    unittest.main()
