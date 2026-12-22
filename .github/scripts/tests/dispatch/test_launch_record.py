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
        self.assertEqual(lines[0], f"Launch: {model.MODEL} at low (labelled `opus`)")
        self.assertEqual(model.parse_launch(lines[0]), model.Choice(model.MODEL, "labelled `opus`"))
        self.assertIn("Routine: https://claude.ai/code/routines/trig_new", lines)
        self.assertIn(f"Brief: {BRIEF['html_url']}", lines)

    def test_a_dry_run_posts_nothing_and_says_the_reason(self):
        fake = Fake(issue={"number": 9, "title": "Do it", "state": "open", "labels": [],
                           "body": "Edit `crates/render/src/draw/mod.rs`."})
        code, _, err = fake.run("9", "--dry-run")
        self.assertEqual((code, fake.posted), (0, []))
        self.assertIn(f"it would run on {model.MODEL} at low, names `crates/render/src/draw/mod.rs`, under renderer", err)

    def test_a_failed_create_posts_nothing(self):
        fake = Fake(create=(500, {"error": "down"}))
        self.assertEqual(fake.run("9")[0], 2)
        self.assertEqual(fake.posted, [])

    def test_a_refused_record_is_said_and_the_launch_still_counts(self):
        fake = Fake()
        fake.send = lambda method, path, payload: None
        code, _, err = fake.run("9")
        self.assertEqual((code, len(fake.created())), (0, 1))
        self.assertIn(f"post it by hand: Launch: {model.SONNET} at medium (the default)", err)


class Local(unittest.TestCase):
    """#2891: `--local` names the local coder pinned to the picked model and records the launch."""

    def test_it_names_the_definition_and_records_it_without_a_routine(self):
        fake = Fake(issue={"number": 9, "title": "Do it", "state": "open", "labels": [{"name": "haiku"}]})
        code, out, _ = fake.run("9", "--local")
        self.assertEqual((code, fake.calls), (0, []), "no routine listed or created")
        self.assertEqual(out.splitlines(), ["subagent_type: coder-haiku (labelled `haiku`)"])
        [(path, payload)] = fake.posted
        lines = payload["body"].splitlines()
        self.assertEqual((path, lines[0]), ("repos/o/r/issues/9/comments", "Launch: claude-haiku-5-5 at medium (labelled `haiku`)"))
        self.assertIn("Local: the `Agent` tool's `coder-haiku`", lines)
        self.assertIn(f"Brief: {BRIEF['html_url']}", lines)

    def test_the_default_and_a_named_risk_pick_their_definitions(self):
        self.assertIn("subagent_type: coder-sonnet (the default)", Fake().run("9", "--local")[1])
        risky = Fake(issue={"number": 9, "title": "Do it", "state": "open", "labels": [],
                            "body": "Edit `crates/render/src/draw/mod.rs`."})
        self.assertIn("subagent_type: coder (names `crates/render/src/draw/mod.rs`", risky.run("9", "--local")[1])

    def test_a_dry_run_records_nothing(self):
        fake = Fake()
        code, out, err = fake.run("9", "--local", "--dry-run")
        self.assertEqual((code, fake.posted, fake.calls), (0, [], []))
        self.assertIn("subagent_type: coder-sonnet", out)
        self.assertIn("nothing recorded", err)

    def test_it_refuses_what_a_cloud_launch_refuses(self):
        fake = Fake(issue={"number": 9, "title": "Do it", "state": "open", "labels": [{"name": "planning"}]})
        code, out, err = fake.run("9", "--local")
        self.assertEqual((code, out, fake.posted), (1, "", []))
        self.assertIn("labelled planning", err)

    def test_every_model_that_launches_has_a_local_definition(self):
        self.assertEqual(set(model.CODERS), set(model.MODELS.values()))


if __name__ == "__main__":
    unittest.main()
