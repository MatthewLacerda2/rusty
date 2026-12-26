#!/usr/bin/env python3
"""#3132: several pull requests against one pair of `main` legs, the legs driven by stand-ins."""

from __future__ import annotations

import unittest
from contextlib import redirect_stderr
from io import StringIO

from tests.bench.several import Several
from tests.bench.test_stress_flow import bench_ab


class Order(unittest.TestCase):
    def test_one_three_and_four_pull_requests(self):
        wanted = {"1": ["main", "pr-1", "main-again"],  # its folder is `pr/`: today's leg
                  "1 2 3": ["main", "pr-1", "pr-2", "pr-3", "main-again"],
                  "1 2 3 4": ["main", "pr-1", "pr-2", "main-mid", "pr-3", "pr-4", "main-again"]}
        for prs, legs in wanted.items():
            fake = Several()
            code, said = fake.go(prs)
            self.assertEqual(code, 0, said)
            self.assertEqual(fake.legs, legs, prs)

    def test_the_yard_follows_the_same_order(self):
        fake = Several()
        code, said = fake.go("1 2", "--stress", "--runs", "1")
        self.assertEqual(code, 0, said)
        self.assertEqual(fake.legs[4:], ["stress main", "stress pr-1", "stress pr-2", "stress main-again"])
        self.assertIn("**stress yard**", fake.table(2).read_text())


class Tables(unittest.TestCase):
    def test_each_is_read_against_the_main_legs_around_it_and_keeps_their_reports(self):
        fake = Several()
        code, said = fake.go("1 2 3 4")
        self.assertEqual(code, 0, said)
        for pr, avg in ((1, "1"), (4, "3.5")):
            self.assertIn(f"| cpu_ms | 4 | {avg} |", fake.row(pr))
        self.assertIn("between this table's two main legs: PR #4\n", fake.table(3).read_text())
        for leg in ("main", "pr", "main-again"):
            self.assertTrue((fake.table(3).parent / leg / "yard-0123abcd" / "a.json").exists(), leg)

    def test_a_failed_head_costs_only_its_own_table(self):
        fake = Several(fail={"pr-2"})
        code, said = fake.go("1 2 3")
        self.assertEqual(code, 1, said)
        self.assertIn("the pr-2 leg failed", fake.table(2).read_text())
        for pr in (1, 3):
            self.assertNotIn("this run stopped", fake.table(pr).read_text())
        self.assertIn("main-again", fake.legs)

    def test_a_failed_main_leg_says_which_tables_lose_their_floor(self):
        fake = Several(fail={"main-mid"})
        code, said = fake.go("1 2 3 4")
        self.assertEqual(code, 1, said)
        self.assertIn("the main-mid leg failed: no floor for PR #1, #2", said)
        self.assertIn("**no floor** for the scenes", fake.table(1).read_text())
        self.assertNotIn("pr-3", fake.legs, "nothing to read it against")

    def test_a_failed_head_is_named_when_a_later_refusal_stops_the_run(self):
        fake = Several(fail={"pr-1"})
        code, said = fake.go("1 2", over={"quiet": lambda me, gate: "a build runs" if "pr-2" in fake.legs else None})
        self.assertEqual(code, 1, said)
        why = "the pr-1 leg failed; before the main-again leg: a build runs"
        self.assertIn(f"**this run stopped** ({why})", fake.table(1).read_text())
        self.assertIn(f"PR #1: stopped: {why}", said)
        self.assertNotIn("pr-1", fake.table(2).read_text())

    def test_each_table_lists_only_the_overrides_a_run_of_its_own_would(self):
        fake = Several()

        def quiet(me, gate):  # busy once before pr-2's leg, again before the shared last one
            busy = fake.legs[-1:] in (["pr-1"], ["pr-2"])
            return "a build runs" if busy else None

        def ask(binary, project, sets, build):
            return ("pending", "a.png") if "pr-1-head" in str(binary) else ("clean", None)

        code, said = fake.go("1 2", "--force", over={"quiet": quiet, "ask_binary": ask})
        self.assertEqual(code, 0, said)
        one, two = fake.table(1).read_text(), fake.table(2).read_text()
        self.assertIn("disagree", one)
        self.assertNotIn("disagree", two)
        self.assertIn("before the pr-2 leg", two)
        self.assertNotIn("before the pr-2 leg", one)
        for table in (one, two):
            self.assertIn("before the main-again leg", table)

    def test_a_head_that_conflicts_is_left_out_and_named(self):
        fake = Several(conflicts={2})
        code, said = fake.go("1 2 3")
        self.assertEqual(code, 1, said)
        self.assertIn("PR #2 left out: PR #2 does not merge cleanly", said)
        self.assertEqual(fake.legs, ["main", "pr-1", "pr-3", "main-again"])
        self.assertFalse(fake.table(2).exists())
        self.assertNotIn("this run stopped", fake.table(3).read_text())


class Asking(unittest.TestCase):
    def test_pr_and_prs_together_or_a_number_twice_is_a_usage_error(self):
        for argv in (["--pr", "1", "--prs", "2"], ["--prs", "2 2"], ["--prs", "x"], ["--prs", ""], []):
            with redirect_stderr(StringIO()), self.assertRaises(SystemExit) as stop:
                bench_ab.args([*argv, "--stress"])
            self.assertEqual(stop.exception.code, 2, argv)

    def test_prs_of_one_is_pr(self):
        self.assertEqual(bench_ab.args(["--prs", "7", "--stress"]).prs, bench_ab.args(["--pr", "7", "--stress"]).prs)


if __name__ == "__main__":
    unittest.main()
