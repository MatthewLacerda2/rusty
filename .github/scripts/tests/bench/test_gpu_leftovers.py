#!/usr/bin/env python3
"""#2934: nothing an earlier `make test-gpu PR=` run wrote reaches the next, but a same-PR build."""

from __future__ import annotations

import contextlib
import io
import unittest

from bench import gpu_tree
from tests.bench.test_gpu_tree import Repo, git


class Leftovers(unittest.TestCase):
    def test_an_ignored_file_an_earlier_run_wrote_is_gone_and_target_is_kept(self):
        repo = Repo()
        tree, _ = repo.run()
        (tree / ".gitignore").write_text("target/\nignored.png\n")
        git(tree, "add", ".gitignore")
        stray = tree / "sub" / "checker_base_color.png"
        stray.parent.mkdir()
        (tree / "sub" / ".gitignore").write_text("*.png\n")
        stray.write_text("png")
        (tree / "target" / "debug").mkdir(parents=True)
        tree, _ = repo.run()
        self.assertFalse(stray.exists())
        self.assertTrue((tree / "target" / "debug").exists())
        self.assertEqual(git(tree, "status", "--porcelain", "--ignored").strip(), "!! target/")

    def test_another_prs_build_is_deleted_first_and_said(self):
        repo = Repo()
        tree, _ = repo.run()
        (tree / "target" / "debug").mkdir(parents=True)
        (tree / "target" / gpu_tree.BUILD_FOR).write_text("3\n")   # a red run of PR #3 left it
        said = io.StringIO()
        with contextlib.redirect_stderr(said):
            repo.run()
        self.assertFalse((tree / "target" / "debug").exists())
        self.assertIn("built for PR #3, not #7", said.getvalue())


if __name__ == "__main__":
    unittest.main()
