"""The newest `Brief` comment on an issue (#1569).

A coder's brief is a comment on its issue whose first line is `Brief` (#910);
a later one supersedes an earlier one, so the newest wins.

The repository is public, so a comment that starts with `Brief` from someone
who cannot push is not a brief: the coder would follow it, so the launch is
refused instead.
"""

from __future__ import annotations

import re

import ghrest
from dispatch import model

#: Who may brief a coder: people who can push to the repository, the one
#: definition the merge path's review gate reads too (#1764).
TRUSTED = ghrest.TRUSTED

#: Stage labels: `planning` and `human` mean *not yet* (CLAUDE.md).
STOPS = {"planning", "human"}

FIRST_LINE = re.compile(r"^\W*Brief\b")


class Refused(ValueError):
    """Why this issue cannot be launched; said to the operator as is."""


def is_brief(body: str) -> bool:
    lines = [line for line in (body or "").splitlines() if line.strip()]
    return bool(lines) and bool(FIRST_LINE.match(lines[0]))


def newest(comments: list[dict]) -> dict | None:
    """The newest comment that is a brief, by creation time."""
    briefs = [c for c in comments if is_brief(c.get("body", ""))]
    return max(briefs, key=lambda c: c.get("created_at", ""), default=None)


def read(issue: dict, comments: list[dict], force: bool = False) -> dict:
    """The brief to launch on, or [`Refused`] saying why not: a `Model:` line naming no
    model or two model labels, and a documentation-only issue unless `force` (`model.stop`, #2630), too, so a
    launch is refused before it waits in the line."""
    number = issue.get("number")
    if "pull_request" in issue:
        raise Refused(f"#{number} is a pull request; brief its issue")
    if issue.get("state") != "open":
        raise Refused(f"#{number} is {issue.get('state')}; a coder works an open issue")
    stops = STOPS & {label.get("name") for label in issue.get("labels") or []}
    if stops:
        raise Refused(f"#{number} is labelled {', '.join(sorted(stops))}: not startable (CLAUDE.md, stage labels)")
    try:
        model.asked(issue)
        model.labelled(issue)
    except ValueError as why:
        raise Refused(f"#{number}: {why}") from None
    if not force and (why := model.stop(issue)):
        raise Refused(f"#{number} is not a coder's: {why}")
    brief = newest(comments)
    if brief is None:
        raise Refused(f"#{number} has no comment starting with `Brief` (issue-batch, the brief template)")
    if not ghrest.can_push(brief):
        who = (brief.get("user") or {}).get("login", "?")
        raise Refused(f"the newest brief on #{number} is by {who}, who cannot push here; "
                      "post the brief again yourself")
    return brief
