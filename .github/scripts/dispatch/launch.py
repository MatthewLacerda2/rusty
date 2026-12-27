"""Creating a coder's routine, shared by `make coder` and the line `make coders` launches.

Both launch the same way (#2382): the routine [`create`] makes is the one
`dispatch/routine.py` builds on the brief `brief.read` checked, in the cloud
environment [`environment_id`] names. What reads GitHub to place a fired coder
([`github`]) is here too, so both count the running coders from one reader.

**Every launch records its model on the issue** ([`record`], #2824): one comment
whose first line is `model.launch_line`, `Launch: <model id> at <effort> (<reason>)`, then
the routine's link (a local coder's `subagent_type`, [`local`], #2891) and the
brief it ran. `make model-report` reads it back, so the script writes it, never a model, and a dry run posts
nothing. A record GitHub refuses is said, and the launch still counts: the
routine exists either way.
"""

from __future__ import annotations

import functools
import json
import subprocess
import sys
from datetime import datetime, timedelta, timezone
from typing import Callable

import ghrest
from dispatch import model, remote, routine, running


#: How far back the listing is read unless a caller's `since` is earlier: every caller asks
#: about recent routines, and the account's list only grows (none can be deleted).
HORIZON = timedelta(days=14)


def routines(call, since: datetime | None = None, now: datetime | None = None) -> list[dict]:
    """The routines made since [`HORIZON`] ago, or since `since` when that is earlier, and no
    older one, however far a page reaches: two listings differ by nothing that is not new
    (`drain.fresh`). A command that lists twice passes both the same `now`, so both have one
    horizon whatever the clock does between them. The routines API answers in pages (`has_more`,
    `next_cursor`), newest `created_at` first, and they are followed through one
    `claude mcp serve` session ([`remote.reuse`]) until a page's newest routine is older than
    that. A page that fails raises, as the first does, and so does an order that is not
    newest-first or a cursor seen before: a partial list would under-count the running coders
    and fail the cap open. A routine with no readable `created_at` never ends the reading, and
    is returned unless it comes after one older than that."""
    horizon = (now or datetime.now(timezone.utc)) - HORIZON
    with remote.reuse(call) as ask:
        return _pages(ask, min(horizon, since) if since else horizon)


def _pages(call, horizon: datetime) -> list[dict]:
    listed: list[dict] = []
    arguments: dict = {"action": "list"}
    seen: set[str] = set()
    last: tuple[datetime, dict] | None = None
    past = False  # at a routine older than the horizon: what follows is older still
    while True:
        status, answer = call(arguments)
        if status != 200 or not isinstance(answer, dict):
            raise remote.RemoteError(f"listing routines answered HTTP {status}: {str(answer)[:300]}")
        page = answer.get("data") or []
        newest = None
        for made in page:
            at = running.when(made.get("created_at"))
            if at is not None and at.tzinfo is not None:
                if last and at > last[0]:
                    raise remote.RemoteError(f"the routines listing is not newest-first: {_named(made)} comes "
                                             f"after {_named(last[1])}; a list cut short would under-count")
                last = at, made
                newest = newest or at
                past = past or at < horizon
            if not past:
                listed.append(made)
        if not answer.get("has_more") or (newest and newest < horizon):
            return listed
        cursor = answer.get("next_cursor")
        if not cursor:
            raise remote.RemoteError("listing routines said more follow but gave no cursor; a partial list would under-count")
        if cursor in seen:
            raise remote.RemoteError(f"listing routines gave the cursor {cursor!r} twice; the listing does not end")
        seen.add(cursor)
        arguments = {"action": "list", "cursor": cursor}


def _named(made: dict) -> str:
    return f"{made.get('name', '?')!r} (created {made.get('created_at')})"


def environment_id(env: dict) -> str:
    """`RUSTY_CLOUD_ENV`, or the project's own environment."""
    return env.get("RUSTY_CLOUD_ENV") or routine.ENVIRONMENT


def github(gh, repository: str, now: datetime) -> running.GitHub:
    """What placing a fired coder reads from GitHub, over REST (#1866): one listing of open
    pull requests, and per issue its comments and, when its pull request is a draft, its
    recorded blockers (#2063), or, when it has no open pull request, whether it is open (one listing of the
    open issues, read at most once; an issue it lacks and a fresh fire is read by itself) and its
    closed pull requests. Those come from one page of the newest closed pull requests,
    read at most once (#1913): a coder's PR closed after its fire is hours old at most."""
    pulls = ghrest.pages(gh, f"repos/{repository}/pulls?state=open")
    if pulls is None:
        raise remote.RemoteError("could not list the open pull requests from GitHub")
    newest_closed = functools.cache(lambda: gh(f"repos/{repository}/pulls?state=closed&sort=updated"
                                               f"&direction=desc&per_page={ghrest.PER_PAGE}"))

    def closed(number: int) -> list | None:
        got = newest_closed()
        return running.pulls_for(number, got) if isinstance(got, list) else None

    @functools.cache
    def open_numbers() -> set[int] | None:
        got = ghrest.pages(gh, f"repos/{repository}/issues?state=open")
        return None if got is None else {i["number"] for i in got if "pull_request" not in i}

    def blockers(number: int) -> list[int] | None:
        got = gh(ghrest.blocked_by(repository, number))
        return ghrest.open_blockers(got) if isinstance(got, list) else None

    return running.GitHub(pulls=pulls, blockers=blockers,
                          comments=lambda n: ghrest.pages(gh, f"repos/{repository}/issues/{n}/comments"),
                          issue=lambda n: gh(f"repos/{repository}/issues/{n}"), open_issues=open_numbers,
                          now=now, closed=closed)


