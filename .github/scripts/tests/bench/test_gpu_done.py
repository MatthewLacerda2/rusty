#!/usr/bin/env python3
"""#3130: which `Needs:` a shared run answers, and what nextest's lines say."""

from __future__ import annotations

import subprocess
import unittest

from bench import gpu_done, gpu_results, gpu_share
from tests.bench.test_gpu_tree import SCRIPTS


class Answers(unittest.TestCase):
    def test_a_line_is_answered_only_by_the_run_it_asks_for(self):
        yes = gpu_done.answers
        self.assertTrue(yes("`make test-gpu ADAPTER=<gpu>` on the head", None, "NVIDIA RTX"))
        self.assertTrue(yes("make test-gpu ADAPTER=nvidia", None, "NVIDIA RTX"))
        self.assertTrue(yes("make test-gpu FILTER='test(taa)' on the M2", "test(taa)", "Apple M2"))
        for need, filtered, adapter in (
                ("make test-gpu", None, "llvmpipe (LLVM 19)"),
                ("make test-gpu", None, ""),
                ("make test-gpu ADAPTER=amd", None, "NVIDIA RTX"),
                ("make test-gpu FILTER='test(taa)'", None, "NVIDIA RTX"),
                ("make test-gpu", "test(taa)", "NVIDIA RTX"),
                ("make test-gpu and make bench-ab PR=3", None, "NVIDIA RTX"),
                ("a look at the window", None, "NVIDIA RTX")):
            self.assertFalse(yes(need, filtered, adapter), (need, filtered, adapter))

    def test_a_line_that_asks_for_the_whole_group_is_not_answered_by_the_plans_pick(self):
        for need, by_the_pick in (("make test-gpu ALL=1 ADAPTER=<gpu>", False), ("make test-gpu ADAPTER=<gpu> `ALL='1'`", False),
                                  ("make test-gpu ADAPTER=<gpu>", True)):
            with self.subTest(need=need):
                self.assertEqual(gpu_done.answers(need, None, "NVIDIA RTX", planned=True), by_the_pick)
                self.assertTrue(gpu_done.answers(need, None, "NVIDIA RTX"))


class Lines(unittest.TestCase):
    def test_every_way_a_test_fails_is_read_and_a_slow_one_is_not(self):
        log = ("        FAIL [   0.009s] (   2/1268) rusty-render taa::gpu::a\n"
               "     SIGSEGV [   0.011s] (3/5) rusty::main gpu::b\n"
               "     TIMEOUT [   2.012s] (5/5) rusty::main gpu::c\n"
               "        SLOW [>  1.000s] (───) rusty::main gpu::d\n"
               "\x1b[32m        PASS\x1b[0m [   0.008s] (1/2) rusty::main gpu::e\n")
        self.assertEqual(gpu_results.failed(log), [("rusty-render", "taa::gpu::a"), ("rusty::main", "gpu::b"),
                                                   ("rusty::main", "gpu::c")])
        self.assertIs(gpu_results.results(log)[("rusty::main", "gpu::e")], True)

    def test_a_leg_that_did_not_run_blames_nobody(self):
        said = gpu_results.blame([("x", "t")], {("x", "t"): True}, {7: {("x", "t"): True}, 8: None})
        self.assertEqual(said, ["x t: not blamed: it could not be re-run on #8"])


class Recipe(unittest.TestCase):
    def recipe(self, *args):
        return subprocess.run(["make", "-n", "--no-print-directory", "test-gpu", "ADAPTER=NVIDIA", *args],
                              cwd=SCRIPTS.parent.parent, capture_output=True, text=True, check=False)

    def test_prs_runs_the_shared_tree_and_the_whole_group_is_the_one_named(self):
        line = self.recipe("PRS=5 6", "POST=1").stdout
        self.assertIn("pr-tree.py --shared --post --planned 5 6 -- env RUSTY_REQUIRE_GPU=1", line)
        self.assertIn(f"-E '{gpu_share.WHOLE}'", line)
        self.assertNotIn("--post", self.recipe("PRS=5 6").stdout)

    def test_pr_with_prs_and_post_without_prs_are_refused(self):
        self.assertIn("not both", self.recipe("PR=5", "PRS=6").stderr)
        self.assertIn("goes with PRS", self.recipe("PR=5", "POST=1").stderr)


if __name__ == "__main__":
    unittest.main()
