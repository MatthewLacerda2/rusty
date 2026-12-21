"""Three reviews at most: the third without `Verdict: queue` stops the loop and turns the pull request to draft.

`stage.where` must stop a ready pull request whose third review is no `queue` naming the cap, and leave
a `queue` on the third read and a `hold` on the first or second as they were; `shepherd.py --post` must
post the record and, at the cap, turn the pull request to draft with the record's link in its description;
a `round` is refused as the third review; `make coder` must refuse a `Round: review` brief past the cap
and launch with `--force`.
"""

from __future__ import annotations

import tempfile
import unittest
from unittest import mock

from dispatch import stage
from tests.dispatch.coder_fakes import BRIEF, Fake as CoderFake
from tests.dispatch.test_shepherd import HEAD, Fake
from tests.dispatch.test_stage import note, pull, verdict


ROUND_OWN = {"ahead_by": 1, "commits": [{"sha": HEAD, "parents": [{"sha": "0" * 40}]}]}  # the coder's commits since


def after(*words: str) -> Fake:
    """A pull request whose reviews said `words`, with commits of the coder's own since the last."""
    return Fake(comments=reviews(*words), compare=ROUND_OWN)


def reviews(*words: str) -> list[dict]:
    return [verdict(word, at=f"2026-11-1{i}T10:00:00Z") for i, word in enumerate(words)]


class Where(unittest.TestCase):
    def test_a_third_review_without_queue_stops_at_the_cap(self):
        for word in ("hold", "round"):
            found = stage.where(pull(), reviews("round", "round", word), current=False)
            self.assertEqual(found.what, stage.STOP, word)
            self.assertIn("review cap", found.why)

    def test_a_queue_on_the_third_read_is_unchanged(self):
        self.assertEqual(stage.where(pull(), reviews("round", "round", "queue"), current=False).what, stage.REREAD)

    def test_a_hold_on_review_one_or_two_is_unchanged(self):
        for before in ((), ("round",)):
            found = stage.where(pull(), reviews(*before, "hold"), current=False)
            self.assertEqual(found.what, stage.REREAD, before)
            self.assertEqual(stage.where(pull(), reviews(*before, "hold"), current=True).what, stage.STOP)

    def test_a_waiver_is_no_review(self):
        self.assertEqual(stage.reviews([note("No review: docs only"), *reviews("round")]), 1)


class Post(unittest.TestCase):
    def setUp(self):
        with tempfile.NamedTemporaryFile("w", suffix=".md", delete=False) as text:
            text.write("Independent review (medium: x)\n\nOne decision for the user.\n\nFindings: bug 0, edge 0, tests 0, paperwork 0, scope 0, perf 0\n")
        self.text = text.name

    def run_post(self, fake: Fake, word: str) -> tuple[int, list]:
        sent = []

        def send(method, path, payload):
            sent.append((method, path, payload))
            return {"html_url": "https://github.com/o/r/pull/7#issuecomment-9"}

        with mock.patch("ghrest.slug", return_value="o/r"):
            code = fake.run("7", "--record", self.text, "--verdict", word, "--reviewed", HEAD, "--post", send=send)[0]
        return code, sent

    def test_the_third_hold_is_posted_and_turns_the_pull_request_to_draft(self):
        code, sent = self.run_post(after("round", "round"), "hold")
        self.assertEqual(code, 0)
        self.assertEqual([m for m, *_ in sent], ["POST", "POST", "PATCH"])
        self.assertIn("/pulls/7/ccr/convert_to_draft", sent[1][1])
        self.assertIn("review cap", sent[2][2]["body"])
        self.assertIn("issuecomment-9", sent[2][2]["body"])

    def run_failing(self, ccr: bool, read: bool):
        sent = []

        def send(method, path, payload):
            sent.append((method, path, payload))
            return None if ccr and "ccr" in path else {"html_url": "https://github.com/o/r/pull/7#issuecomment-9"}

        fake = after("round", "round")
        fake_gh = fake.gh
        fake.gh = (lambda path: None if read and "/pulls/7" == path[-8:] else fake_gh(path))
        done = mock.Mock(returncode=0, stderr="")
        with mock.patch("ghrest.slug", return_value="o/r"), mock.patch("subprocess.run", return_value=done) as run:
            code = fake.run("7", "--record", self.text, "--verdict", "hold", "--reviewed", HEAD, "--post", send=send)[0]
        return code, sent, run

    def test_a_refused_ccr_call_falls_back_to_gh_pr_ready_undo(self):
        code, sent, run = self.run_failing(ccr=True, read=False)
        self.assertEqual(code, 0)
        self.assertIn("--undo", run.call_args[0][0])

    def test_a_failed_description_read_never_writes_the_body(self):
        code, sent, _ = self.run_failing(ccr=False, read=True)
        self.assertEqual(code, 2)
        self.assertNotIn("PATCH", [m for m, *_ in sent])

    def test_a_hold_before_the_cap_only_posts(self):
        code, sent = self.run_post(after("round"), "hold")
        self.assertEqual((code, len(sent)), (0, 1))

    def test_a_queue_on_the_third_only_posts(self):
        self.assertEqual(len(self.run_post(after("round", "round"), "queue")[1]), 1)

    def test_a_round_is_refused_as_the_third_review(self):
        self.assertEqual(self.run_post(after("round", "round"), "round"), (1, []))


PULLS = [{"number": 105, "head": {"ref": "9-x"}, "draft": True}]
ROUND = {**BRIEF, "body": "Brief\n\nRound: review\nTouches: x\nBranch: `9-x`."}


class Coder(unittest.TestCase):
    def test_a_review_round_past_the_cap_is_refused_and_force_launches(self):
        threads = {105: reviews("round", "round", "hold")}
        code, out, err = CoderFake(comments=[ROUND], pulls=PULLS, threads=threads).run("9")
        self.assertEqual((code, out), (1, ""))
        self.assertIn("the cap (3)", err)
        self.assertEqual(CoderFake(comments=[ROUND], pulls=PULLS, threads=threads).run("9", "--force")[0], 0)

    def test_other_rounds_and_a_pull_request_under_the_cap_launch(self):
        self.assertEqual(CoderFake(comments=[ROUND], pulls=PULLS, threads={105: reviews("round", "hold")}).run("9")[0], 0)
        ci = {**BRIEF, "body": "Brief\n\nRound: ci\nTouches: x"}
        self.assertEqual(CoderFake(comments=[ci], pulls=PULLS, threads={105: reviews("round", "round", "hold")}).run("9")[0], 0)


if __name__ == "__main__":
    unittest.main()
