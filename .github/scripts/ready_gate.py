#!/usr/bin/env python3
"""The ready gate: a pull request turns ready only with its gates stamped at its head (#2787).

"A ready PR claims it passes" (root `CLAUDE.md`, *Pull requests*) was held by
nothing: #2723's coder ran `make test` under `timeout 590`, which cut the `dev`
suite off at about 7,865 of 8,472 tests, and the PR was on its way to ready. The
reviewer is told the gates passed, so a false claim misleads the review too.

Running the tests here is the wrong shape: they take far longer than a hook may
block, and the session has just run them. So the gates stamp what passed
(`gate_stamp.py`) and this `PreToolUse` hook (`.claude/hooks/ready-gate.sh`, in
`.claude/settings.json`) reads the stamps when a tool call would ready a pull
request: a Bash `gh pr ready` (not `--undo`), `gh api …/pulls/<n>/ccr/ready_for_review`,
GraphQL's `markPullRequestReadyForReview`, a `gh pr create` without `--draft` or a
`gh api …/pulls` create without `draft=true`; and any MCP tool that sets a pull
request's `draft` to false, creates one that is not a draft
(`*create_pull_request`) or names `ready_for_review`. Any other call passes at once.

It lets the call through when the checkout is clean, its `HEAD` is the pull
request's head, and the gates' stamps hold at `HEAD`: `gates` as a whole, or each
step `gate_plan.py` plans for the diff against `origin/main` (every gate, `make test`
by its parts, when the plan falls back; `quick-gates` alone for Markdown no code
reads).

**A stamp holds past its commit** when the branch's own commits since cannot break its
gate (`gate_run.since_steps`: the plan over that smaller diff; what `main` brought is
not counted, so a clean merge of it asks nothing). A small commit used to void every
stamp: #3325 paid its full run, about 75 minutes, again for three lines of a doc, and
#3329 for one line of a Python test (#3335). A gate the smaller diff does ask is
satisfied by `<gate>.since`, a run over those commits alone, and only on top of a full
stamp at the commit it started from. The `dev` test parts count only as a whole set
(`shards`). In doubt (not an ancestor, a dirty tree, a diff
the plan falls back on) every stamp is void. Otherwise it refuses, exit 2, naming each
missing or stale gate and its command.

The escape is a reason on the record: `RUSTY_READY_WITHOUT_GATES="<reason>"` in
the Bash command (or the session's environment) lets the call through, and the
reason is echoed into the transcript. Stdlib only.
"""

from __future__ import annotations

import functools
import json
import os
import re
import shlex
import subprocess
import sys
from collections import Counter
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

import gate_plan
import gate_run
import gate_stamp
import ghrest
import ready_shell

ROOT = gate_plan.ROOT
ESCAPE = "RUSTY_READY_WITHOUT_GATES"
WHOLE = "gates"
Asked = Callable[[str], "set[str] | None"]  # a commit → the gates asked since it; `None`, all
JUDGED = "RUSTY_READY_GATE_DIR_RESOLVED"  # set for the copy a worktree runs: its cwd is final


@dataclass
class Ready:
    """A call that readies a pull request: by number, or the one whose head is `branch`."""

    repo: str | None
    number: int | None = None
    branch: str | None = None
    cd: str | None = None  # the directory a `cd` before the call leads to, as written


def _repo_of(text: str) -> str | None:
    found = re.search(r"repos/([\w.-]+/[\w.-]+)/pulls", text) or re.search(r"(?:--repo|-R)[ =]([\w.-]+/[\w.-]+)", text)
    return found[1] if found else None


def _flag(tokens: list[str], *names: str) -> str | None:
    for i, tok in enumerate(tokens):
        for name in names:
            if tok == name and i + 1 < len(tokens):
                return tokens[i + 1]
            if tok.startswith(name + "="):
                return tok.split("=", 1)[1]
    return None


