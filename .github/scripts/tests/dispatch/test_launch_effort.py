"""The effort a launch runs at is named where the launch says it: a dry run prints it beside the model,
and a launch whose settings file cannot be read is refused before anything is created or printed."""

from __future__ import annotations

import tempfile
import unittest
from pathlib import Path
from unittest import mock

from dispatch import model
from tests.dispatch.coder_fakes import Fake

OPUS_ISSUE = {"number": 9, "title": "Do it", "state": "open", "labels": [{"name": "opus"}]}


def unreadable_settings() -> Path:
    """A settings file that is not JSON: the effort cannot be read from it."""
    path = Path(tempfile.mkdtemp(), "settings.json")
    path.write_text("{ not json", encoding="utf-8")
    return path


class DryRun(unittest.TestCase):
    def test_a_routine_dry_run_names_the_effort_beside_the_model(self):
        code, _, err = Fake(issue=OPUS_ISSUE).run("9", "--dry-run")
        self.assertEqual(code, 0)
        self.assertIn(f"it would run on {model.MODEL} at low, labelled `opus`", err)

    def test_a_local_dry_run_names_the_effort_beside_the_model(self):
        code, _, err = Fake().run("9", "--local", "--dry-run")
        self.assertEqual(code, 0)
        self.assertIn(f"it would run on {model.SONNET} at medium, the default", err)


class UnreadableSettings(unittest.TestCase):
    def setUp(self):
        patch = mock.patch.object(model, "SETTINGS", unreadable_settings())
        patch.start()
        self.addCleanup(patch.stop)

    def test_a_routine_is_not_created_when_the_effort_cannot_be_read(self):
        for extra in ((), ("--dry-run",)):
            with self.subTest(extra):
                fake = Fake(issue=OPUS_ISSUE)
                code, out, err = fake.run("9", *extra)
                self.assertEqual((code, fake.created(), fake.posted), (2, [], []))
                self.assertNotIn('"job_config"', out)
                self.assertIn("cannot read the effort", err)
                self.assertIn("nothing was launched", err)

    def test_a_local_launch_is_not_named_when_the_effort_cannot_be_read(self):
        for extra in ((), ("--dry-run",)):
            with self.subTest(extra):
                fake = Fake()
                code, out, err = fake.run("9", "--local", *extra)
                self.assertEqual((code, out, fake.posted, fake.calls), (2, "", [], []))
                self.assertIn("cannot read the effort", err)


if __name__ == "__main__":
    unittest.main()
