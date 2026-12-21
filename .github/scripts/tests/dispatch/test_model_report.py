"""#2826: `make model-report` reads `Launch:` comments, review records' `Findings:` lines and each pull request's outcome.

Must count a Sonnet issue merged in one review, a Sonnet one stopped at the cap and an Opus one per model and kind;
count a record with no `Findings:` line as unclassified, never as zero; mark a kind past 1 in 4 with at least 4 issues only once
30 Sonnet or Haiku issues ran; and be a report, so the script exits 0 and 2 only for GitHub or a bad date.
"""

from __future__ import annotations

import contextlib
import io
import unittest

from dispatch import model, model_report
from tests import load

cli = load("model-report.py")
REPO = "https://api.github.com/repos/o/r/issues/"
ZEROS = "Findings: bug 0, edge 0, tests 0, paperwork 0, scope 0, perf 0"
BUG = "Findings: bug 1, edge 0, tests 0, paperwork 0, scope 0, perf 0"


def note(number: int, body: str, at: str = "2026-12-05T10:00:00Z", who: str = "OWNER") -> dict:
    return {"issue_url": f"{REPO}{number}", "created_at": at, "body": body, "author_association": who}


def launch(number: int, id_: str, at: str = "2026-12-05T09:00:00Z") -> dict:
    return note(number, f"Launch: {id_} (the default)\n\nBrief: x", at)


def issue(number: int, *labels: str) -> dict:
    return {"number": number, "labels": [{"name": name} for name in labels]}


def pull(number: int, issue_: int, body: str = "", merged: bool = False) -> dict:
    return {"number": number, "head": {"ref": f"{issue_}-slug"}, "body": body,
            "merged_at": "2026-12-06T10:00:00Z" if merged else None, "created_at": "2026-12-05T11:00:00Z"}


def review(number: int, findings: str | None, verdict: str = "queue") -> dict:
    return note(number, "\n".join(["Independent review (medium)", "", *([findings] if findings else []),
                                   f"Verdict: {verdict} on abc1234"]))


COMMENTS = [
    launch(1, model.SONNET), review(101, ZEROS),
    launch(2, model.SONNET), review(102, BUG, "round"), review(102, BUG, "round"), review(102, ZEROS, "hold"),
    launch(2, model.SONNET, "2026-12-06T09:00:00Z"),  # a round's launch is not a second issue
    launch(3, model.MODEL), review(103, None), note(103, "Independent review\n\n" + BUG, who="NONE"),
]
ISSUES = [issue(1, "bug"), issue(2, "bug", "infrastructure"), issue(3, "architecture"), {"number": 101, "pull_request": {}}]
PULLS = [pull(101, 1, merged=True), pull(102, 2, "Stopped at the review cap (3 reviews): u"), pull(103, 3, merged=True)]


class Findings(unittest.TestCase):
    def test_a_line_is_read_by_kind(self):
        self.assertEqual(model_report.stage.findings(f"x\n{BUG}\n"), {"bug": 1, "edge": 0, "tests": 0, "paperwork": 0, "scope": 0, "perf": 0})

    def test_a_missing_or_malformed_line_is_none_not_zero(self):
        for body in ("Independent review", "Findings: bug 1", "Findings: bug 0, edge 0, tests 0, paperwork 0, scope 0, perf x"):
            self.assertIsNone(model_report.stage.findings(body))


class Tally(unittest.TestCase):
    def setUp(self):
        self.rows = model_report.tally(COMMENTS, ISSUES, PULLS)

    def test_a_sonnet_issue_merged_in_one_review(self):
        row = self.rows[(model.SONNET, "bug")]
        self.assertEqual((row.issues, row.reviews, row.bug_rounds, row.capped, row.merged), (1, 1, 0, 0, 1))

    def test_a_sonnet_issue_stopped_at_the_cap(self):
        row = self.rows[(model.SONNET, "infrastructure")]
        self.assertEqual((row.issues, row.reviews, row.bug_rounds, row.capped, row.merged), (1, 3, 2, 1, 0))

    def test_the_kind_is_the_highest_priority_label(self):
        self.assertEqual(model_report.kind_of([{"name": "feature"}, {"name": "bug"}]), "bug")
        self.assertEqual(model_report.kind_of([{"name": "agent"}]), model_report.UNLABELLED)
        self.assertIn((model.SONNET, "infrastructure"), self.rows)

    def test_an_opus_issue_counts_an_old_record_apart_and_ignores_a_stranger(self):
        row = self.rows[(model.MODEL, "architecture")]
        self.assertEqual((row.issues, row.reviews, row.unclassified, row.bug_rounds, row.merged), (1, 1, 1, 0, 1))

    def test_flagged_issues_hit_the_cap_or_a_bug_round(self):
        self.assertEqual([self.rows[(model.SONNET, k)].flagged for k in ("bug", "infrastructure")], [0, 1])

    def test_only_issues_first_launched_in_the_window_count(self):
        self.assertEqual(model_report.tally(COMMENTS, ISSUES, PULLS, "2026-12-06"), {})