def _field(tokens: list[str], key: str) -> str | None:
    """A `gh api` field's value: `-f key=v`, `-F key=v`, `--field`/`--raw-field`."""
    for i, tok in enumerate(tokens[:-1]):
        if tok in ("-f", "-F", "--field", "--raw-field") and tokens[i + 1].startswith(key + "="):
            return tokens[i + 1].split("=", 1)[1]
    return None


def _gh(words: list[str]) -> list[str] | None:
    """The words from `gh` on, past any `VAR=value` prefix; `None` if it is no `gh` call."""
    while words and re.match(r"^[A-Za-z_]\w*=", words[0]):
        words = words[1:]
    return words if words[:1] == ["gh"] else None


def bash_ready(command: str) -> Ready | None:
    """Whether a Bash command readies a pull request, and which; `cd` is the directory it runs in."""
    for words, cd in ready_shell.chain(command):
        ready = _ready(words)
        if ready is not None:
            ready.cd = cd
            return ready
    return None


def _ready(words: list[str]) -> Ready | None:
    """Whether one simple command readies a pull request."""
    gh = _gh(words)
    if gh is None:
        return None
    repo, verb = _repo_of(" ".join(gh)), " ".join(gh[1:3])  # what it reads, never runs
    if verb == "api graphql" and any("markPullRequestReadyForReview" in w for w in gh):
        return Ready(repo)
    if verb == "pr ready" and "--undo" not in gh:
        arg = next((w for w in gh[3:] if not w.startswith("-") and w != _flag(gh, "--repo", "-R")), None)
        number = re.search(r"(?:^|/pull/)(\d+)$", arg or "")
        return Ready(repo, int(number[1])) if number else Ready(repo, branch=arg)
    if verb == "pr create" and not {"--draft", "-d"} & set(gh):
        return Ready(repo, branch=_flag(gh, "--head", "-H"))
    if gh[1:2] == ["api"]:
        path = next((w for w in gh[2:] if w.startswith("repos/")), "")
        ready = re.search(r"/pulls/(\d+)/ccr/ready_for_review$", path)
        if ready:
            return Ready(repo, int(ready[1]))
        creates = re.search(r"/pulls/?$", path) and (_field(gh, "title") or _field(gh, "head"))
        if creates and (_field(gh, "draft") or "").lower() != "true":
            return Ready(repo, branch=_field(gh, "head"))
    return None


def mcp_ready(tool: str, args: dict) -> Ready | None:
    """Whether an MCP tool call readies a pull request, and which."""
    repo = f"{args['owner']}/{args['repo']}" if args.get("owner") and args.get("repo") else None
    number = next((args[k] for k in ("pullNumber", "pull_number", "number") if k in args), None)
    number = int(number) if str(number or "").isdigit() else None
    draft = args.get("draft")
    draft = draft.lower() == "true" if isinstance(draft, str) else draft
    if tool.endswith("create_pull_request"):
        head = str(args.get("head") or "").split(":")[-1] or None
        return None if draft is True else Ready(repo, branch=head)
    if draft is False or "ready_for_review" in tool.lower():
        return Ready(repo, number)
    return None


def ready_call(tool: str, args: dict) -> Ready | None:
    if tool == "Bash":
        return bash_ready(str(args.get("command", "")))
    return mcp_ready(tool, args) if tool.startswith("mcp__") else None


def escape(tool: str, args: dict, env: dict[str, str]) -> str | None:
    """The reason given for readying without the gates, if any (empty counts as none)."""
    if tool == "Bash":
        for words in ready_shell.tokens(str(args.get("command", ""))):
            for word in words:
                if word.startswith(ESCAPE + "="):
                    return word.split("=", 1)[1].strip() or None
    return env.get(ESCAPE, "").strip() or None


def required(p: gate_plan.Plan, r: gate_run.Recipes) -> list[str]:
    """The stamps a plan asks for: its steps' names."""
    return [name for name, _ in gate_run.steps(p, r)]


