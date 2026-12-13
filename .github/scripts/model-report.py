#!/usr/bin/env python3
"""`model-report.py [--since DATE]` — how each model's issues fared in review, by kind (#2826).

`make model-report` is this. It reads every issue comment, the issues' labels
and the pull requests over REST and prints, per model and kind label, the
issues, reviews per issue, rounds that found a `bug`, and pull requests
stopped at the review cap (`dispatch/model_report.py` has the rules and the
checkpoint that marks the kinds to move up a model). `--since` keeps the table to the issues
first launched on or after that date; the checkpoint always counts all of them (`2026-12-01` or `2026-12-01T18:00Z`).

A signal, never a gate: exits 0 with the table, 2 when GitHub could not be read
or the date is not one.
"""

from __future__ import annotations

import sys

import ghrest
from dispatch import model_report
from rebriefs import gh_json, since_of

USAGE = "usage: model-report.py [--since DATE]"


def pulls_since(gh, repo: str, since: str) -> list[dict] | None:
    """Every pull request created at or after `since`, newest first; `None` when a page did not come."""
    found: list[dict] = []
    for page in range(1, 1000):
        batch = gh(f"repos/{repo}/pulls?state=all&sort=created&direction=desc&per_page={ghrest.PER_PAGE}&page={page}")
        if batch is None:
            return None
        found += [p for p in batch if p.get("created_at", "") >= since]
        if len(batch) < ghrest.PER_PAGE or batch[-1].get("created_at", "") < since:
            return found
    return found


def main(argv: list[str], gh=gh_json) -> int:
    since = since_of(argv)
    if since is None:
        print(USAGE, file=sys.stderr)
        return 2
    repo = ghrest.slug()
    comments = ghrest.pages(gh, f"repos/{repo}/issues/comments?sort=created&direction=asc")
    issues = ghrest.pages(gh, f"repos/{repo}/issues?state=all")
    pulls = pulls_since(gh, repo, "")
    if comments is None or issues is None or pulls is None:
        print("model-report: could not read the issues, comments or pull requests from GitHub", file=sys.stderr)
        return 2
    total = model_report.tally(comments, issues, pulls)  # the checkpoint counts every issue since the picker landed
    print(model_report.report(model_report.tally(comments, issues, pulls, since), total))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
