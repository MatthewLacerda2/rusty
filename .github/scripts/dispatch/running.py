"""How many cloud coders are running, and whether one more may start (#1856).

The operator set the limit on 2026-11-05: **at most [`LIMIT`] cloud coders at
once** (CLAUDE.md, *Coding parallelises; merging does not*). Review, not coder
count, was a batch's bottleneck, so a sixth coder only queues more diffs for
one orchestrator to read.

**The routines API cannot tell a working coder from a finished one** (#1866).
A one-off routine not fired yet shows `enabled` true, no `ended_reason` and no
`last_run`. Once fired, its `last_run.status` reads `SUCCEEDED` with a
`finished_at` whenever the session ends a turn, and a coder waiting on a
background command (a dispatched mutation run) ends its turn and wakes later:
on 2026-11-07, within the hour #1856's gate merged, #1844's and #1714's coders
read `ended` while working, so with five coders running the gate saw two. The
session listing doesn't help: a finished coder and a waiting one both show
`status: active`, `worker_status: idle`.

**So a fired coder is placed from GitHub**, since a coder's session ends when
its pull request is ready (`cloud-brief.md`). For each issue's newest
`rusty #N` routine:

- not fired yet → running;
- fired, and its fire time cannot be read → *unknown*: named, not counted;
- fired, and an open pull request for N (its branch `N-…`, CLAUDE.md *Branch
  naming*) is ready → running, *in review* ([`REVIEWING`]), until it is given
  the go-ahead ([`queued`]): the `queue` label, or a newest review record (a
  comment `merging/verdict/reviewed.py` takes, by someone who can push) with a
  `Verdict: queue` line, #2628's machine line (#2017, #2630); a fresh round brief
  (below) holds its slot even then, since a handed-back ready pull request needs one. A record that
  sends it back (`Verdict: round`, or none) keeps the slot, since its round
  relaunches the coder; before #2630 any record freed it, and the round then
  found the cap full. On 2026-11-10 the slot
  freed at ready went to a new issue twice (#2009, #2015), and the review then
  sent each PR back with no slot for its re-brief; most reviews send a PR back
  (48 of 57 re-briefs that batch), and a re-brief finishes something nearly
  done. The re-brief takes exactly the held slot, since the issue being
  launched is never counted;
- fired, and N's pull request is a draft, **or** N has no open pull request,
  the issue is still open and the fire is under [`FIRST_PUSH`] old (a coder
  that has not opened its PR yet) → running, unless a `Brief` on N from someone
  who can push (`ghrest.can_push`) is newer than the fire. The orchestrator
  posts a re-brief, then launches, so a newer brief is a hand-back waiting for
  its relaunch, with no coder on it;
- fired, N's issue open, and that newer `Brief` has a `Round:` line and is under
  [`ROUND_HOLD`] old → running ([`LAUNCHING`], #3165): the shepherd posts the brief
  a minute or two before it launches, and a `make coders` pass in between would give
  the round's slot to the line. Past [`ROUND_HOLD`] it has no coder, so a shepherd
  that died holds nothing. A first brief (no `Round:` line) holds nothing. The hold is
  against first launches only: a round's launch counts no other round's (`drain.claims`);
- fired, N's pull request a draft, and N blocked by an open issue M on GitHub
  (its native `Blocked by`, `ghrest.blocked_by`) → ended, and said
  ([`BLOCKED`] `#M`, #2063): a coder that finished and parked its draft on a
  blocker has stopped, and takes no review until M lands. On 2026-11-11 the
  showroom coder (#2031) parked PR #2055 as "Draft: blocked by #2053" and kept
  its slot, so two launches (#2053 itself, and #2054) were refused with four
  coders really working and went out with `--over-limit`. A blocker that is
  closed blocks nothing, and a draft with no open blocker still counts;
- fired, no open pull request, the issue open, and a pull request for N
  merged or closed after the fire → ended (#1913). A PR that says `Refs #N`
  leaves its issue open: on 2026-11-08 #1684's PR #1903 merged at ≈05:40Z and
  its coder still held a slot until 06:50Z, refusing two re-briefs with four
  coders really running. A pull request closed *before* the fire is an earlier
  round's, so it says nothing about this coder;
- fired, no open pull request, and a stand-down comment (`merging/view/standing.py`'s
  `Standing down`) from someone who can push, newer than the fire and than any
  `Brief` → ended, and said ([`STOOD_DOWN`], #2857): a coder that stood down at once
  (its brief asked for a plan, or a blocker is open) has stopped, and held its slot
  until [`FIRST_PUSH`] passed. A stand-down from an earlier round is older than the
  fire and says nothing;
- fired, no open pull request, none closed since the fire, the issue open and
  the fire [`FIRST_PUSH`] old or more → ended, and said (`STALE`): a coder
  that stood down or stalled before its first push, or one whose merged pull
  request is past the one page of closed ones read ([`GitHub.closed`]);
- fired, no open pull request, and the issue closed (merged) → ended.

Whether the issue is open comes from **one listing of the open issues** (`GitHub.open_issues`,
read at most once a pass), never one read per coder: a number missing from it is closed once
the fire is [`FIRST_PUSH`] old, while a younger fire is read by itself, since the listing lags
a just-filed issue. A listing that cannot be read leaves those coders *unknown*.

A stalled coder (draft, no newer brief, no open blocker) counts until the orchestrator deals
with it, which is the right pressure; the refusal names every counted routine
and when it fired, and `--over-limit` launches anyway. The routines listing reads
back [`launch.HORIZON`] (`launch.routines`), so a coder is seen however many newer
routines the account holds, and one made longer ago than that is no longer counted.

A re-brief is not one more coder: the issue being launched is left out of
the count, so its own earlier routine never blocks it.
"""

