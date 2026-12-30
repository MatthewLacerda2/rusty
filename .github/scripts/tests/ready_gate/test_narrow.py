"""A narrowed run's stamp holds only on top of the full run it started from (#3335)."""

from __future__ import annotations

import unittest
from unittest import mock

import gate_run
import gate_stamp
from ready_gate import missing, refusal

HEAD, FULL, FIX = "a" * 40, "b" * 40, "c" * 40
GATE, NARROW = "test-dev1", "test-dev1.since"


def asked(sha: str) -> set | None:
    """Since `FULL` the gate is asked again; since `FIX`, and at `HEAD`, nothing."""
    return {FULL: {GATE}, FIX: set(), HEAD: set()}.get(sha)


class Narrowed(unittest.TestCase):
    def test_a_full_run_and_a_narrow_one_on_top_ready_the_branch(self):
        stamps = {GATE: (FULL, True), NARROW: (HEAD, True, FULL)}
        self.assertEqual(missing([GATE], stamps, asked), [])
        self.assertEqual(missing([GATE], {"gates": (FULL, True), NARROW: (FIX, True, FULL)}, asked), [])

    def test_a_narrow_stamp_alone_never_does(self):
        self.assertEqual(missing([GATE], {NARROW: (HEAD, True, FULL)}, asked), [(GATE, "not stamped", None)])

    def test_nor_on_top_of_a_full_run_at_another_commit_or_a_dirty_one(self):
        for full in (("d" * 40, True), (FULL, False)):
            with self.subTest(full=full):
                self.assertTrue(missing([GATE], {GATE: full, NARROW: (HEAD, True, FULL)}, asked))

    def test_a_dirty_narrow_run_does_not_count(self):
        self.assertTrue(missing([GATE], {GATE: (FULL, True), NARROW: (HEAD, False, FULL)}, asked))

    def test_the_refusal_prints_the_narrowed_command(self):
        text = refusal(HEAD, missing([GATE], {GATE: (FULL, True)}, asked))
        self.assertIn(f"`make gates STEP={GATE} ARGS=--since={FULL[:10]}`", text)

    def test_a_narrow_step_stamps_beside_the_full_run_and_says_since_which_commit(self):
        with mock.patch.object(gate_stamp, "begin") as begin, mock.patch.object(gate_stamp, "end") as end, \
                mock.patch.object(gate_stamp, "state", lambda: f"{HEAD} clean"), \
                mock.patch.object(gate_run.subprocess, "run", return_value=mock.Mock(returncode=0)), \
                mock.patch("builtins.print"):
            gate_run.run_step(GATE, [["cargo", "nextest"]], "1", FULL)
        self.assertEqual(begin.call_args.args[0], [NARROW])
        self.assertEqual(end.call_args.args[:2], ([NARROW], f"{HEAD} clean {FULL}"))
        self.assertEqual(gate_stamp.parse(f"{HEAD} clean {FULL}"), (HEAD, True, FULL))


if __name__ == "__main__":
    unittest.main()
