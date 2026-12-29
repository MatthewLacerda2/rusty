"""#3266: a pull request's run on the desktop is cut to the GPU tests its diff can break."""

from __future__ import annotations

import contextlib
import io
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import gate_plan
from bench import gpu_plan, gpu_share, space
from tests.bench.shared import ARGV, GitHub, pull
from tests.bench.test_gpu_share import NEED
from tests.bench.test_gpu_tree import Repo, commit, git

TESTS = gate_plan.Plan(modules={"rusty-render": ["fog"]})


def quietly(run):
    out = io.StringIO()
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
        return run(), out.getvalue()


class Filter(unittest.TestCase):
    def narrowed(self, p: gate_plan.Plan):
        return quietly(lambda: gpu_plan.narrowed(["t", "-E", gpu_plan.WHOLE, "--x"], Path("."), "m", None, lambda *a: p))

    def test_the_plans_tests_take_the_groups_place_cut_to_it(self):
        argv, said = self.narrowed(TESTS)
        self.assertEqual(argv, ["t", "-E", f"group(gpu*) & ((package(=rusty-render) & test(/^fog(::|$)/)) | {gpu_plan.CANARY})", "--x"])
        self.assertIn("ALL=1", said)

    def test_what_the_plan_cannot_place_runs_the_group_and_says_why(self):
        argv, said = self.narrowed(gate_plan.Plan(fallback="a manifest"))
        self.assertEqual(argv[1:3], ["-E", gpu_plan.WHOLE])
        self.assertIn("a manifest", said)

    def test_a_diff_of_prose_runs_nothing(self):
        self.assertIsNone(self.narrowed(gate_plan.Plan())[0])

    def test_the_diff_is_the_trees_against_main(self):
        with tempfile.TemporaryDirectory() as tmp:
            git(tmp, "init", "-q")
            main = commit(tmp, {"a": "1", "b": "1"}, "main")
            commit(tmp, {"b": "2", "c é": "3"}, "pr")
            with mock.patch.object(gate_plan, "metadata", return_value=[]), mock.patch.object(gate_plan, "of") as of:
                gpu_plan.plan(Path(tmp), main, lambda argv: git(tmp, *argv[1:]))
        self.assertEqual(sorted(of.call_args.args[0]), ["b", "c é"])


class Shared(unittest.TestCase):
    def share(self, p: gate_plan.Plan, argv=ARGV, need=NEED):
        repo = Repo()
        pull(repo, 9, {"other.txt": "9\n"})
        github = GitHub(repo.root, {7: [need], 9: [need]})
        tree = gpu_share.Tree(repo.root, free=lambda _: 100 * space.GIB)
        with mock.patch.object(gpu_plan.narrowed, "__defaults__", (lambda *a: p,)):
            code, out = quietly(lambda: gpu_share.run(tree, [7, 9], argv, None, True, github, planned=True))
        self.built = (tree.path / "target/debug").exists()
        return code, out, github.posted

    def test_a_planned_run_answers_the_line_that_asks_for_it(self):
        code, out, posted = self.share(TESTS)
        self.assertEqual((code, sorted(posted)), (0, [7, 9]), out)
        self.assertIn("the tests the plan picks for this tree", posted[7])

    def test_a_line_that_asks_for_the_whole_group_waits_for_it(self):
        need = "make test-gpu ALL=1 ADAPTER=<gpu>"
        self.assertEqual(self.share(TESTS, need=need)[2], {})
        posted = self.share(gate_plan.Plan(fallback="a manifest"), need=need)[2]  # run whole all the same
        self.assertEqual(sorted(posted), [7, 9])
        self.assertNotIn("the plan picks", posted[7])

    def test_a_green_run_of_the_canary_alone_deletes_its_build_too(self):
        self.share(TESTS, [a.replace('{len(asked)} tests run: some', '1 test run: 1 passed') for a in ARGV])
        self.assertFalse(self.built)

    def test_a_run_of_the_canary_alone_answers_nothing(self):
        empty = [a.replace('{len(asked)} tests run: some', '1 test run: 1 passed') for a in ARGV]
        for p, argv in ((TESTS, empty), (gate_plan.Plan(), ARGV)):
            code, out, posted = self.share(p, argv)
            self.assertEqual((code, posted), (0, {}), out)


if __name__ == "__main__":
    unittest.main()