from __future__ import annotations

import re
from dataclasses import dataclass
from datetime import datetime, timedelta
from typing import Callable

import ghrest
from dispatch import brief, routine
from merging.verdict import reviewed
from merging.view import standing
from merging.watch import board

#: The most cloud coders at once (the operator, 2026-11-05); `dispatch/cap.py` sets a lower
#: cap without a code change (#2630).
LIMIT = 5

#: The label and the review record's verdict that give a ready pull request the go-ahead.
QUEUE = "queue"
VERDICT_QUEUE = re.compile(r"^[ \t]*Verdict:[ \t]*queue\b", re.IGNORECASE | re.MULTILINE)

#: How long a fired coder may go without an open pull request and still count: a
#: coder opens its draft on its first commit (`cloud-brief.md`, *Protocol*), well
#: inside this. Past it, a fired coder with no PR on an open issue has ended or
#: stalled, and counting it would hold a slot forever (#1866's review).
FIRST_PUSH = timedelta(hours=2)
STALE = "no PR in 2 h: ended or stalled"
#: Why a fired coder with no pull request is not counted once it has said `Standing down` (#2857).
STOOD_DOWN = "stood down before its first push"
#: Why a fired coder whose pull request is a draft counts.
DRAFTED = "draft pull request"
#: Why a ready pull request with no review record still counts (#2017).
REVIEWING = "in review"
#: How long a round's brief holds its issue's slot for the launch that follows it, and why it counts (#3165).
ROUND_HOLD = timedelta(minutes=10)
LAUNCHING = "its round is about to launch"
#: Why a fired coder's draft on a blocked issue is not counted (#2063); `#M…` follows.
BLOCKED = "draft blocked by"

ISSUE = re.compile(re.escape(routine.NAME_PREFIX) + r"(\d+)\b")
BRANCH = re.compile(r"^(\d+)-")


@dataclass
class GitHub:
    """What placing a fired coder reads: the open pull requests, per issue its comments,
    itself and its closed pull requests, the open issues as one listing, and the time now (to age a fire against
    [`FIRST_PUSH`]). `closed` is read only for an issue with no open pull request; the
    caller may answer it from one page of the newest closed pull requests (#1913)."""

    pulls: list[dict]
    #: An issue's open blockers by number (`ghrest.open_blockers`), `None` when unreadable;
    #: read only for an issue whose pull request is a draft (#2063).
    blockers: Callable[[int], list[int] | None]
    comments: Callable[[int], list | None]
    issue: Callable[[int], dict | None]
    #: The numbers of the open issues, read once per pass and only when asked, pull requests
    #: left out; `None` when the listing cannot be read.
    open_issues: Callable[[], set[int] | None]
    now: datetime
    closed: Callable[[int], list | None]