class Checkpoint(unittest.TestCase):
    def rows(self, issues: int, flagged: int) -> dict:
        return {(model.SONNET, "feature"): model_report.Row(issues=issues, flagged=flagged),
                (model.MODEL, "feature"): model_report.Row(issues=9, flagged=9)}

    def test_nothing_is_marked_before_30_cheap_issues(self):
        rows = self.rows(29, 29)
        self.assertIsNone(model_report.marked(rows))
        self.assertIn("29 of 30", model_report.report(rows))

    def test_a_kind_past_one_in_four_is_marked_and_opus_never(self):
        picked = model_report.marked(self.rows(32, 9))
        self.assertEqual([(m, k) for m, k, _ in picked], [(model.SONNET, "feature")])

    def test_exactly_one_in_four_is_not_past_it(self):
        self.assertEqual(model_report.marked(self.rows(32, 8)), [])
        self.assertIn("no kind past 1 in 4", model_report.report(self.rows(32, 8)))


class Total(unittest.TestCase):
    def table(self, rows: dict) -> list[str]:
        return model_report.report(rows).split("\n")

    def test_a_total_sums_the_kinds_and_pools_the_reviews(self):
        rows = {(model.SONNET, "bug"): model_report.Row(issues=1, reviews=1, bug_rounds=0, merged=1),
                (model.SONNET, "infrastructure"): model_report.Row(issues=3, reviews=6, bug_rounds=2, capped=1, merged=0)}
        total = next(line for line in self.table(rows) if line.startswith(f"{model.SONNET:<18} total"))
        self.assertEqual(total.split()[2:], ["4", "1", "1.75", "2", "1", "0"])

    def test_a_model_with_one_kind_still_prints_its_total(self):
        rows = {(model.HAIKU, "feature"): model_report.Row(issues=2, reviews=2, merged=2)}
        self.assertTrue(any(line.startswith(f"{model.HAIKU:<18} total") for line in self.table(rows)))

    def test_the_checkpoint_marks_stay_on_the_kind_rows(self):
        rows = {(model.SONNET, "bug"): model_report.Row(issues=16, flagged=5),
                (model.SONNET, "feature"): model_report.Row(issues=16, flagged=5)}
        marks = [line for line in self.table(rows) if line.startswith("  MARK")]
        self.assertEqual(marks, [f"  MARK {model.SONNET} {k}: 5 of 16 issues hit the cap or a bug round" for k in ("bug", "feature")])


class Minimum(unittest.TestCase):
    """A kind needs `MINIMUM` issues of its model before it is marked; under it, the report says how many more."""

    def report(self, issues: int, flagged: int) -> str:
        return model_report.report({(model.SONNET, "feature"): model_report.Row(issues=issues, flagged=flagged),
                                    (model.HAIKU, "documentation"): model_report.Row(issues=30)})

    def test_one_of_one_is_unmarked_and_says_three_more_are_needed(self):
        out = self.report(1, 1)
        self.assertNotIn("MARK", out)
        self.assertIn("1 of 1 issues hit the cap or a bug round, under the minimum of 4: needs 3 more issues", out)

    def test_three_of_three_is_unmarked_and_says_one_more_is_needed(self):
        out = self.report(3, 3)
        self.assertNotIn("MARK", out)
        self.assertIn("needs 1 more issue before", out)

    def test_two_of_four_is_marked(self):
        marks = model_report.marked({(model.SONNET, "feature"): model_report.Row(issues=4, flagged=2),
                                     (model.HAIKU, "documentation"): model_report.Row(issues=30)})
        self.assertEqual([(m, k) for m, k, _ in marks], [(model.SONNET, "feature")])

    def test_one_of_four_is_not_marked_and_not_held(self):
        out = self.report(4, 1)
        self.assertNotIn("MARK", out)
        self.assertNotIn("more issue", out)

    def test_zero_of_two_says_nothing(self):
        out = self.report(2, 0)
        self.assertNotIn("MARK", out)
        self.assertNotIn("more issue", out)

    def test_a_total_row_over_the_minimum_prints_no_mark(self):
        rows = {(model.SONNET, "bug"): model_report.Row(issues=3, flagged=1),
                (model.SONNET, "feature"): model_report.Row(issues=3, flagged=1),
                (model.HAIKU, "documentation"): model_report.Row(issues=30)}
        out = model_report.report(rows)
        self.assertIn(f"{model.SONNET:<18} total", out)
        self.assertNotIn("MARK", out)


class Cumulative(unittest.TestCase):
    def test_the_checkpoint_counts_beyond_the_window(self):
        total = {(model.SONNET, "feature"): model_report.Row(issues=40, flagged=20)}
        out = model_report.report({(model.SONNET, "feature"): model_report.Row(issues=3, flagged=0)}, total)
        self.assertIn("MARK", out)
        self.assertIn("reached (40", out)


class Cli(unittest.TestCase):
    def run_cli(self, *argv: str, fail: bool = False) -> tuple[int, str, str]:
        def gh(path: str):
            if fail:
                return None
            return COMMENTS if "comments" in path else PULLS if "/pulls" in path else ISSUES
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = cli.main(list(argv), gh)
        return code, out.getvalue(), err.getvalue()

    def test_it_prints_the_table_and_exits_0(self):
        code, out, _ = self.run_cli()
        self.assertEqual(code, 0)
        self.assertIn(model.SONNET, out)
        self.assertIn("checkpoint:", out)

    def test_a_github_failure_or_a_bad_date_exits_2(self):
        self.assertEqual(self.run_cli(fail=True)[0], 2)
        self.assertEqual(self.run_cli("--since", "soon")[0], 2)


if __name__ == "__main__":
    unittest.main()
