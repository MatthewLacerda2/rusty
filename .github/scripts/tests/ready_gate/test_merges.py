"""A stamp holds across a merge of `main` with no hand edit, and nowhere else."""

from __future__ import annotations

import subprocess
import tempfile
import unittest
from pathlib import Path

from ready_gate import covers


class MergesOfMain(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)
        self.git("init", "-q", "-b", "main")
        self.commit("a.txt", "base")
        self.git("checkout", "-q", "-b", "feature")
        self.stamped = self.commit("b.txt", "feature")
        self.git("checkout", "-q", "main")
        self.commit("c.txt", "main moved")
        self.git("update-ref", "refs/remotes/origin/main", "main")
        self.git("checkout", "-q", "feature")

    def tearDown(self):
        self.dir.cleanup()

    def git(self, *args: str) -> str:
        env = {"GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t",
               "GIT_COMMITTER_EMAIL": "t@t", "PATH": "/usr/bin:/bin", "HOME": self.dir.name}
        return subprocess.run(["git", *args], cwd=self.root, env=env, check=True,
                              capture_output=True, text=True).stdout.strip()

    def commit(self, name: str, text: str) -> str:
        (self.root / name).write_text(text)
        self.git("add", name)
        self.git("commit", "-q", "-m", text)
        return self.git("rev-parse", "HEAD")

    def test_the_same_commit_holds(self):
        self.assertTrue(covers(self.stamped, self.stamped, cwd=self.root))

    def test_a_clean_merge_of_main_holds(self):
        self.git("merge", "-q", "--no-edit", "origin/main")
        self.assertTrue(covers(self.stamped, self.git("rev-parse", "HEAD"), cwd=self.root))

    def test_a_merge_edited_by_hand_does_not(self):
        self.git("merge", "-q", "--no-commit", "origin/main")
        (self.root / "b.txt").write_text("edited in the merge")
        self.git("commit", "-q", "-am", "merge, edited")
        self.assertFalse(covers(self.stamped, self.git("rev-parse", "HEAD"), cwd=self.root))

    def test_a_commit_on_top_does_not(self):
        later = self.commit("d.txt", "more work")
        self.assertFalse(covers(self.stamped, later, cwd=self.root))

    def test_a_merge_of_a_branch_not_in_main_does_not(self):
        self.git("checkout", "-q", "-b", "other", "main~1")
        self.commit("e.txt", "a sibling")
        self.git("checkout", "-q", "feature")
        self.git("merge", "-q", "--no-edit", "other")
        self.assertFalse(covers(self.stamped, self.git("rev-parse", "HEAD"), cwd=self.root))


if __name__ == "__main__":
    unittest.main()