def issue(found: dict) -> int | None:
    """The issue a coder routine is for, from its name; `None` for any other routine."""
    match = ISSUE.match(str(found.get("name", "")))
    return int(match.group(1)) if match else None


def fired(found: dict) -> bool:
    return bool(found.get("last_run") or found.get("last_fired_at") or found.get("ended_reason"))


def fired_at(found: dict) -> datetime | None:
    """When the routine fired, or `None` when the listing doesn't say."""
    run = found.get("last_run") if isinstance(found.get("last_run"), dict) else {}
    return when(run.get("fired_at") or found.get("last_fired_at"))


def when(stamp: object) -> datetime | None:
    try:
        return datetime.fromisoformat(str(stamp).replace("Z", "+00:00")) if stamp else None
    except ValueError:
        return None


def pulls_for(number: int, pulls: list[dict]) -> list[dict]:
    """The open pull requests whose branch is `number-…`."""
    return [p for p in pulls if (m := BRANCH.match(str((p.get("head") or {}).get("ref", ""))))
            and int(m.group(1)) == number]


def closed_since(pulls: list[dict], since: datetime) -> dict | None:
    """The newest of `pulls` closed (merged or not) after `since`, or `None`."""
    after = [p for p in pulls if (at := when(p.get("closed_at"))) is not None and at > since]
    return max(after, key=lambda p: when(p["closed_at"]), default=None)


def rebriefed(comments: list[dict], since: datetime, now: datetime) -> tuple[str, str] | None:
    """Where a `Brief` from someone who can push, posted after `since`, leaves the coder:
    running for [`ROUND_HOLD`] when it has a `Round:` line, else ended; `None` without one."""
    found = brief.newest([c for c in comments if ghrest.can_push(c)])
    posted = when(found.get("created_at")) if found else None
    if posted is None or posted <= since:
        return None
    if brief.ROUND.search(found.get("body") or "") and now - posted < ROUND_HOLD:
        return "running", LAUNCHING
    return "ended", "a newer brief waits for its relaunch"


def stood_down(comments: list[dict], since: datetime) -> bool:
    """Whether someone who can push posted a stand-down ([`standing.is_standing_down`], the one
    definition of its wording) after `since`: the coder ended before its first push (#2857)."""
    return any(ghrest.can_push(c) and standing.is_standing_down(c) and (at := when(c.get("created_at"))) is not None
               and at > since for c in comments)


def state(found: dict, github: GitHub) -> tuple[str, str]:
    """`running`, `ended` or `unknown`, and why, for one issue's newest coder routine."""
    if not fired(found):
        return ("running", "not fired") if found.get("enabled") else ("ended", "disabled")
    since = fired_at(found)
    if since is None:
        return "unknown", "fired, no fire time listed"
    number = issue(found)
    mine = pulls_for(number, github.pulls)
    ready = bool(mine) and not any(p.get("draft") for p in mine)
    if ready and (placed := in_review(mine, github))[0] != "ended":
        return placed
    if not mine:
        opened = issue_open(number, since, github)
        if opened is None:
            return "unknown", f"could not read #{number}"
        if not opened:
            return "ended", f"#{number} is closed"
        shut = github.closed(number)
        if shut is None:
            return "unknown", f"could not read #{number}'s closed pull requests"
        if (done := closed_since(shut, since)) is not None:
            return "ended", "its pull request merged" if done.get("merged_at") else "its pull request closed"
    comments = github.comments(number)
    if comments is None:
        return "unknown", f"could not read #{number}'s comments"
    again = rebriefed(comments, since, github.now)
    if ready:  # queued: only a round about to launch still holds its slot
        return again if again and again[1] == LAUNCHING else placed
    if again:
        return again
    if not mine:
        if stood_down(comments, since):
            return "ended", STOOD_DOWN
        if github.now - since >= FIRST_PUSH:
            return "ended", STALE
    if mine:
        blocked = github.blockers(number)
        if blocked is None:
            return "unknown", f"could not read #{number}'s blockers"
        if blocked:
            return "ended", f"{BLOCKED} " + ", ".join(f"#{b}" for b in blocked)
    return "running", DRAFTED if mine else "no pull request yet"


