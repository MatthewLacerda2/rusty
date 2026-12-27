#!/usr/bin/env python3
"""`coder.py N [--dry-run] [--no-wait] [--over-limit] [--force] [--local]` — start the cloud coder for issue #N (#1569).

`make coder ISSUE=N` is this. It reads the newest comment on #N whose first line
is `Brief`, and creates a one-off routine that starts a cloud session on it a
minute or two later, with a prompt
that points the coder at `cloud-brief.md` and at the URL of the exact comment
checked here, so a comment posted after the launch cannot stand in for it
(`dispatch/routine.py` has the body and why each field is what it is). Running
it again for the same issue is the re-brief launch: the new routine names the
newest `Brief` at that moment.

It refuses, and starts nothing, when the issue is closed, is labelled
`planning` or `human`, has no brief, or has a brief from someone who cannot push
(`dispatch/brief.py`), and when its only kind label is `documentation`, the
orchestrator's to write, unless `--force` (#2630). The coder runs on the model
`dispatch/model.py` picks (#2824): the issue's `Model:` line, else its model label,
else Opus where the issue names a risk, else Haiku for a forced documentation-only
issue, else Sonnet; the launch, and its dry run, say which and why, and a real
launch records it on the issue in a `Launch:` comment. `--local` (#2891) is the
same choice for a branch that needs this machine: after the same refusals it prints
the `subagent_type` of the local coder pinned to that model and posts the record,
and creates no routine, so it reads neither the limit nor the line.
When the cap's count (`dispatch/cap.py`: [`running.LIMIT`], or the lower cap
`make coders ARGS='--cap N'` set, #2630) of coders on other issues are
already waiting to fire or running, it puts the issue in the waiting line
(`dispatch/waiting.py`, #2382) and says how many are ahead; `make coders`
launches it when a slot frees, and `--no-wait` refuses instead. A free slot is
not enough while the line holds others: an issue that is not within the free
slots in the line's order waits too, and says who is ahead, so a hand launch
never jumps a round that has waited an hour (an entry ahead whose issue already
holds a slot, a round replacing its coder, takes none). A round's brief holds its slot against a first
launch, never against another round's: between rounds the line's order decides (#3165). An entry of its own the
line still holds though its routine was made (`drain.launched_since`: a pass that
died before its write) is dropped, said, and not launched again unless
`--over-limit`. It also refuses, exit 2, when a routine for the issue already names
the very brief it would launch on (`routine.on_brief`; the line's drain pass drops an
entry in that case): a second launch is a second session on one branch. `--force`
launches anyway, for a session that died on a brief still current, or a `Round: review` brief the review cap refused
(`stage.REVIEWS`: no round once the pull request has three review records). The decision and the create hold
the line's lock and re-list the routines first, as a `make coders` launch does
(`dispatch/drain.py`) (#1856; a fired one is placed from its pull
request and briefs on GitHub, #1866, `dispatch/running.py` says why; a ready pull
request with no review record yet still holds its slot, named `in review`, #2017, and a draft whose issue has an open
recorded blocker frees it, named `draft blocked by #M`, #2063): a re-brief of an issue is never counted against
itself, and `--over-limit` launches anyway.

The operator asked on 2026-10-29 for a script that starts the coder for an
issue, so spawning one is no work: before it, the orchestrator assembled the
`RemoteTrigger` body by hand from `issue-batch` each time, and the operator
could not launch one without a Claude session.

`--dry-run` prints the routine it would create and creates nothing; at the
limit it says where the issue would wait, writes nothing and takes no lock. Needs the
`claude` CLI signed in to claude.ai (the routines API is reached through
`claude mcp serve`, `dispatch/remote.py`) and `gh`. `RUSTY_CLOUD_ENV`
launches in another cloud environment than `routine.ENVIRONMENT`. Exits 0 on a
launch or a place in the line, 1 on a refusal or a usage
error, 2 when GitHub or claude.ai failed, the line could not be written or its
lock opened (with an empty line and a slot free, a launch goes ahead without the
lock, saying so) (after
a launch too: the next `make coders` then drops the entry by its routine) or
another session held the line past `waiting.WAIT_SECONDS`.
"""

from __future__ import annotations

import contextlib
import json
import os
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

import ghrest
from dispatch import brief, cap, drain, launch, rebriefs, remote, running, stage, waiting

USAGE = "usage: coder.py ISSUE [--dry-run] [--no-wait] [--over-limit] [--force] [--local]"
FLAGS = ("--dry-run", "--no-wait", "--over-limit", "--force", "--local")