def command(gate: str, since: str | None = None) -> str:
    return f"make gates STEP={gate}" + (f" ARGS=--since={since[:10]}" if since else "")


def missing(needed: list[str], stamps: dict[str, tuple | None], asked: Asked) -> list[tuple[str, str, str | None]]:
    """(gate, why, since) for each command still to run before the stamps hold at `HEAD`;
    `since` is the full run a narrowed one starts from. A gate is one set, except `make
    test`'s parts of one suite: they are one together (`suites`)."""
    def holds(sha: str, gate: str) -> bool:
        since = asked(sha)
        return since is not None and gate not in since

    def full(gate: str) -> list[str]:
        return [s[0] for s in (stamps.get(gate), stamps.get(WHOLE)) if s and s[1]]

    def stale(gate: str, shas: list[str]) -> tuple[str, str, str | None]:
        own = stamps.get(gate) or stamps.get(WHOLE)
        if shas:
            why = f"stamped at {shas[0][:10]}, not HEAD"
        else:
            why = f"ran on a dirty tree at {own[0][:10]}" if own else "not stamped"
        return gate, why, None

    def narrowed(group: list[str], since: str) -> list[str]:
        """The gates of `group` with no narrowed run since `since` that holds."""
        runs = [(gate, stamps.get(gate + gate_stamp.SINCE)) for gate in group]
        return [gate for gate, n in runs
                if not (n and len(n) == 3 and n[1] and n[2] == since and holds(n[0], gate))]

    def judge(group: list[str]) -> list[tuple[str, str, str | None]]:
        behind = [g for g in group if not any(holds(sha, g) for sha in full(g))]
        if not behind:
            return []
        # The full runs a narrowed one can start from, the one most gates have first.
        found = Counter(sha for g in behind for sha in full(g) if asked(sha) is not None)
        anchors = [sha for sha, _ in found.most_common()]
        if not anchors:
            return [stale(g, full(g)) for g in behind]

        def unrun(since: str) -> list[str]:
            return [g for g in behind if since not in full(g)]

        for since in anchors:
            if not unrun(since) and not narrowed(group, since):
                return []
        since = min(anchors, key=lambda sha: len(unrun(sha)))
        why = f"stamped at {since[:10]}, and the commits since can break it"
        if len(group) > 1:
            suite = group[0].removeprefix("test-").rstrip("0123456789")
            why = f"the `{suite}` parts are one set, and the commits since {since[:10]} can break them"
        return [stale(g, full(g)) for g in unrun(since)] + [(g, why, since) for g in narrowed(group, since)]

    groups = suites(needed)
    together = [gate for group in groups for gate in group]
    groups += [[gate] for gate in needed if gate not in together]
    gaps = [gap for group in groups for gap in judge(group)]
    return sorted(gaps, key=lambda gap: needed.index(gap[0]))


def suites(needed: list[str]) -> list[list[str]]:
    """The parts of `make test`, one group per partitioned suite. nextest numbers a
    `--partition` after the filter, and a narrowed run has its own, so its shard `k`
    holds other tests than a full run's: only all of a suite's since one commit cover
    what that commit's successors can break, on top of each shard's full run there (or
    one that holds at `HEAD`)."""
    groups = [[gate for gate in needed if gate.startswith(f"test-{suite}")] for suite in ("default", "dev")]
    return [group for group in groups if group]


def refusal(head: str, gaps: list[tuple[str, str, str | None]]) -> str:
    lines = [f"ready-gate: this pull request claims the gates its change can break pass, but at HEAD {head[:10]}:"]
    lines += [f"  {gate}: {why} — run `{command(gate, since)}`" for gate, why, since in gaps]
    lines.append("Run each on the committed, clean tree (or `make gates`, all of them), then ready again. "
                 f"No gates to run (the orchestrator's doc PR)? Prefix the command with {ESCAPE}=\"<reason>\".")
    return "\n".join(lines)


