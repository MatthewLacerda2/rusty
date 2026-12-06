"""Briefs by the size of the merged pull request (#2716).

Over the 1,000 pull requests merged before 2026-12-04, the share of reviewed
ones read a second time rose with their size: 8% under 200 changed lines, 42%
from 500 to 1,000, 66% past 2,000, where the newest averaged about three
rounds. So an issue that crosses layers is staged when it is written
(`issue-batch`, *An issue that crosses layers is staged*), and this module is
the check afterwards: `make rebriefs --since` prints briefs per issue by size,
and names each briefed issue whose pull request landed past [`STAGED_PAST`].

- A pull request's issue is the number its head branch starts with (`N-slug`,
  the branch name a coder is briefed with); one on any other branch, or whose
  issue was never briefed, cost no coder session and is left out.
- Size is GitHub's additions plus deletions, tests and fixtures included: the
  measure the numbers above were taken in.
- An issue's briefs are all of them, whenever posted: a pull request merged in
  the window was often first briefed before it.
- An issue is one row however many pull requests it merged in the window, their
  lines added: its briefs were spent once (#2697 landed in two, #2698 and #2699).
- A signal, never a gate: it names what to write differently next time.
"""

from __future__ import annotations

import re
from dataclasses import dataclass
from typing import Callable

from ghrest import PER_PAGE

#: Past this many changed lines a briefed issue is named as a candidate for staging.
STAGED_PAST = 2000
#: The buckets below it, each by its upper bound.
BUCKETS = ((500, "up to 500"), (1000, "501-1000"), (STAGED_PAST, f"1001-{STAGED_PAST}"))
OVER = f"over {STAGED_PAST}"
BRANCH = re.compile(r"^(\d+)-")


@dataclass(frozen=True)
class Landed:
    """One briefed issue: the pull requests it merged in the window and their lines, added."""

    issue: int
    pulls: tuple[int, ...]
    lines: int
    briefs: int


def bucket(lines: int) -> str:
    return next((name for bound, name in BUCKETS if lines <= bound), OVER)


def issue_of(pull: dict) -> int | None:
    """The issue a pull request's head branch names, or `None`."""
    match = BRANCH.match((pull.get("head") or {}).get("ref") or "")
    return int(match.group(1)) if match else None


def merged_since(gh: Callable[[str], object], repo: str, since: str) -> list[dict] | None:
    """The pull requests merged at or after `since`; `None` when a page did not come.

    Closed ones come newest-updated first and a merge is an update, so paging
    stops at the first page that ends before `since`.
    """
    found: list[dict] = []
    for page in range(1, 1000):
        pulls = gh(f"repos/{repo}/pulls?state=closed&sort=updated&direction=desc&per_page={PER_PAGE}&page={page}")
        if pulls is None:
            return None
        found += [p for p in pulls if (p.get("merged_at") or "") >= since]
        if len(pulls) < PER_PAGE or pulls[-1].get("updated_at", "") < since:
            break
    return found


def landed(gh: Callable[[str], object], repo: str, pulls: list[dict], briefs: dict[int, int]) -> list[Landed] | None:
    """Each briefed issue among `pulls` with its size, one call per pull request; `None` when one did not come."""
    found: dict[int, dict[int, int]] = {}  # issue -> its pull requests' lines
    for pull in pulls:
        issue = issue_of(pull)
        if issue not in briefs:
            continue
        whole = gh(f"repos/{repo}/pulls/{pull['number']}")
        if whole is None:
            return None
        found.setdefault(issue, {})[pull["number"]] = whole.get("additions", 0) + whole.get("deletions", 0)
    return [Landed(issue, tuple(sorted(sized)), sum(sized.values()), briefs[issue]) for issue, sized in found.items()]


def report(rows: list[Landed]) -> str:
    """Briefs per issue in each size bucket, then the issues past [`STAGED_PAST`]."""
    if not rows:
        return "by size of the merged pull request: no briefed issue's pull request merged in the window"
    lines = [f"by size of the merged pull request (changed lines), {len(rows)} issue{'s' * (len(rows) != 1)}:"]
    for name in (*(name for _, name in BUCKETS), OVER):
        inside = [row.briefs for row in rows if bucket(row.lines) == name]
        each = f", {sum(inside) / len(inside):.2f} briefs each" if inside else ""
        lines.append(f"  {name:<10} {len(inside)}{each}")
    big = sorted((row for row in rows if row.lines > STAGED_PAST), key=lambda row: -row.lines)
    if big:
        named = ", ".join(f"#{r.issue} (PR {', '.join(f'#{n}' for n in r.pulls)}, {r.lines} lines, {r.briefs} briefs)"
                          for r in big)
        lines.append(f"{OVER} lines, each a candidate for staging (issue-batch): {named}")
    return "\n".join(lines)
