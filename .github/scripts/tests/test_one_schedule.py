"""The one schedule (#2756): `scheduled.py`'s decision, and the workflows it starts.

The nightly set runs only on a night `main` moved by more than inert Markdown,
everything runs on Mondays and when forced, and every workflow it dispatches
declares the `scheduled` input and keeps its run's name: a `run-name` renames
the run, and the merge scripts and `main-health` find runs by that name.
"""

from __future__ import annotations

import datetime as dt
import unittest

import scheduled
from tests.workflows import read

MONDAY, TUESDAY = dt.date(2026, 12, 14), dt.date(2026, 12, 15)
HEAD = "b" * 40
PREVIOUS = {"head_sha": "a" * 40, "created_at": "2026-12-14T03:20:00Z"}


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


def dispatch_faults(text: str) -> list[str]:
    """What keeps a workflow from being one the scheduler starts: the
    `scheduled` input missing, a `run-name`, or a test of the old schedule."""
    faults = []
    if "  workflow_dispatch:\n    inputs:\n      scheduled:\n" not in text:
        faults.append("no `scheduled` dispatch input")
    if "\nrun-name:" in text:
        faults.append("a `run-name` renames the run")
    faults += [f"reads `{s}`" for s in ("event_name == 'schedule'", "github.event.schedule") if s in text]
    return faults


GOOD = "on:\n  workflow_dispatch:\n    inputs:\n      scheduled:\n        type: boolean\njobs:\n"


class Dispatched(unittest.TestCase):
    def test_each_dispatched_workflow_takes_the_input_and_keeps_its_name(self):
        for workflow in scheduled.DISPATCHED:
            with self.subTest(workflow=workflow):
                self.assertEqual(dispatch_faults(read(workflow)), [])

    def test_the_check_flags_a_missing_input_a_run_name_and_the_old_schedule(self):
        self.assertEqual(dispatch_faults(GOOD), [])
        bad = ("on:\n  workflow_dispatch:\njobs:\n", "name: ci\nrun-name: 'ci: x'\n" + GOOD,
               GOOD + "    if: github.event_name == 'schedule'\n", GOOD + "    if: github.event.schedule == 'x'\n")
        for text in bad:
            with self.subTest(text=text):
                self.assertNotEqual(dispatch_faults(text), [])

    def test_cargo_tests_dead_pub_job_follows_its_input(self):
        text = read("cargo-test.yml")
        self.assertIn("      dead_pub:\n", text)
        self.assertIn("    if: inputs.dead_pub\n", text)


if __name__ == "__main__":
    unittest.main()
