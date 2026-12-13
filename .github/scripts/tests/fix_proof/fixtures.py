"""A throwaway repository holding a bug, its fix and the fix's test, in Python.

The merge base has `calc.add` subtracting; the head fixes it (or not) and adds a
test under `.github/scripts/tests/`, the tree `make scripts` runs. Python, so a
test of the whole check runs in a second with no cargo.
"""

from __future__ import annotations

import subprocess
import tempfile
from pathlib import Path

BUGGY = "def add(a, b):\n    return a - b\n"
FIXED = "def add(a, b):\n    return a + b\n"

#: A test that fails on the bug: it proves the fix.
PROVES = """import unittest
from calc import add


class Add(unittest.TestCase):
    def test_adds(self):
        self.assertEqual(add(2, 3), 5)
"""

#: A test that passes on the bug too: it proves nothing (adding zero).
PROVES_NOTHING = PROVES.replace("add(2, 3), 5", "add(2, 0), 2")


def _git(repo: Path, *args: str) -> str:
    return subprocess.run(["git", *args], cwd=repo, check=True, capture_output=True, text=True).stdout.strip()


def repo(test: str, fix: str = FIXED) -> tuple[tempfile.TemporaryDirectory, Path, str, str]:
    """`(the directory to keep alive, the repository, merge base, head)`."""
    keep = tempfile.TemporaryDirectory()
    root = Path(keep.name)
    _git(root, "init", "-q", "-b", "main")
    _git(root, "config", "user.email", "t@example.com")
    _git(root, "config", "user.name", "t")
    scripts = root / ".github" / "scripts"
    (scripts / "tests").mkdir(parents=True)
    (scripts / "tests" / "__init__.py").write_text("")
    (scripts / "calc.py").write_text(BUGGY)
    _git(root, "add", "-A")
    _git(root, "commit", "-q", "-m", "base")
    base = _git(root, "rev-parse", "HEAD")
    (scripts / "calc.py").write_text(fix)
    (scripts / "tests" / "test_calc.py").write_text(test)
    _git(root, "add", "-A")
    _git(root, "commit", "-q", "-m", "fix")
    return keep, root, base, _git(root, "rev-parse", "HEAD")
