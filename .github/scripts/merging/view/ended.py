"""A coder that ended and left its pull request a draft (#2754, #3322).

`make queue-quiet` heard a coder through its comments and its pull request
turning ready, and `make coders` counted a draft as running, so a session that
ended on a draft waiting for an answer held its issue unseen (#3299's coder,
2026-12-30: an hour). The routines listing cannot say a session is over, and
#2754's reading of `last_run.finished_at` stayed silent once anyone had
commented, the coder's own stand-down included. A routine's runs can say it
(`RemoteTrigger list_runs`, `worker_status` `idle`):

- only a coder `dispatch/running.py` counts as running, whose pull requests are
  all drafts that have not moved for [`STILL`] and whose routine fired that long
  ago (a long gate run commits nothing for an hour and is `running`, not idle; a
  session just launched is not asked), and whose issue is not waiting for a slot
  nor holding it for a round about to launch ([`running.LAUNCHING`]);
- its runs are read at most once in [`EVERY`] for each pull request, since each
  read is a call. A read that fails says nothing and is made on the next poll;
- one line per head and routine (`ended` in `quiet.json`): a new commit or a
  new launch can be said again. `make coders` reads the same marks ([`waits`]).

The run listing's shape is not documented, so an answer with runs and no
`worker_status` in the newest is said once a watch rather than read as working.
"""

from __future__ import annotations

import re
from datetime import datetime, timedelta, timezone

import ghrest
from dispatch import running

#: How long a draft must have been still, and its coder's routine fired, before the runs are asked.
STILL = timedelta(minutes=10)

#: How often at most one pull request's runs are asked.
EVERY = timedelta(minutes=5)

#: The `worker_status` of a session that is not working.
IDLE = "idle"

#: Kept in `quiet.json`: the most marks told.
KEEP = 40

#: A line of a description that says why it is still a draft.
WHY = re.compile(r"\bdraft\b|\bwait(?:s|ing)\b|\bblocked\b|\bstand(?:s|ing)? down\b|\bnot (?:yet )?ready\b", re.IGNORECASE)

#: Lines that say nothing of why: headings, issue links, comments.
SKIP = re.compile(r"^(?:#|<!--|(?:closes|fixes|resolves|refs)\s+#)", re.IGNORECASE)


def reason(body: str | None) -> str:
    """The first line of a description that says why it is a draft, else its first line of prose."""
    said = [line.replace("**", "").strip().lstrip("->* ").rstrip() for line in (body or "").splitlines()]
    said = [line for line in said if line and not SKIP.match(line)]
    found = next((line for line in said if WHY.search(line)), said[0] if said else "")
    return found[:200] or "its description gives no reason"


def mark(pull: dict, found: dict) -> str:
    return f"{pull.get('number')}@{(pull.get('head') or {}).get('sha', '')}@{found.get('id', '')}"


def waits(found: dict, pulls: list[dict], told: list[str]) -> bool:
    """Whether this routine was told to have ended on the head its draft is on now."""
    return any(mark(p, found) in told for p in running.pulls_for(running.issue(found), pulls))


def status(answer: object) -> str | None:
    """The newest run's `worker_status`; `""` when it has none, `None` when there is no run."""
    rows = answer.get("data", answer.get("runs")) if isinstance(answer, dict) else answer
    rows = [r for r in rows if isinstance(r, dict)] if isinstance(rows, list) else []
    if not rows:
        return None
    return str(max(rows, key=lambda r: str(r.get("created_at") or "")).get("worker_status") or "")


def still(pulls: list[dict], asked: dict, now: datetime) -> dict[int, dict]:
    """Per issue, its draft pull request to ask about: ours, all drafts, still, and not asked lately."""
    found = {}
    for pull in pulls:
        match = running.BRANCH.match(str((pull.get("head") or {}).get("ref", "")))
        if not match or not ghrest.can_push(pull):  # a fork's description is not quoted
            continue
        issue, number = int(match.group(1)), pull.get("number")
        moved = running.when(pull.get("updated_at"))
        if (all(p.get("draft") for p in running.pulls_for(issue, pulls)) and moved and now - moved >= STILL
                and (number not in asked or now - asked[number] >= EVERY)):
            found[issue] = pull
    return found


def lines(prefix: str, pulls: list[dict], fx, asked: dict, told: list[str],
          now: datetime | None = None) -> tuple[list[str], list[str]]:
    """The lines to say and the updated `told`. `fx` carries `coders()`, `runs(routine id)`,
    `waiting()`, `thread(issue)` and `blockers(issue)`, each `None` unread. `asked`
    (pull request -> when) is updated for each one that got an answer."""
    now, said, told = now or datetime.now(timezone.utc), [], list(told)
    drafts = still(pulls, asked, now)
    if not drafts:
        return said, told
    routines, waiting = fx.coders(), fx.waiting()
    if routines is None or waiting is None:
        return said, told
    unused = lambda *_: None  # read only for an issue with no open pull request
    github = running.GitHub(pulls=pulls, blockers=fx.blockers, comments=fx.thread, issue=unused,
                            open_issues=unused, now=now, closed=unused)
    for found in running.newest(routines, 0):
        issue, fired = running.issue(found), running.fired_at(found)
        pull = drafts.get(issue)
        if pull is None or issue in waiting or fired is None or now - fired < STILL or mark(pull, found) in told:
            continue
        placed, why = running.state(found, github)
        if placed == "unknown":
            continue
        if why == running.DRAFTED:
            answer = fx.runs(found.get("id"))
            if answer is None:
                continue
            worker = status(answer)
            if worker == IDLE:
                told.append(mark(pull, found))
                said.append(f"{prefix} #{pull['number']}: its coder ended and the pull request is still a draft:"
                            f" {reason(pull.get('body'))}")
            elif worker == "" and "shape" not in asked:
                asked["shape"] = now
                said.append(f"{prefix} #{pull['number']}: `list_runs` gave no `worker_status`, so a coder that ended"
                            " on a draft cannot be told: fix `merging/view/ended.py`.")
        asked[pull["number"]] = now
    return said, told[-KEEP:]
