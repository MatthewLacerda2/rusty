"""#2825: the review runs on the model the coder ran on, read from the issue's newest `Launch:` comment.

Must follow the newest trusted `Launch:` comment of an issue the pull request closes, answer the
`subagent_type` pinned to that model, fall back to Opus (saying why) with no record, an untrusted or
unknown-model one, or comments GitHub did not give; and `make shepherd` must launch on that model.
"""

from __future__ import annotations

import unittest

from dispatch import model, reviewer, shepherd
from datetime import datetime, timezone


def launch(model_id: str, at: str, who: str = "OWNER", first: str | None = None) -> dict:
    line = first or model.launch_line(model.Choice(model_id, "the default"))
    return {"body": f"{line}\n\nroutine: x", "created_at": at, "author_association": who}


PULL = {"closingIssuesReferences": [{"number": 5}]}


def pick(comments, pull=PULL):
    return reviewer.choose(pull, lambda n: comments)


class Follows(unittest.TestCase):
    def test_each_model_gets_its_own_reviewer(self):
        for model_id, subagent in {model.MODEL: "reviewer", model.SONNET: "reviewer-sonnet",
                                   model.HAIKU: "reviewer-haiku"}.items():
            with self.subTest(model_id):
                choice = pick([launch(model_id, "2026-01-01")])
                self.assertEqual((choice.model, reviewer.subagent(choice)), (model_id, subagent))

    def test_the_newest_launch_wins(self):
        comments = [launch(model.SONNET, "2026-01-02"), launch(model.HAIKU, "2026-01-01"),
                    launch(model.MODEL, "2026-01-03")]
        self.assertEqual(pick(comments).model, model.MODEL)
        self.assertEqual(pick(comments[:2]).model, model.SONNET)

    def test_the_newest_across_every_closed_issue(self):
        pull = {"closingIssuesReferences": [{"number": 5}, {"number": 6}]}
        by_issue = {5: [launch(model.SONNET, "2026-01-02")], 6: [launch(model.HAIKU, "2026-01-05")]}
        self.assertEqual(reviewer.choose(pull, by_issue.get).model, model.HAIKU)

    def test_no_record_is_opus_and_says_why(self):
        for comments in ([], [{"body": "Brief\nBranch: x", "author_association": "OWNER"}]):
            self.assertEqual(pick(comments), model.Choice(model.MODEL, reviewer.NO_RECORD))
        self.assertEqual(pick([], {"closingIssuesReferences": []}).why, reviewer.NO_RECORD)

    def test_a_record_nobody_trusted_wrote_or_naming_no_launchable_model_is_none(self):
        stranger = launch(model.SONNET, "2026-01-01", who="NONE")
        fable = launch("claude-fable-5-2", "2026-01-02")
        self.assertEqual(pick([stranger, fable]).why, reviewer.NO_RECORD)

    def test_unreadable_comments_review_on_opus(self):
        choice = reviewer.choose(PULL, lambda n: None)
        self.assertEqual(choice.model, model.MODEL)
        self.assertIn("could not be read", choice.why)

    def test_the_shepherd_routine_launches_on_the_model_given(self):
        now = datetime(2026, 11, 23, tzinfo=timezone.utc)
        made = shepherd.body(7, "t", "env", "o/r", now, model=model.SONNET)
        self.assertEqual(made["job_config"]["ccr"]["session_context"]["model"], model.SONNET)
        default = shepherd.body(7, "t", "env", "o/r", now)
        self.assertEqual(default["job_config"]["ccr"]["session_context"]["model"], model.MODEL)


if __name__ == "__main__":
    unittest.main()
