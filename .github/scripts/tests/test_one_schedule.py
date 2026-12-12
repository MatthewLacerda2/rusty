"""The one schedule (#2756): `scheduled.py`'s decision, and the workflows it starts.

The nightly set runs only on a night `main` moved by more than inert Markdown,
everything runs on Mondays and when forced, and every workflow it dispatches
declares the `scheduled` input and the `run-name` that marks such a run, since
that name is how `main-health` files it and a hand proof run stays unfiled.
"""

from __future__ import annotations

import datetime as dt
import unittest

import scheduled
from tests.workflows import read

MONDAY, TUESDAY = dt.date(2026, 12, 14), dt.date(2026, 12, 15)
HEAD = "b" * 40
PREVIOUS = {"head_sha": "a" * 40, "created_at": "2026-12-14T03:20:00Z"}
#: Quoted: unquoted, its `: ` makes the line a YAML mapping and GitHub rejects the file.
RUN_NAME = "run-name: \"${{ inputs.scheduled && format('{0}: scheduled run', github.workflow) || '' }}\"\n"


def names(todo) -> list[str]:
    return [d.workflow for d in todo]


class Plan(unittest.TestCase):
    def test_an_unchanged_main_starts_nothing_and_says_why(self):
        todo, why = scheduled.plan(TUESDAY, False, HEAD, {**PREVIOUS, "head_sha": HEAD}, None)
        self.assertEqual(todo, ())
        self.assertIn(f"`main` at `{HEAD[:10]}` is unchanged since the run of 2026-12-14", why)
        self.assertIn("nothing to run", why)

    def test_a_move_by_inert_markdown_starts_nothing(self):
        todo, why = scheduled.plan(TUESDAY, False, HEAD, PREVIOUS, ["README.md", ".claude/skills/x/SKILL.md"])
        self.assertEqual(todo, ())
        self.assertIn("only by Markdown", why)

    def test_a_move_by_code_or_by_a_doc_code_reads_starts_the_nightly_set(self):
        for files in (["crates/core/src/lib.rs"], ["docs/api/Transform.md"], None):
            with self.subTest(files=files):
                todo, _ = scheduled.plan(TUESDAY, False, HEAD, PREVIOUS, files)
                self.assertEqual(names(todo), ["ci.yml", "lint.yml", "cargo-test.yml"])
                self.assertEqual(todo[2].inputs, {"dead_pub": "false"})

    def test_no_previous_run_starts_the_nightly_set(self):
        self.assertEqual(scheduled.plan(TUESDAY, False, HEAD, None, None)[0], scheduled.NIGHTLY)

    def test_monday_and_force_start_everything_whatever_moved(self):
        unchanged = {**PREVIOUS, "head_sha": HEAD}
        for today, force in ((MONDAY, False), (TUESDAY, True)):
            with self.subTest(today=today, force=force):
                todo, _ = scheduled.plan(today, force, HEAD, unchanged, [])
                self.assertEqual(names(todo), ["ci.yml", "lint.yml", "cargo-test.yml", "coverage.yml", "board.yml"])
                self.assertEqual(todo[2].inputs, {"dead_pub": "true"})


class Dispatched(unittest.TestCase):
    def test_each_dispatched_workflow_takes_the_input_and_names_the_run(self):
        for workflow in scheduled.DISPATCHED:
            text = read(workflow)
            with self.subTest(workflow=workflow):
                self.assertIn("  workflow_dispatch:\n    inputs:\n      scheduled:\n", text)
                self.assertIn(RUN_NAME, text)
                self.assertNotIn("event_name == 'schedule'", text)
                self.assertNotIn("github.event.schedule", text)

    def test_cargo_tests_dead_pub_job_follows_its_input(self):
        text = read("cargo-test.yml")
        self.assertIn("      dead_pub:\n", text)
        self.assertIn("    if: inputs.dead_pub\n", text)


if __name__ == "__main__":
    unittest.main()
