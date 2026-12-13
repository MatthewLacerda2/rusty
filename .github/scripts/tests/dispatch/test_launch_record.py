"""#2824: a real launch records its model on the issue as one `Launch:` comment; a dry run posts nothing."""

from __future__ import annotations

import unittest

from dispatch import model
from tests.dispatch.coder_fakes import BRIEF, Fake


class Record(unittest.TestCase):
    def test_a_launch_posts_the_machine_line_the_routine_and_the_brief(self):
        fake = Fake(issue={"number": 9, "title": "Do it", "state": "open", "labels": [{"name": "opus"}]})
        self.assertEqual(fake.run("9")[0], 0)
        [(path, payload)] = fake.posted
        self.assertEqual(path, "repos/o/r/issues/9/comments")
        lines = payload["body"].splitlines()
        self.assertEqual(lines[0], "Launch: claude-opus-5-5 (labelled `opus`)")
        self.assertEqual(model.parse_launch(lines[0]), model.Choice(model.MODEL, "labelled `opus`"))
        self.assertIn("Routine: https://claude.ai/code/routines/trig_new", lines)
        self.assertIn(f"Brief: {BRIEF['html_url']}", lines)

    def test_a_dry_run_posts_nothing_and_says_the_reason(self):
        fake = Fake(issue={"number": 9, "title": "Do it", "state": "open", "labels": [],
                           "body": "Edit `crates/render/src/draw/mod.rs`."})
        code, _, err = fake.run("9", "--dry-run")
        self.assertEqual((code, fake.posted), (0, []))
        self.assertIn("claude-opus-5-5, names `crates/render/src/draw/mod.rs`, under renderer", err)

    def test_a_failed_create_posts_nothing(self):
        fake = Fake(create=(500, {"error": "down"}))
        self.assertEqual(fake.run("9")[0], 2)
        self.assertEqual(fake.posted, [])

    def test_a_refused_record_is_said_and_the_launch_still_counts(self):
        fake = Fake()
        fake.send = lambda method, path, payload: None
        code, _, err = fake.run("9")
        self.assertEqual((code, len(fake.created())), (0, 1))
        self.assertIn("post it by hand: Launch: claude-sonnet-5-5 (the default)", err)


if __name__ == "__main__":
    unittest.main()
