"""#2716: `make rebriefs --since` reads briefs by the size of the merged pull request."""

from __future__ import annotations

import contextlib
import io
import unittest
from unittest import mock

from dispatch import sizes
from tests import load

cli = load("rebriefs.py")
REPO = "https://api.github.com/repos/o/r/issues/"


def brief(issue: int, when: str, extra: str = "") -> dict:
    return {"issue_url": f"{REPO}{issue}", "created_at": when, "body": f"Brief\n{extra}", "author_association": "OWNER"}


def pull(number: int, branch: str, merged: str | None, updated: str | None = None) -> dict:
    return {"number": number, "head": {"ref": branch}, "merged_at": merged, "updated_at": updated or merged}


BIG = pull(70, "7-lightmaps", "2026-11-02T10:00:00Z")
SMALL = pull(80, "8-a-fix", "2026-11-03T10:00:00Z")
UNBRIEFED = pull(90, "9-docs", "2026-11-03T11:00:00Z")
SLUGGED = pull(91, "document-the-queue", "2026-11-03T12:00:00Z")
CLOSED = pull(92, "7-abandoned", None, "2026-11-03T13:00:00Z")
EARLIER = pull(60, "7-first-try", "2026-10-20T10:00:00Z")
SECOND = pull(71, "7-the-docs", "2026-11-02T12:00:00Z")
LINES = {70: (2300, 101), 71: (90, 9), 80: (40, 2), 90: (5000, 0), 91: (10, 0)}
COMMENTS = [brief(7, "2026-10-28T10:00:00Z"), brief(7, "2026-11-01T10:00:00Z", "Round: review"),
            brief(7, "2026-11-01T18:00:00Z", "Round: review"), brief(8, "2026-11-03T09:00:00Z")]


def github(pulls: list[dict] | None, comments: list[dict] | None = None, lost: int = 0):
    """A `gh api` answering the comments, the closed pull requests and each one's size."""
    def gh(path: str):
        if "issues/comments" in path:
            return (comments or []) if "page=1" in path else []
        if "pulls?" in path:
            return pulls if "page=1" in path or pulls is None else []
        number = int(path.rsplit("/", 1)[1])
        added, removed = LINES[number]
        return None if number == lost else {"additions": added, "deletions": removed}
    return gh


class Rows(unittest.TestCase):
    def test_a_pull_request_is_its_branchs_issue_with_all_its_briefs(self):
        merged = sizes.merged_since(github([CLOSED, SLUGGED, UNBRIEFED, SMALL, BIG, EARLIER]), "o/r", "2026-11-01T00:00:00Z")
        self.assertEqual([p["number"] for p in merged], [91, 90, 80, 70])  # not the unmerged, not the earlier
        rows = sizes.landed(github([]), "o/r", merged, {7: 3, 8: 1})
        self.assertEqual(rows, [sizes.Landed(8, (80,), 42, 1), sizes.Landed(7, (70,), 2401, 3)])

    def test_an_issue_merged_in_two_pull_requests_is_one_row_with_their_lines_added(self):
        rows = sizes.landed(github([]), "o/r", [SECOND, BIG], {7: 3})
        self.assertEqual(rows, [sizes.Landed(7, (70, 71), 2500, 3)])
        self.assertIn("#7 (PR #70, #71, 2500 lines, 3 briefs)", sizes.report(rows))

    def test_paging_stops_at_the_page_that_ends_before_the_window(self):
        asked: list[str] = []
        page = [BIG] * (sizes.PER_PAGE - 1) + [EARLIER]

        def gh(path: str):
            asked.append(path)
            return page

        self.assertEqual(len(sizes.merged_since(gh, "o/r", "2026-11-01T00:00:00Z")), sizes.PER_PAGE - 1)
        self.assertEqual(len(asked), 1)

    def test_a_page_or_a_size_that_does_not_come_is_none(self):
        self.assertIsNone(sizes.merged_since(github(None), "o/r", "2026-11-01T00:00:00Z"))
        self.assertIsNone(sizes.landed(github([], lost=70), "o/r", [BIG], {7: 3}))


class Report(unittest.TestCase):
    def test_the_bound_itself_is_inside_its_bucket(self):
        self.assertEqual([sizes.bucket(n) for n in (0, 500, 501, 2000, 2001)],
                         ["up to 500", "up to 500", "501-1000", "1001-2000", "over 2000"])

    def test_names_the_issue_over_the_line_and_not_the_one_under_it(self):
        text = sizes.report([sizes.Landed(8, (80,), 42, 1), sizes.Landed(7, (70,), 2401, 3), sizes.Landed(5, (50,), 2000, 4)])
        self.assertIn("3 issues:", text)
        self.assertIn("up to 500  1, 1.00 briefs each", text)
        self.assertIn("501-1000   0\n", text)
        self.assertIn("1001-2000  1, 4.00 briefs each", text)
        self.assertIn("over 2000  1, 3.00 briefs each", text)
        self.assertTrue(text.endswith("candidate for staging (issue-batch): #7 (PR #70, 2401 lines, 3 briefs)"))

    def test_nothing_over_the_line_names_nobody_and_nothing_merged_says_so(self):
        self.assertNotIn("candidate", sizes.report([sizes.Landed(8, (80,), 42, 1)]))
        self.assertIn("no briefed issue's pull request merged", sizes.report([]))


class CommandLine(unittest.TestCase):
    def run_cli(self, argv: list[str], gh) -> tuple[int, str]:
        out = io.StringIO()
        with mock.patch.object(cli.ghrest, "slug", return_value="o/r"), \
                contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
            return cli.main(argv, gh=gh), out.getvalue()

    def test_since_adds_the_sizes_and_all_time_never_asks_for_them(self):
        code, out = self.run_cli(["--since", "2026-11-01"], github([UNBRIEFED, SMALL, BIG], COMMENTS))
        self.assertEqual(code, 0)
        self.assertIn("briefs since 2026-11-01: 3 on 2 issues", out)
        self.assertIn("over 2000  1, 3.00 briefs each", out)  # all three of #7's briefs, one before the window
        self.assertIn("#7 (PR #70, 2401 lines, 3 briefs)", out)
        self.assertNotIn("#9", out)  # never briefed: it cost no coder session
        code, out = self.run_cli([], github(None, COMMENTS))
        self.assertEqual((code, "by size" in out), (0, False))

    def test_pull_requests_that_cannot_be_read_exit_2_after_the_briefs(self):
        code, out = self.run_cli(["--since", "2026-11-01"], github(None, COMMENTS))
        self.assertEqual(code, 2)
        self.assertIn("briefs since 2026-11-01", out)
