#!/usr/bin/env python3
"""#3130: `make test-gpu PRS=` runs several heads on one tree and names whose a red test is."""

from __future__ import annotations

import unittest

from bench import gpu_tree
from tests.bench.shared import GitHub, pull, share
from tests.bench.test_gpu_tree import Repo, commit, git

NEED = "make test-gpu ADAPTER=<gpu> on the head"


class Green(unittest.TestCase):
    def test_a_conflicting_head_is_left_out_and_the_rest_run(self):
        repo = Repo()
        eight = pull(repo, 8, {"pr.txt": "eight's\n"})  # conflicts with #7, not with main
        nine = pull(repo, 9, {"other.txt": "9\n"})
        github = GitHub(repo.root, {7: [NEED], 8: [NEED], 9: [NEED]})
        code, out, tree = share(repo, [7, 8, 9], github)
        self.assertEqual(code, 0, out)
        self.assertIn("#8 left out: it conflicts with the pull requests before it (#7)", out)
        self.assertEqual(sorted(github.posted), [7, 9])
        self.assertIn(f"Done: {NEED}\n", github.posted[7])
        for said in (repo.pr, repo.main, f"#9 ({nine[:9]})", "3 tests run", "Not run alone", "NVIDIA RTX"):
            self.assertIn(said, github.posted[7])
        self.assertNotIn(eight[:9], github.posted[9])
        for sha in (repo.main, repo.pr, nine):
            git(tree.path, "merge-base", "--is-ancestor", sha, "HEAD")
        self.assertFalse((tree.path / "target" / "debug").exists())

    def test_a_head_that_moved_and_a_record_that_owes_nothing_are_not_posted(self):
        repo = Repo()
        pull(repo, 9, {"other.txt": "9\n"})
        pull(repo, 10, {"ten.txt": "10\n"})
        github = GitHub(repo.root, {7: [NEED], 9: [NEED]}, moved=(7,))
        code, out, _ = share(repo, [7, 9, 10], github)
        self.assertEqual(code, 0, out)
        self.assertEqual(sorted(github.posted), [9])
        self.assertIn("#7 not posted: its head moved", out)
        self.assertIn("#10 not posted: its record owes no `Needs:`", out)

    def test_without_post_the_comments_are_only_printed(self):
        repo = Repo()
        github = GitHub(repo.root, {7: [NEED]})
        _, out, _ = share(repo, [7], github, post=False)
        self.assertEqual(github.posted, {})
        self.assertIn(f"Done: {NEED}", out)
        self.assertIn("Run alone, merged with main", out)


class Red(unittest.TestCase):
    def test_each_failure_is_named_and_the_build_kept(self):
        repo = Repo()
        commit(repo.origin, {"red.txt": "red\n"}, "main is red")
        pull(repo, 8, {"eight.txt": "8\n"})
        pull(repo, 9, {"nine.txt": "9\n"})
        github = GitHub(repo.root, {7: [NEED], 8: [NEED], 9: [NEED]})
        code, out, tree = share(repo, [7, 8, 9], github)
        self.assertEqual(code, 100, out)
        self.assertEqual(github.posted, {})
        self.assertIn("rusty::main culprit: fails on #8 alone\n", out)
        self.assertIn("rusty::main main_red: fails on main too, so no pull request is blamed", out)
        self.assertIn("rusty::main together: fails only together", out)
        # the whole run, then main, then each alone with only what main passes
        legs = (tree.path / "target" / "legs").read_text().splitlines()
        self.assertEqual(legs, ["main_red,culprit,together", "culprit,main_red,together"] + ["culprit,together"] * 3)
        self.assertTrue((tree.path / "target" / "debug").exists())
        gpu_tree.stale_build(tree.path, 8)  # `PR=8`, the culprit's fix: its build is here
        self.assertTrue((tree.path / "target" / "debug").exists())
        gpu_tree.stale_build(tree.path, 10)
        self.assertFalse((tree.path / "target" / "debug").exists())


if __name__ == "__main__":
    unittest.main()
