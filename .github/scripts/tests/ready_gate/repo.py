"""A throwaway branch off a `main` that moved, its full run stamped at `stamped`."""

from __future__ import annotations

import subprocess
import tempfile
import unittest
from pathlib import Path

import gate_plan
import gate_run

from ..gate_plan.fixtures import CI, MEMBERS, RECIPES, SOURCES


def planner(paths: list[str], sha: str, merged: str | None) -> gate_plan.Plan:
    return gate_plan.plan(paths, MEMBERS, CI, sources=SOURCES)


class Branch(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = Path(self.dir.name)
        self.git("init", "-q", "-b", "main")
        self.commit("a.txt", "base")
        self.git("checkout", "-q", "-b", "feature")
        self.stamped = self.commit("crates/physics/src/lib.rs", "feature")
        self.git("checkout", "-q", "main")
        self.commit("crates/core/src/lib.rs", "main moved")
        self.git("update-ref", "refs/remotes/origin/main", "main")
        self.git("checkout", "-q", "feature")

    def git(self, *args: str) -> str:
        env = {"GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t",
               "GIT_COMMITTER_EMAIL": "t@t", "PATH": "/usr/bin:/bin", "HOME": self.dir.name}
        return subprocess.run(["git", *args], cwd=self.root, env=env, check=True,
                              capture_output=True, text=True).stdout.strip()

    def commit(self, name: str, text: str) -> str:
        (self.root / name).parent.mkdir(parents=True, exist_ok=True)
        (self.root / name).write_text(text)
        self.git("add", name)
        self.git("commit", "-q", "-m", text)
        return self.git("rev-parse", "HEAD")

    def asked(self, sha: str | None = None) -> list[str] | None:
        found = gate_run.since_steps(sha or self.stamped, RECIPES, root=self.root, planner=planner)
        return None if found is None else [name for name, _ in found]
