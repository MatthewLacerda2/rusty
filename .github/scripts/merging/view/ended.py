"""A coder that ended and left its pull request a draft with no word (#2754).

`make queue-quiet` heard a coder only through its comments and its pull request
turning ready, so a session that ended on a draft and said nothing (a round
that ran `make quick-gates`, pushed and left the ready flip to someone else)
sat unseen until someone read the routine's run log. The routines listing
carries each run's `last_run.finished_at`, and a poll finds the case from it:

- the issue's newest coder routine has a run that finished at least [`GRACE`]
  ago (`dispatch/running.py`: the listing cannot tell a finished coder from one
  waiting on a background command, which wakes and pushes, so a pull request
  updated after the run finished is a coder still working);
- every open pull request for the issue is a draft, and there is one;
- nobody commented on the issue or on a pull request since the run fired: a
  stand-down, a re-brief or a hand-back already said something.

Each finished run is said once (`ended` in `quiet.json`, keyed by pull request
and `finished_at`).
"""

from __future__ import annotations

from datetime import datetime, timedelta, timezone

from dispatch import running

#: How long after a run finished a draft's silence counts, so a coder in its last push is not named.
GRACE = timedelta(minutes=15)

#: Kept in `quiet.json`: the most runs told.
KEEP = 40


def finished(found: dict) -> datetime | None:
    run = found.get("last_run") if isinstance(found.get("last_run"), dict) else {}
    return running.when(run.get("finished_at"))


def lines(prefix: str, routines: list[dict], pulls: list[dict], thread, told: list[str],
          now: datetime | None = None) -> tuple[list[str], list[str]]:
    """The lines to say and the updated `told`. `thread(number)` is an issue or
    pull request's comments (`None` unread, which waits for the next poll)."""
    now, said, told = now or datetime.now(timezone.utc), [], list(told)
    for found in running.newest(routines, 0):
        issue, done, fired = running.issue(found), finished(found), running.fired_at(found)
        if done is None or fired is None or now - done < GRACE:
            continue
        mine = running.pulls_for(issue, pulls)
        if not mine or not all(p.get("draft") for p in mine):
            continue
        if any((running.when(p.get("updated_at")) or done) > done for p in mine):
            continue
        number = mine[0]["number"]
        mark = f"{number}@{done.isoformat()}"
        if mark in told:
            continue
        spoke = False
        for where in (issue, *[p["number"] for p in mine]):
            comments = thread(where)
            if comments is None:
                spoke = True  # unread: the next poll decides
                break
            if any((at := running.when(c.get("created_at"))) and at > fired for c in comments):
                spoke = True
                break
        if spoke:
            continue
        told.append(mark)
        said.append(f"{prefix} #{number}: its coder ended at {done:%Y-%m-%d %H:%M}Z and the pull request is still a draft")
    return said, told[-KEEP:]
