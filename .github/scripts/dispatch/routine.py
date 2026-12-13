"""The one-off routine that starts a cloud coder on its brief (#1569).

What `issue-batch`, *Launching a cloud coder*, had the orchestrator assemble by
hand for every coder, built the same way every time:

- **The prompt is a pointer at one comment** ([`PROMPT`]). The brief is a
  comment on the issue (#910), and the routine never carries its text (it is
  echoed back about three times). It names the URL of the exact comment
  `brief.read` checked, not "the newest `Brief`": the repository is public, the
  routine fires minutes after launch (28 late on 2026-10-29), and in that window
  anyone could post a newer comment starting with `Brief` that the coder would
  follow with push access (PR #1572's review).
- **`run_once_at` is computed**, a minute or two ahead: the API refuses a time
  already past, and `date -d`'s spelling is not portable.
- **The environment is `anthropic_cloud`**, never a `bridge` one (that is this
  machine; #504). The routines API cannot list environments, so its id comes
  from `RUSTY_CLOUD_ENV`, or else from the newest coder routine already made
  (every one of them was made in it, by this rule): see [`environment`].
- **`allowed_tools` includes `ToolSearch`**: the GitHub MCP tools load through
  it without being listed.

The model is `dispatch/model.py`'s choice, passed in; a body on a model or effort
it refuses is never built (`model.launchable`).

A re-brief is the same launch again: a new routine whose prompt names the new
`Brief`. Nothing has to remember the first routine's id; a launch on a brief a
routine already names is the one refused ([`on_brief`]).
"""

from __future__ import annotations

import re
import uuid
from datetime import datetime, timedelta, timezone

from dispatch.model import MODEL, launchable

PROMPT = ("Read `.claude/skills/issue-batch/cloud-brief.md` and follow it.\n"
          "Issue(s): #{number}. Your brief is the comment at {brief}; read it there, not the newest `Brief`.")

ALLOWED_TOOLS = ["Bash", "Read", "Write", "Edit", "Glob", "Grep", "Skill", "TodoWrite", "ToolSearch", "WebFetch"]

#: Every coder routine's name starts with this, then the issue (`rusty #1569 …`).
NAME_PREFIX = "rusty #"
NAME_LENGTH = 60

#: Whose routines show the cloud environment. The API lists only the account's 20
#: newest and offers no paging that works, so on 2026-11-02 scorsese's filled the
#: list and `make coder` refused here. Both projects use one `anthropic_cloud`
#: environment, and both name a routine this way, so either answers.
ENVIRONMENT_FROM = (NAME_PREFIX, "scorsese #")

#: How far ahead the routine fires; the API refuses a time already past.
LEAD = timedelta(minutes=2)

ROUTINES_URL = "https://claude.ai/code/routines/"


def fire_time(now: datetime) -> str:
    """`now` plus [`LEAD`], down to the minute, as the RFC 3339 UTC the API takes."""
    at = (now.astimezone(timezone.utc) + LEAD).replace(second=0, microsecond=0)
    return at.strftime("%Y-%m-%dT%H:%M:00Z")


def name(number: int, title: str) -> str:
    """`rusty #N <title>`, cut at a word to [`NAME_LENGTH`]."""
    full = f"{NAME_PREFIX}{number} {' '.join(title.split())}"
    if len(full) <= NAME_LENGTH:
        return full
    return full[:NAME_LENGTH].rsplit(" ", 1)[0]


def on_brief(listed: list[dict], number: int, url: str) -> dict | None:
    """The routine in `listed` made for #`number` whose prompt names the brief comment `url`
    (its exact URL, not a longer comment id that starts with it), or `None`: the launch on
    that brief already happened."""
    if not url:
        return None
    named = re.compile(re.escape(url) + r"(?!\d)")
    for made in listed:
        found = re.match(rf"{re.escape(NAME_PREFIX)}{number}\b", str(made.get("name", "")))
        events = (((made.get("job_config") or {}).get("ccr") or {}).get("events")) or []
        prompts = [((e.get("data") or {}).get("message") or {}).get("content") for e in events if isinstance(e, dict)]
        if found and any(isinstance(p, str) and named.search(p) for p in prompts):
            return made
    return None


def environment(routines: list[dict]) -> str | None:
    """The environment of the newest coder routine, or `None` when there is none."""
    coders = [r for r in routines if str(r.get("name", "")).startswith(ENVIRONMENT_FROM)]
    for routine in sorted(coders, key=lambda r: r.get("created_at", ""), reverse=True):
        found = (((routine.get("job_config") or {}).get("ccr") or {}).get("environment_id"))
        if found:
            return found
    return None


def body(number: int, title: str, brief_url: str, environment_id: str, repository: str,
         now: datetime, event_id: str | None = None, model: str = MODEL) -> dict:
    """The `create` body for the coder of issue `number`, on `model`, pinned to `brief_url`."""
    if not brief_url.startswith(f"https://github.com/{repository}/issues/{number}#issuecomment-"):
        raise ValueError(f"{brief_url!r} is not a comment on #{number}")
    return job(name(number, title), PROMPT.format(number=number, brief=brief_url), environment_id, repository,
               now, event_id, model)


def job(title: str, prompt: str, environment_id: str, repository: str, now: datetime,
        event_id: str | None = None, model: str = MODEL, tools: list[str] | None = None) -> dict:
    """A one-off routine named `title` that starts a cloud session on `prompt`, in
    `repository`, on `model`, with `tools` (the coder's [`ALLOWED_TOOLS`] by default);
    the shepherd's routine is built here too (`dispatch/shepherd.py`). A model or effort the
    picker refuses raises `ValueError` here, so no routine is built on one (`model.launchable`)."""
    made = {
        "name": title,
        "run_once_at": fire_time(now),
        "enabled": True,
        "job_config": {"ccr": {
            "environment_id": environment_id,
            "session_context": {
                "model": model,
                "sources": [{"git_repository": {"url": f"https://github.com/{repository}"}}],
                "allowed_tools": tools or ALLOWED_TOOLS,
            },
            "events": [{"data": {
                "uuid": event_id or str(uuid.uuid4()),
                "session_id": "",
                "type": "user",
                "parent_tool_use_id": None,
                "message": {"content": prompt, "role": "user"},
            }}],
        }},
    }
    launchable(made["job_config"]["ccr"]["session_context"])
    return made
