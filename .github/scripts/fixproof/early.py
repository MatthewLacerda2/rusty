"""The word `make gates` says on a bug's branch that holds no test to run.

The check is a CI job, so a coder heard of a missing test only after readying,
a review and a GPU run (#3102). Which tests would run is read from git alone, so
this says it in seconds and builds nothing. It only says: the gate stays CI's.
"""

from __future__ import annotations

import re
from pathlib import Path
from typing import Callable

from fixproof import NO_TESTS, decide, move_out, picked, tree

Git = Callable[[list[str], Path], tuple[int, str]]


def word(git: Git, root: Path, labels_of: Callable[[int], list[str] | None]) -> str | None:
    """The warning for the branch checked out at `root`, or `None`: not a bug's
    branch (`<issue>-slug`), nothing committed yet, a test that can be run, or
    something (git, the issue's labels) that could not be read."""
    issue = re.match(r"(\d+)-", git(["rev-parse", "--abbrev-ref", "HEAD"], root)[1].strip())
    code, base = git(["merge-base", "origin/main", "HEAD"], root)
    if not issue or code != 0:
        return None
    base = base.strip()
    found = tree.changes(git, root, base, "HEAD")
    if not found or decide.BUG not in (labels_of(int(issue[1])) or []):
        return None
    kinds = picked.test_files(git, root, "HEAD", found)
    files: dict[str, list[str]] = {}
    for path, kind in kinds.items():
        if (root / path).is_file():
            files.setdefault(kind, []).append(path)
    rust, python = picked.selection(git, root, base, "HEAD", files, [])
    if rust or any(python.values()):
        return None
    inline = picked.inline_tests(git, root, base, "HEAD", found, kinds)
    return (f"fix-proof: #{issue[1]} is a bug and no committed test of this branch can be run without the fix, "
            f"so CI will refuse it: {move_out(inline) if inline else NO_TESTS}")
