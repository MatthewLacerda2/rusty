"""Whether a change to nextest's config moves only what it prints, for the gate plan (`gate_plan.py`).

An override of `.config/nextest.toml` whose only keys are `filter` and `success-output` says which
tests' output is shown after they pass. Its filter decides nothing about which tests run or how,
and a new test with a GPU tolerance adds a line to it (`docs/testing.md`, *Which adapters*). So a
change to such a filter, or to comments, plans nothing of its own; the tests the diff adds are in
the plan through the files they live in. Anything else in the file, or a side that cannot be read
or parsed, runs everything. Stdlib only.
"""

from __future__ import annotations

import subprocess
import tomllib
from pathlib import Path

import fuzz_gate

NEXTEST = ".config/nextest.toml"
#: The keys of an override that only prints.
PRINTS = {"filter", "success-output"}
#: What the plan says when it lets the file through.
LET_THROUGH = (f"{NEXTEST} adds no test: only comments, layout or the filter of a `success-output` "
               "override changed, which says what is printed, not what runs")


def what_runs(text: str) -> dict:
    """The config, parsed, with the filter of each override that only prints blanked. An override
    keeps its place and its other keys, so one moved, added or removed still differs."""
    config = tomllib.loads(text)
    for profile in config.get("profile", {}).values():
        for override in profile.get("overrides", []):
            if set(override) == PRINTS and isinstance(override["filter"], str):
                override["filter"] = None  # no TOML value parses to this
    return config


def printed_only(old: str | None, new: str | None) -> bool:
    """Whether two versions of the config run the same tests the same way. An unreadable or
    unparsable version plans everything."""
    if old is None or new is None:
        return False
    try:
        return what_runs(old) == what_runs(new)
    except (tomllib.TOMLDecodeError, AttributeError, TypeError):  # or not the shape of a config
        return False


def printed_change(paths: list[str], against: str | None = None, root: Path = fuzz_gate.ROOT) -> bool:
    """Whether `paths` holds a change to the config that only moves what it prints, from the merge
    base of `origin/main` and `HEAD` (or commit `against`) to the checkout at `root`. False when
    it is not changed, or either version cannot be read."""
    if NEXTEST not in paths:
        return False

    def git(*args: str) -> str | None:
        run = subprocess.run(["git", *args], cwd=root, capture_output=True)
        return run.stdout.decode(errors="replace") if run.returncode == 0 else None

    base = git("rev-parse", "--verify", f"{against}^{{commit}}") if against else git("merge-base", "origin/main", "HEAD")
    if not base or not base.strip():
        return False
    try:
        new = (root / NEXTEST).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError):
        return False
    return printed_only(git("show", f"{base.strip()}:{NEXTEST}"), new)