def say(message: str) -> None:
    print(f"coder: {message}", file=sys.stderr, flush=True)


def gh_json(path: str) -> object:
    done = subprocess.run(["gh", "api", path], capture_output=True, text=True, check=False)
    if done.returncode != 0:
        return None
    return json.loads(done.stdout)


def past_cap(gh, repository: str, number: int, found: dict) -> str | None:
    """Why a `Round: review` brief is refused: #`number`'s pull request already has [`stage.REVIEWS`]
    review records (the cap, `stage.capped`); `None` for any other brief or a pull request under it."""
    if rebriefs.round_of(found.get("body") or "") != "review":
        return None
    pulls = ghrest.pages(gh, f"repos/{repository}/pulls?state=open")
    for pull in running.pulls_for(number, pulls or []):
        thread = ghrest.pages(gh, f"repos/{repository}/issues/{pull['number']}/comments") or []
        if (seen := stage.reviews(thread)) >= stage.REVIEWS:
            return (f"#{pull['number']} has {seen} reviews on record, the cap ({stage.REVIEWS}): no further round; "
                    "a fresh issue, a new approach or a close is the operator's call; --force launches anyway")
    return None


def counted(listed: list[dict], number: int, reader: running.GitHub) -> list[tuple[dict, str]]:
    """The coders that count against #`number`'s launch; says the uncounted ones worth naming."""
    found, noted = running.coders(listed, number, reader)
    for routine, placed, why in noted:
        name = routine.get("name", "?")
        say(f"cannot tell whether {name} is still running ({why}); not counted" if placed == "unknown"
            else f"{name}: {why}; not counted")
    return found


def full(found: list[tuple[dict, str]], ceiling: int) -> str:
    names = "; ".join(running.describe(routine, why) for routine, why in found)
    bound = (f"the cap is {ceiling} (`make coders ARGS='--cap N'`; the limit is {running.LIMIT})"
             if ceiling < running.LIMIT else f"the limit is {running.LIMIT} (CLAUDE.md)")
    return f"{len(found)} cloud coders already waiting or running, {bound}: {names}"


def wait(line: Path, entries: list[dict], number: int, issue: dict, found: dict, now: datetime, dry: bool,
         why: str, force: bool = False) -> int:
    """Put #`number` in the waiting line `entries` (or, `dry`, say where it would go)."""
    entries, added = waiting.enqueue(entries, number, found, now, issue, force)
    if not dry and (failed := waiting.save(line, entries)):
        say(f"could not write the waiting line {line}: {failed}")
        return 2
    verb = "would wait" if dry else ("waiting" if added else "already waiting")
    say(f"{why}. #{number} {verb} for a slot, {waiting.ahead(entries, number)} ahead: `make coders` "
        "launches it when one frees (ARGS=--no-wait refuses instead, --over-limit launches now)")
    return 0


def turn(entries: list[dict], number: int, issue: dict, found: dict, now: datetime, free: int,
         taken: set[int]) -> str | None:
    """Why #`number` must wait behind the line for one of `free` slots, or `None` when it fits:
    a hand launch is placed in the line as an ask would be (rounds first, then priority, then ask
    time, `waiting.ordered`) and never jumps an entry that order puts ahead of it, but goes before
    a lower-priority one asked earlier. An entry ahead whose issue already holds a slot (`taken`,
    a round replacing its coder) takes none."""
    placed, _ = waiting.enqueue([dict(e) for e in entries], number, found, now, issue)
    ahead = [e for e in waiting.ordered(placed)[:waiting.ahead(placed, number)] if e["issue"] not in taken]
    if len(ahead) < free:
        return None
    names = ", ".join(f"#{e['issue']}" + (" (round)" if e.get("round") else "") for e in ahead)
    return f"{free} free slot(s) and {len(ahead)} ahead in the waiting line: {names}"


def already(entries: list[dict], number: int, found: dict, current: list[dict], dry: bool, line: Path) -> int | None:
    """When #`number`'s entry in the line was launched already (a pass that died before its write),
    drop it, say so and return the status; `None` when it was not."""
    entry = next((e for e in entries if e["issue"] == number), None)
    made = entry and drain.launched_since(current, entry, found)
    if not made:
        return None
    say(f"#{number} was launched from the line already ({made.get('name', '?')}, created "
        f"{made.get('created_at')}); {'would be ' if dry else ''}dropped from the line, not launched "
        "again (--over-limit launches anyway)")
    if not dry and (failed := waiting.save(line, waiting.without(entries, number))):
        say(f"could not write the waiting line {line}: {failed}")
        return 2
    return 0


