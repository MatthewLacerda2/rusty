#!/usr/bin/env python3
"""The label check: a GitHub description that differs from CLAUDE.md's table is named, and so is
a table label GitHub lacks. The table is the source. A failed labels read is one line."""

from __future__ import annotations

import contextlib
import io
import json
import subprocess
import unittest

from tests.board.test_board import NOW, board

MD = """
### Labels
| Label | Description | Means |
|---|---|---|
| **bug** | *Something isn't working.* | broken behaviour |
| **planning** | *Approach still being discussed. Do not start.* | an issue |
| **haiku** | *Follows what the code already shows.* | its coder |

## Next
| **ignored** | *not a label row* | x |
"""


class Table(unittest.TestCase):
    def test_reads_the_italic_descriptions_of_the_labels_section_only(self):
        self.assertEqual(board.table_labels(MD), {
            "bug": "Something isn't working.",
            "planning": "Approach still being discussed. Do not start.",
            "haiku": "Follows what the code already shows.",
        })

    def test_reads_the_real_claude_md(self):
        table = board.table_labels(board.CLAUDE_MD.read_text())
        self.assertIn("planning", table)
        self.assertNotIn("queue", table)  # GitHub-only labels are not findings

    def test_a_missing_labels_section_is_a_stop(self):
        with self.assertRaises(SystemExit) as stop, contextlib.redirect_stderr(io.StringIO()):
            board.table_labels("# no table here\n")
        self.assertEqual(stop.exception.code, 2)


class Findings(unittest.TestCase):
    table = {"bug": "Something isn't working.", "planning": "Approach still being discussed."}

    def test_names_a_description_that_differs_with_both_texts(self):
        out = board.label_findings(self.table, [
            {"name": "planning", "description": "Not decided, or approach not settled. Do not start."},
            {"name": "bug", "description": "Something isn't working."}])
        self.assertEqual(len(out), 1)
        self.assertIn("`planning` reads \"Not decided, or approach not settled. Do not start.\"", out[0])
        self.assertIn("CLAUDE.md's table says \"Approach still being discussed.\"", out[0])
        self.assertIn('gh label edit planning --description "Approach still being discussed."', out[0])

    def test_names_a_table_label_github_lacks(self):
        out = board.label_findings(self.table, [{"name": "bug", "description": "Something isn't working."}])
        self.assertEqual(len(out), 1)
        self.assertIn("`planning` is in CLAUDE.md's table, not on GitHub", out[0])

    def test_equal_and_github_only_labels_say_nothing(self):
        self.assertEqual(board.label_findings(self.table, [
            {"name": "bug", "description": "Something isn't working."},
            {"name": "planning", "description": "Approach still being discussed."},
            {"name": "queue", "description": "Go-ahead"}]), [])

    def test_a_failed_read_is_one_line_not_one_per_label(self):
        out = board.label_findings(self.table, None)
        self.assertEqual(len(out), 1)
        self.assertIn("could not be read", out[0])


class Read(unittest.TestCase):
    def test_a_failed_labels_read_is_none_and_said_on_stderr(self):
        def gh(argv, **_):
            return subprocess.CompletedProcess(argv, 1, "", "HTTP 500")
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            self.assertIsNone(board.read_labels(board.Gh(gh), "o/r"))
        self.assertIn("HTTP 500", err.getvalue())

    def test_a_good_read_is_the_label_list(self):
        def gh(argv, **_):
            return subprocess.CompletedProcess(argv, 0, json.dumps([{"name": "bug", "description": "x"}]), "")
        self.assertEqual(board.read_labels(board.Gh(gh), "o/r"), [{"name": "bug", "description": "x"}])

    def test_main_says_a_failed_read_once_and_keeps_going(self):
        def gh(argv, **_):
            path = argv[2].split("?")[0]
            if path == "repos/o/r/labels":
                return subprocess.CompletedProcess(argv, 1, "", "HTTP 500")
            answer = {"repos/o/r/branches": [], "repos/o/r/issues?state=open": [],
                      "repos/o/r/pulls?state=open": []}.get(argv[2].split("&per_page=")[0], [])
            return subprocess.CompletedProcess(argv, 0, json.dumps(answer), "")
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = board.main([], board.Gh(gh), repo="o/r", now=NOW, claude_md=MD)
        self.assertEqual(code, 1)
        self.assertEqual(out.getvalue().count("labels: GitHub's labels could not be read"), 1)
        self.assertNotIn("label description:", out.getvalue())
        self.assertNotIn("label missing:", out.getvalue())


if __name__ == "__main__":
    unittest.main()
