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


class AssemblerMoved(Commits):
    DIR = "crates/render/src/postfx/effects"

    def commit_file(self, name: str) -> str:
        path = self.repo / self.DIR / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("x")
        git("add", "-A", cwd=self.repo)
        git("commit", "-q", "-m", name, cwd=self.repo)
        return self.fork

    def test_a_change_to_the_assembling_rust_moves_them(self):
        for self.DIR in cmd.ASSEMBLERS:
            with self.subTest(folder=self.DIR):
                git("reset", "-q", "--hard", self.fork, cwd=self.repo)
                self.commit_file("assemble.rs")
                self.assertTrue(cmd.assembler_moved(self.fork))

    def test_a_change_to_its_tests_alone_does_not(self):
        self.commit_file("assemble_tests.rs")
        self.assertFalse(cmd.assembler_moved(self.fork))

    def test_no_change_does_not(self):
        self.assertFalse(cmd.assembler_moved(self.fork))

    def test_a_test_by_where_it_is_does_not(self):
        for name in ("pack_tests/lens.rs", "ssr/gpu/packing.rs", "tests/a.rs", "ssr/gpu_fixture.rs"):
            git("reset", "-q", "--hard", self.fork, cwd=self.repo)
            self.commit_file(name)
            self.assertFalse(cmd.assembler_moved(self.fork), name)


class Dirty(Commits):
    def test_an_untracked_wgsl_is_an_uncommitted_change_and_other_files_are_not(self):
        (self.repo / "notes.txt").write_text("x")
        self.assertFalse(cmd.commits("main")[2])
        (self.repo / "new.wgsl").write_text("x")
        self.assertTrue(cmd.commits("main")[2])

    def test_the_heading_says_with_uncommitted_changes(self):
        self.assertIn("(with uncommitted changes)", cmd.heading("main", "a" * 40, "b" * 40, True))