def issue_open(number: int, since: datetime, github: GitHub) -> bool | None:
    """Whether issue `number` is open, `None` when unreadable. The open-issues listing answers
    it: a number in it is open, and one missing is closed once the fire is [`FIRST_PUSH`] old or
    more. A younger fire may name an issue GitHub's listing lags behind, so it is read by itself."""
    listed = github.open_issues()
    if listed is None:
        return None
    if number in listed:
        return True
    if github.now - since >= FIRST_PUSH:
        return False
    got = github.issue(number)
    return None if got is None else got.get("state") == "open"


def in_review(ready: list[dict], github: GitHub) -> tuple[str, str]:
    """A fired coder whose pull requests are all ready: running while one has no go-ahead
    ([`queued`]), since the review most often sends it back to its coder (#2017)."""
    for pull in ready:
        if QUEUE in board.names(pull.get("labels")):
            continue
        comments = github.comments(pull.get("number"))
        if comments is None:
            return "unknown", f"could not read #{pull.get('number')}'s comments"
        if not queued(comments):
            return "running", REVIEWING
    return "ended", "its pull request is ready and queued"


def queued(comments: list[dict]) -> bool:
    """Whether the newest review record by someone who can push says `Verdict: queue`."""
    records = [c for c in comments if ghrest.can_push(c) and reviewed.decides(c.get("body") or "")]
    newest = max(records, key=lambda c: c.get("created_at") or "", default=None)
    return bool(newest and VERDICT_QUEUE.search(newest.get("body") or ""))


def newest(routines: list[dict], launching: int) -> list[dict]:
    """Each issue's newest coder routine, leaving out `launching` (a re-brief)."""
    latest: dict[int, dict] = {}
    for found in routines:
        number = issue(found)
        if number is None or number == launching:
            continue
        if number not in latest or found.get("created_at", "") > latest[number].get("created_at", ""):
            latest[number] = found
    return list(latest.values())


def placements(routines: list[dict], launching: int, github: GitHub) -> list[tuple[dict, str, str]]:
    """Each issue's newest coder routine but `launching`'s, as (routine, placement, why) by [`state`]."""
    return [(found, *state(found, github)) for found in newest(routines, launching)]


def coders(routines: list[dict], launching: int,
           github: GitHub) -> tuple[list[tuple[dict, str]], list[tuple[dict, str, str]]]:
    """The coder routines that count, as (routine, why), and the uncounted ones worth saying,
    as (routine, placement, why): those that cannot be placed, those [`STALE`] past
    [`FIRST_PUSH`], and drafts parked on an open blocker ([`BLOCKED`])."""
    counted, noted = [], []
    for found, placed, why in placements(routines, launching, github):
        if placed == "running":
            counted.append((found, why))
        elif named(placed, why):
            noted.append((found, placed, why))
    return counted, noted


def named(placed: str, why: str) -> bool:
    """Whether an uncounted coder is worth saying: one that cannot be placed, one [`STALE`], one
    parked on a blocker ([`BLOCKED`]). `make coder` and `make coders` both name these."""
    return placed == "unknown" or why in (STALE, STOOD_DOWN) or why.startswith(BLOCKED)


def describe(found: dict, why: str = "") -> str:
    """One counted coder for the refusal: its name, when it fired or fires, `in review`
    for a ready pull request still waiting on its go-ahead ([`REVIEWING`], [`queued`]) and
    [`LAUNCHING`] for a slot a round's brief holds."""
    since = fired_at(found)
    told = f"fired {since:%Y-%m-%dT%H:%M}Z" if since and fired(found) else f"fires {found.get('run_once_at', '?')}"
    if why in (REVIEWING, LAUNCHING):
        told += f", {why}"
    return f"{found.get('name', '?')} ({told})"