def decide(argv: list[str], number: int, issue: dict, found: dict, listed: list[dict],
           holding: list[tuple[dict, str]], call, clock, env: dict, line: Path, send=launch.gh_send,
           listed_at: datetime | None = None) -> int:
    """Launch or queue #`number` on what is true now: the line, the cap and the routines read again."""
    dry, now = "--dry-run" in argv, clock()
    entries = waiting.load(line)
    taken = {running.issue(found) for found, _ in holding}
    current = listed if dry else launch.routines(call, running.when(found.get("created_at")), listed_at)
    started = drain.fresh(current, listed) - {number}
    held = {running.issue(made) for made, why in holding if why == running.LAUNCHING} - started
    taken = drain.claims(taken | started, held, waiting.is_round(found))
    if "--over-limit" not in argv and (status := already(entries, number, found, current, dry, line)) is not None:
        return status
    ceiling, ignored = cap.read(line)
    if ignored:
        say(ignored)
    free = ceiling - len(taken)
    if dry:
        say(cap.told(len(taken), ceiling))
    behind = full(holding, ceiling) if free <= 0 else turn(entries, number, issue, found, now, free, taken)
    if behind and "--over-limit" in argv:
        say(f"--over-limit: launching past {behind}")
    elif behind and "--no-wait" in argv:
        raise brief.Refused(behind + ". Launch when one is ready and reviewed, or pass --over-limit")
    elif behind:
        return wait(line, entries, number, issue, found, now, dry, behind, "--force" in argv)
    status = launch.create(number, issue, found, current, call, ghrest.slug(), clock, env, dry, say,
                           force="--force" in argv, send=send)
    if status == 0 and not dry and any(e["issue"] == number for e in entries):
        if failed := waiting.save(line, waiting.without(entries, number)):
            say(f"launched, but could not take #{number} out of the waiting line {line}: {failed}; "
                "the next `make coders` drops it by its routine")
            return 2
    return status


def hold(stack: contextlib.ExitStack, line: Path, number: int, dry: bool) -> None:
    """Take the line's lock in `stack`; with an empty line, a lock that cannot be opened is said
    and gone past, since nothing is queued that could launch twice."""
    if dry:
        return
    try:
        stack.enter_context(waiting.held(line, say))
    except waiting.Unwritable as failed:
        if waiting.load(line):
            raise
        say(f"{failed}; the line is empty, so #{number} goes ahead without its lock")


def main(argv: list[str], gh=gh_json, call=remote.call, now: datetime | None = None,
         env: dict | None = None, line: Path | None = None, clock=None, send=launch.gh_send) -> int:
    args = [a for a in argv if a not in FLAGS]
    if len(args) != 1 or not args[0].lstrip("#").isdigit():
        say(USAGE)
        return 1
    number, dry = int(args[0].lstrip("#")), "--dry-run" in argv
    clock = clock or ((lambda: now) if now else (lambda: datetime.now(timezone.utc)))
    now = clock()
    line = line or waiting.path()
    repository = ghrest.slug()
    issue = gh(f"repos/{repository}/issues/{number}")
    comments = ghrest.pages(gh, f"repos/{repository}/issues/{number}/comments")
    if not isinstance(issue, dict) or comments is None:
        say(f"could not read #{number} from GitHub")
        return 2
    try:
        found = brief.read(issue, comments, force="--force" in argv)
        if "--force" not in argv and (over := past_cap(gh, repository, number, found)):
            raise brief.Refused(over)
        if "--local" in argv:
            return launch.local(number, issue, found, repository, dry, say, "--force" in argv, send)
        listed = launch.routines(call, running.when(found.get("created_at")), now)
        holding = counted(listed, number, launch.github(gh, repository, now))
        # the decision and the create under the line's lock, as `make coders` launches (dispatch/drain.py)
        with contextlib.ExitStack() as stack:
            hold(stack, line, number, dry)
            return decide(argv, number, issue, found, listed, holding, call, clock,
                          os.environ if env is None else env, line, send, now)
    except ValueError as refused:  # brief.Refused, or a brief URL that is not this issue's
        say(f"refused: {refused}")
        return 1
    except remote.RemoteError as failed:  # waiting.Busy and waiting.Unwritable too
        say(str(failed))
        return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
