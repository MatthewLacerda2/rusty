"""`make shader-cost`'s command line: which commits it names and measures."""

from __future__ import annotations

import importlib.util
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location(
    "shader_cost_cmd", Path(__file__).resolve().parents[2] / "shader-cost.py")
cmd = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(cmd)


def git(*argv: str, cwd: Path) -> str:
    env = {**os.environ, "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t",
           "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@t"}
    return subprocess.run(["git", *argv], cwd=cwd, env=env, text=True, check=True,
                          capture_output=True).stdout.strip()


class Commits(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.repo = Path(self.dir.name)
        git("init", "-q", "-b", "main", cwd=self.repo)
        git("commit", "-q", "--allow-empty", "-m", "fork point", cwd=self.repo)
        self.fork = git("rev-parse", "HEAD", cwd=self.repo)
        git("checkout", "-q", "-b", "feature", cwd=self.repo)
        git("commit", "-q", "--allow-empty", "-m", "feature", cwd=self.repo)
        git("checkout", "-q", "main", cwd=self.repo)
        git("commit", "-q", "--allow-empty", "-m", "main moved on", cwd=self.repo)
        git("checkout", "-q", "feature", cwd=self.repo)
        self.was = os.getcwd()
        os.chdir(self.repo)

    def tearDown(self):
        os.chdir(self.was)
        self.dir.cleanup()

    def test_the_base_is_the_merge_base_not_the_tip_of_the_ref(self):
        base, head, dirty = cmd.commits("main")
        self.assertEqual(base, self.fork)
        self.assertNotEqual(base, git("rev-parse", "main", cwd=self.repo))
        self.assertEqual(head, git("rev-parse", "HEAD", cwd=self.repo))
        self.assertFalse(dirty)

    def test_head_is_the_worktree_it_was_called_from(self):
        git("checkout", "-q", "main", cwd=self.repo)
        _, head, _ = cmd.commits("HEAD~1")
        self.assertEqual(head, git("rev-parse", "main", cwd=self.repo))

    def test_the_heading_names_both_shas_and_uncommitted_changes(self):
        line = cmd.heading("origin/main", "a" * 40, "b" * 40, True)
        self.assertIn("a" * 12, line)
        self.assertIn("b" * 12, line)
        self.assertIn("merge base of origin/main", line)
        self.assertIn("uncommitted", line)
