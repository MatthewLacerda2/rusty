"""The paths of a PR where a miss would cost most, from the paths it touches (#1569).

`independent-review`, *Level*: every review runs at `medium`, and the prompt
carries these paths as where to look hardest: a miss there would cost every PR
behind it or every game after it. The rule is about what the diff touches, which
is mostly a matter of paths, so it is applied here, the same way every time. The
reviewer still names what a path table cannot see: a stored format changed
through a component's serde fields, say.

The table and the `//! stored-format:` markers it reads with are
`dispatch/sensitive.py`'s, shared with the coder's model picker; this module adds
what only a pull request has: the marker lines its own patches add or remove
([`patch_markers`]), so a PR that brings a new format is listed too.
"""

from __future__ import annotations

import subprocess
from pathlib import Path

from dispatch.sensitive import parse_marker, reasons_for

#: This package, which holds the table: what a stale checkout gets wrong.
HERE = Path(__file__).resolve().parent

#: What decides the focus paths besides this package, relative to it: the module-path
#: mapping a `crates/…` path's row is read through, and the command line.
DECIDERS = ("../modules.py", "../review-level.py")


def stale_copy(rev: str = "origin/main", here: Path = HERE) -> str | None:
    """A warning when this checkout's copy of the package, or of a file in
    [`DECIDERS`], differs from `rev`'s, else `None`. The table and the module paths
    decide the paths, so a copy run from a checkout that was never fast-forwarded
    answers by an old rule (every module read as unmarked once they moved into
    crates) with nothing on stdout to say so. A checkout with no `rev` (a cloud
    session's clone has no `origin/main`) cannot compare, and says so."""
    paths = [".", *(d for d in DECIDERS if (here / d).exists())]
    done = subprocess.run(["git", "diff", "--quiet", rev, "--", *paths],
                          capture_output=True, text=True, check=False, cwd=here)
    if done.returncode == 0:
        return None
    if done.returncode == 1:
        return (f"review-level: this checkout's {here.name}/ or its deciders differ from "
                f"{rev}'s, so the paths may be stale; run it from an up-to-date checkout (git pull)")
    return f"review-level: cannot compare {here.name}/ with {rev}; the paths may be stale"


def patch_markers(files: list[dict]) -> dict[str, str]:
    """`path -> text` for every marker line a PR's patch adds or removes."""
    marked = {}
    for entry in files:
        for line in (entry.get("patch") or "").splitlines():
            if line[:1] in "+-" and (why := parse_marker(line[1:])) is not None:
                marked[entry.get("filename", "")] = why
    return marked


def focus(paths: list[str], marked: dict[str, str] | None = None) -> list[tuple[str, str]]:
    """Every `(reason, path)` where a miss costs most (empty when none match)."""
    return [(why, path) for path in sorted(set(paths)) for why in reasons_for(path, marked)]


def changed_paths(files: list[dict]) -> list[str]:
    """Every path a PR's REST `files` touch: a rename counts both of its names."""
    paths = []
    for entry in files:
        paths.append(entry.get("filename", ""))
        if entry.get("previous_filename"):
            paths.append(entry["previous_filename"])
    return [p for p in paths if p]