def gh_send(method: str, path: str, payload: dict) -> object:
    """A REST write (`gh api -X METHOD path --input -`); the answer, or `None` when GitHub refused."""
    done = subprocess.run(["gh", "api", "-X", method, path, "--input", "-"], input=json.dumps(payload),
                          capture_output=True, text=True, check=False)
    if done.returncode != 0:
        print(f"coder: {method} {path} failed: {done.stderr.strip()[:300]}", file=sys.stderr)
        return None
    try:
        return json.loads(done.stdout) if done.stdout.strip() else {}
    except ValueError:
        return {}


def record(line: str, made_id: str, brief_url: str) -> str:
    """The `Launch:` comment's body: the machine line `line`, then the routine and the brief."""
    return f"{line}\n\nRoutine: {routine.ROUTINES_URL}{made_id}\nBrief: {brief_url}\n"


def launch_line_or_say(picked: model.Choice, say: Callable[[str], None]) -> str | None:
    """[`model.launch_line`], which reads the effort from the settings file, or `None` after saying why
    it could not be read: a launch that cannot name its effort launches nothing, so it is read before
    anything is created or printed."""
    try:
        return model.launch_line(picked)
    except (OSError, ValueError) as error:
        say(f"cannot read the effort {picked.model} runs at from {model.SETTINGS}: {error}; nothing was launched")
        return None


def local(number: int, issue: dict, found: dict, repository: str, dry: bool, say: Callable[[str], None],
          force: bool = False, send: Callable[[str, str, dict], object] = gh_send) -> int:
    """Name the local coder for #`number` on the brief `found` (#2891): print the `Agent` tool's
    `subagent_type` pinned to the model `model.choose` picks, and record the launch on the issue
    as a cloud one is, `Local:` where that says `Routine:`. No routine, slot or line: the
    orchestrator dispatches the agent and counts the local limit itself. `dry` records nothing."""
    picked = model.choose(issue, force=force, brief=found.get("body") or "")
    name = model.CODERS[picked.model]
    if (line := launch_line_or_say(picked, say)) is None:
        return 2
    print(f"subagent_type: {name} ({picked.why})")
    if dry:
        say(f"dry run: nothing recorded; it would run on {picked.model} at {model.effort_of(picked.model)}, "
            f"{picked.why} (brief {found.get('html_url', '')})")
        return 0
    body = f"{line}\n\nLocal: the `Agent` tool's `{name}`\nBrief: {found.get('html_url', '')}\n"
    if send("POST", f"repos/{repository}/issues/{number}/comments", {"body": body}) is None:
        say(f"the `Launch:` record on #{number} was refused; post it by hand: {line}")
    return 0


def trigger_id(answer: object) -> str | None:
    if not isinstance(answer, dict):
        return None
    return (answer.get("trigger") or answer).get("id")


def taken(number: int, made: dict) -> str:
    """Why a launch is refused: a routine for #`number` already holds this brief."""
    return (f"#{number} was launched on this brief already (routine {made.get('id', '?')}, created "
            f"{made.get('created_at', '?')}): {routine.ROUTINES_URL}{made.get('id', '')}; --force launches anyway")


def create(number: int, issue: dict, found: dict, listed: list[dict], call, repository: str,
           clock: Callable[[], datetime], env: dict, dry: bool, say: Callable[[str], None],
           force: bool = False, send: Callable[[str, str, dict], object] = gh_send) -> int:
    """Create (or, `dry`, print) the routine for #`number` on the brief `found`, on the model
    `model.choose` picks from the issue (#2824; `force`, `make coder --force`, is its rule 4 too)
    and recorded on it through `send` ([`record`]): 0 when made or printed, 2 when
    claude.ai failed or when a routine in `listed` was already made on this very brief
    ([`routine.on_brief`]; `force` launches anyway, for a session that died on a brief still
    current).

    The fire time is taken from `clock` here, as the create is made, never from a time the
    command read at its start (the review of #2393): `routine.fire_time` leaves as little as a
    minute, and a wait on the line's lock, a re-listing or the creates before this one in a pass
    can spend it, and the API refuses a fire time already past."""
    if not force and (made := routine.on_brief(listed, number, found.get("html_url", ""))):
        say(taken(number, made))
        return 2
    env_id = environment_id(env)
    picked = model.choose(issue, force=force, brief=found.get("body") or "")
    if (line := launch_line_or_say(picked, say)) is None:
        return 2
    made = routine.body(number, issue.get("title", ""), found.get("html_url", ""), env_id, repository, clock(),
                        model=picked.model)
    if dry:
        print(json.dumps(made, indent=2))
        say(f"dry run: nothing created; it would run on {picked.model} at {model.effort_of(picked.model)}, "
            f"{picked.why} (brief {found.get('html_url', '')})")
        return 0
    status, answer = call({"action": "create", "body": made})
    made_id = trigger_id(answer)
    if status not in (200, 201) or not made_id:
        say(f"creating the routine answered HTTP {status}: {str(answer)[:500]}")
        return 2
    print(f"coder: #{number} on {picked.model} ({picked.why}), starts at {made['run_once_at']} "
          f"(brief {found.get('html_url', '')})")
    print(f"coder: routine {made_id}: {routine.ROUTINES_URL}{made_id} (its run links the session)")
    if send("POST", f"repos/{repository}/issues/{number}/comments",
            {"body": record(line, made_id, found.get("html_url", ""))}) is None:
        say(f"launched, but the `Launch:` record on #{number} was refused; post it by hand: {line}")
    return 0