def git(*args: str, cwd: Path = ROOT) -> str | None:
    run = subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True)
    return run.stdout.strip() if run.returncode == 0 else None


def asked_since(sha: str, head: str) -> set[str] | None:
    """The gates the commits after `sha` ask again (`gate_run.since_steps`)."""
    if sha == head:
        return set()
    found = gate_run.since_steps(sha, gate_run.current(), head)
    return None if found is None else {name for name, _ in found}


def pr_head(ready: Ready) -> str | None:
    """The commit the pull request (or the branch it is made from) points at, over REST."""
    repo = ready.repo or ghrest.slug()
    if ready.number is not None:
        path = f"repos/{repo}/pulls/{ready.number}"
        jq = ".head.sha"
    else:
        branch = ready.branch or git("rev-parse", "--abbrev-ref", "HEAD")
        path, jq = f"repos/{repo}/branches/{branch}", ".commit.sha"
    run = subprocess.run(["gh", "api", path, "--jq", jq], capture_output=True, text=True)
    return (run.stdout.strip() or None) if run.returncode == 0 else None


def needed_here() -> list[str]:
    """The gates this checkout's diff asks for, as `make gates` plans them."""
    return required(gate_plan.here(), gate_run.current())


def check(ready: Ready) -> str | None:
    """Why the call is refused, or `None` to let it through."""
    head, status = git("rev-parse", "HEAD"), git("status", "--porcelain")
    if head is None or status is None:
        return "ready-gate: git cannot read this checkout's HEAD; ready from the branch's own checkout."
    if status:
        return "ready-gate: the checkout has uncommitted changes; commit and push them, run the gates, then ready."
    remote = pr_head(ready)
    if remote is None:
        return "ready-gate: could not read the pull request's head over REST; retry, or ready from its checkout."
    if remote != head:
        return (f"ready-gate: the pull request's head is {remote[:10]}, this checkout's HEAD is {head[:10]}; "
                "push (or check out the branch), run the gates, then ready.")
    needed = needed_here()
    names = [*needed, WHOLE, *(name + gate_stamp.SINCE for name in needed)]
    stamps = {name: gate_stamp.read(name) for name in names}
    gaps = missing(needed, stamps, functools.cache(lambda sha: asked_since(sha, head)))
    return refusal(head, gaps) if gaps else None


def toplevel(directory: str) -> str:
    """The checkout `directory` is in, or an empty string."""
    return subprocess.run(["git", "-C", directory, "rev-parse", "--show-toplevel"],
                          capture_output=True, text=True).stdout.strip()


def workdir(event: dict, ready: Ready) -> str:
    """Where the call runs: the event's `cwd` moved by the `cd` before it, when that lands
    in a checkout; else the event's `cwd`."""
    base = event.get("cwd") or "."
    if ready.cd and not os.environ.get(JUDGED):
        moved = os.path.join(base, os.path.expanduser(ready.cd))
        if toplevel(moved):
            return moved
    return base


def main() -> int:
    event = json.load(sys.stdin)
    tool, args = event.get("tool_name", ""), event.get("tool_input") or {}
    ready = ready_call(tool, args)
    if ready is None:
        return 0
    # The session may work in another checkout (a worktree under .claude/worktrees/), or the
    # command may `cd` into one: its own copy of this script judges its own HEAD, stamps and diff.
    here = workdir(event, ready)
    top = toplevel(here)
    there = Path(top) / ".github/scripts/ready_gate.py" if top else None
    if there and there.is_file() and Path(top).resolve() != ROOT.resolve():
        env = {**os.environ, JUDGED: "1"}
        return subprocess.run([sys.executable, str(there)], input=json.dumps({**event, "cwd": top}),
                              text=True, env=env).returncode
    reason = escape(tool, args, dict(os.environ))
    if reason is not None:
        print(json.dumps({"systemMessage": f"ready-gate: readied without the gates' stamps: {reason}"}))
        return 0
    why = check(ready)
    if why is None:
        return 0
    print(why, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main())
