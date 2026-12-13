#!/usr/bin/env python3
"""`review-level.py N` — the paths of PR #N where a miss costs most (#1569).

`make review-level PR=N` is this. Every review runs at `medium`, so it prints no
level. Its first line names the `subagent_type` to dispatch, the `reviewer` pinned to
the model the coder ran on (#2825, `dispatch/reviewer.py`; Opus without a `Launch:`
record); then a heading line, then each path that falls under the table in
`dispatch/sensitive.py` or a `stored-format` marker (those of `origin/main`'s
tree plus any the PR's patches add, #1966), read from the PR's files on GitHub.
No heading is printed when no path matches. It warns on stderr when this
checkout's `dispatch/` differs from `origin/main`'s. `independent-review` pastes
the output into the reviewer's prompt as where to look hardest.

Exits 0 on success, 2 when the PR could not be read. REST only (`gh api`), so
it runs from a cloud session too.
"""

from __future__ import annotations

import json
import subprocess
import sys

import ghrest
from dispatch import review_level, reviewer, sensitive

USAGE = "usage: review-level.py PR"


def gh_json(path: str) -> object:
    done = subprocess.run(["gh", "api", path], capture_output=True, text=True, check=False)
    if done.returncode != 0:
        return None
    return json.loads(done.stdout)


HEADING = "where a miss costs most:"


def report(decided: list[tuple[str, str]]) -> str:
    """The heading and one line per path; empty when no path matches."""
    if not decided:
        return ""
    return "\n".join([HEADING, *(f"  {why}: {path}" for why, path in decided)])


def main(argv: list[str], gh=gh_json, markers=sensitive.tree_markers,
         stale=review_level.stale_copy) -> int:
    if len(argv) != 1 or not argv[0].lstrip("#").isdigit():
        print(USAGE, file=sys.stderr)
        return 2
    number = int(argv[0].lstrip("#"))
    files = ghrest.pages(gh, f"repos/{ghrest.slug()}/pulls/{number}/files")
    if files is None:
        print(f"review-level: could not read the files of PR #{number}", file=sys.stderr)
        return 2
    rest = gh(f"repos/{ghrest.slug()}/pulls/{number}")
    if not isinstance(rest, dict):
        print(f"review-level: could not read PR #{number}", file=sys.stderr)
        return 2
    picked = reviewer.choose(ghrest.pull(rest), lambda n: ghrest.pages(gh, f"repos/{ghrest.slug()}/issues/{n}/comments"))
    print(f"subagent_type: {reviewer.subagent(picked)} ({picked.why})")
    paths = review_level.changed_paths(files)
    marked = {**markers(), **review_level.patch_markers(files)}
    decided = review_level.focus(paths, marked)
    if (warning := stale()) is not None:
        print(warning, file=sys.stderr)
    if text := report(decided):
        print(text)
    else:
        print(f"review-level: no path of the table or a stored-format marker among the {len(paths)} changed",
              file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
