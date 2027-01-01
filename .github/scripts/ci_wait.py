#!/usr/bin/env python3
"""`make ci-wait`: the pushed head's long test list, run on GitHub and waited for (#3372).

A coder's container took up to 211 minutes over the engine's tests, one part after another,
and CI then ran the same plan in parallel in 14. So the list runs once, there. This
verb is the wait, so that no session writes a loop of its own:

- the branch's pull request (a draft) is read, and its head has to be this checkout's;
- each gating workflow nothing has built that head with is dispatched, with the merge base as
  `base`, so it runs the head's plan (`merging/queue/proof.py`, the queue's own dispatch). A
  draft's own run builds nothing, so it is not waited out first;
- the runs are polled until every one has ended, for [`MINUTES`] at most, less than a cloud
  session's call may take. **Still going is not green**: it says what is, and to call again;
- at the end, `make mergeable`'s own code says whether CI proved the head
  (`merging/verdict/head.py`). A red names each job and the failing lines of its log.

What was dispatched is noted under `target/gates/`, so a second call, or a restarted
session, never starts a run GitHub has not listed yet. Every call is REST through `gh api`.
Exits 0 when CI proved the head, 1 when it did not, 2 when it could not ask, 3 when a run is
still going.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import time
from datetime import datetime
from typing import Callable

import gate_stamp
import ghrest
from merging.queue import proof
from merging.verdict import decide, github, head, runlist

GREEN, RED, CANNOT, GOING = 0, 1, 2, 3
#: How long one call waits: under the ten minutes a cloud session's tool call may take.
MINUTES = 9
POLL_SECONDS = 30
#: How long a dispatched run may stay unlisted before it is taken for lost.
LISTED_SECONDS = 300
NOTE = gate_stamp.DIR / ".ci-wait"
SHOWN = 40  # the lines of one job's log
STAMP = re.compile(r"^\S+Z ", re.M)  # the time GitHub puts before each line
COLOUR = re.compile(r"\x1b\[[0-9;]*m")
#: What names a failure: nextest's, unittest's and rustc's lines, a test's panic, a gate's.
NAMES = re.compile(r"^\s*(?:(?:FAIL|TIMEOUT|ABORT|SIG[A-Z]+)\b.*|(?:FAIL|ERROR): .*|thread '.*' .*panicked at .*"
                   r"|error(?:\[E\d+\])?: .*|##\[error\](?!Process completed).*|test .* \.\.\. FAILED)$")


def failing(log: str) -> list[str]:
    """The lines of a job's log that name what failed, each once; with none, the log's end
    before the step that failed."""
    lines = COLOUR.sub("", STAMP.sub("", log)).splitlines()
    named = list(dict.fromkeys(line.strip() for line in lines if NAMES.match(line)))
    if named:
        return named[:SHOWN]
    end = next((n for n, line in enumerate(lines) if line.startswith("##[error]")), len(lines))
    return lines[max(end - SHOWN, 0):end]


def red_jobs(said: head.Said) -> list[dict]:
    """The jobs that made the head red: a gate only when no other job did."""
    gates = {gate for gate, _ in runlist.WORKFLOWS.values()}
    reds = [j for r in runlist.failed_runs(runlist.live(said.runs)) for j in said.jobs.get(r["id"], [])
            if j.get("conclusion") not in (None, "success", "skipped")]
    return [j for j in reds if j.get("name") not in gates] or reds


def going(said: head.Said) -> list[str]:
    """The jobs still queued or running, or the run itself before it lists any."""
    out = []
    for run in runlist.unfinished(runlist.live(said.runs)):
        jobs = [j["name"] for j in said.jobs.get(run["id"], []) if j.get("conclusion") is None]
        out.append(f"{run['name']}: {', '.join(jobs) or run.get('status')}")
    return out


def elapsed(run: dict) -> str:
    try:
        began, ended = (datetime.fromisoformat(run[k]) for k in ("run_started_at", "updated_at"))
    except (KeyError, TypeError, ValueError):
        return "?"
    return f"{(ended - began).total_seconds() / 60:.0f} min"


def to_dispatch(pull: dict, said: head.Said, sent: dict[str, float], now: float) -> list[str]:
    """The workflow files to start on the head: those nothing built it with. A draft's own
    runs build nothing, so they are not in the way; one started lately is waited for."""
    runs = [r for r in said.runs if not (pull.get("isDraft") and r.get("event") == "pull_request")]
    wanted = proof.unproved(pull, runs, said.jobs)
    return [w for w in wanted if now - sent.get(w, float("-inf")) >= LISTED_SECONDS]


def noted(sha: str) -> dict[str, float]:
    """When each workflow was started on `sha`, by this call or one before it."""
    try:
        kept = json.loads(NOTE.read_text())
        return dict(kept["sent"]) if kept["sha"] == sha else {}
    except (OSError, ValueError, KeyError, TypeError):
        return {}


def note(sha: str, sent: dict[str, float]) -> None:
    NOTE.parent.mkdir(parents=True, exist_ok=True)
    NOTE.write_text(json.dumps({"sha": sha, "sent": sent}))


def ended(said: head.Said, log: Callable[[int], str | None]) -> tuple[list[str], int]:
    """The verdict in words, and the exit status."""
    short = said.sha[:10]
    if said.state == head.GREEN:
        took = [f"  {r['name']}: {elapsed(r)}, {r.get('html_url')}" for r in runlist.live(said.runs)
                if decide.ran_something(r, said.jobs, r["name"])]
        return [f"ci-wait: green on {short}.", *took], GREEN
    lines = [f"ci-wait: NOT green on {short} ({said.state}).", *(f"  {line}" for line in said.lines)]
    if said.state == head.OUTAGE:
        ids = [r["id"] for r in runlist.failed_runs(runlist.live(said.runs))]
        lines += [f"  GitHub's runners failed, not the code: gh api -X POST repos/{{owner}}/{{repo}}/actions/runs/{i}"
                  "/rerun-failed-jobs, then `make ci-wait` again." for i in ids]
    if said.state == head.RED:
        for job in red_jobs(said):
            lines.append(f"red: {job['name']} ({job.get('conclusion')}) {job.get('html_url', '')}")
            text = log(job["id"])
            lines += [f"    {line}" for line in (failing(text) if text else ["its log could not be read"])]
    return lines, RED


def wait(pull: dict, read: Callable[[str], tuple], send: Callable[[list[str]], str | None], log: Callable[[int], str | None],
         clock=time.time, sleep=time.sleep, seconds: float = MINUTES * 60, say=print) -> int:
    """Dispatch what nothing built, poll to the end or `seconds`, and say what it came to."""
    sha, until, last = pull["headRefOid"], clock() + seconds, None
    sent = noted(sha)
    while True:
        said = head.said(pull, *read(sha))
        now = clock()
        if wanted := to_dispatch(pull, said, sent, now):
            if refused := send(wanted):
                say(f"ci-wait: {refused}")
                return CANNOT
            sent |= dict.fromkeys(wanted, now)
            note(sha, sent)
            say(f"ci-wait: started {', '.join(wanted)} on {sha[:10]}")
        states = {w: s for w, (s, _) in head.states(pull, said.runs, said.jobs).items()}
        unlisted = [w for w, state in states.items() if state in head.UNBUILT]
        if not unlisted and said.state != head.GOING and decide.RUNNING not in states.values():
            lines, status = ended(said, log)
            say("\n".join(lines))
            return status
        left = going(said) + [f"{w}: started, not listed yet" for w in unlisted]
        reds = [j["name"] for jobs in said.jobs.values() for j in jobs if j.get("conclusion") == "failure"]
        line = f"ci-wait: still going: {'; '.join(left) or 'the listings settle'}" + (f". Red already: {', '.join(reds)}" if reds else "")
        if now + POLL_SECONDS > until:
            say(f"{line}\nci-wait: NOT finished, which is not green. Run `make ci-wait` again.")
            return GOING
        if line != last:
            say(line)
            last = line
        sleep(POLL_SECONDS)


def git(*args: str) -> str:
    return subprocess.run(["git", *args], cwd=gate_stamp.ROOT, capture_output=True, text=True, check=False).stdout.strip()


def log_of(repo: str, job: int) -> str | None:
    done = subprocess.run(["gh", "api", f"repos/{repo}/actions/jobs/{job}/logs"], capture_output=True, text=True,
                          errors="replace", check=False)
    return done.stdout if done.returncode == 0 else None


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(prog="ci_wait.py", description=__doc__.split("\n")[0])
    parser.add_argument("--minutes", type=float, default=MINUTES, help=f"how long this call waits ({MINUTES})")
    minutes = parser.parse_args(argv).minutes
    repo, branch, here = ghrest.slug(), git("rev-parse", "--abbrev-ref", "HEAD"), git("rev-parse", "HEAD")
    try:
        number = head.number_of(repo, branch)
        if number is None:
            print(f"ci-wait: no open pull request for {branch}: push it and open a draft, then `make ci-wait` again.")
            return CANNOT
        pull = github.pull(repo, number)
        if pull["headRefOid"] != here:
            print(f"ci-wait: #{number}'s head is {pull['headRefOid'][:10]} and this checkout's is {here[:10]}: push first.")
            return CANNOT
        if git("status", "--porcelain"):
            print("ci-wait: warning: uncommitted changes here are not in the run.")
        base = git("merge-base", "origin/main", here)
        if not base:
            print("ci-wait: git cannot say where the branch left origin/main: `git fetch origin main`, then again.")
            return CANNOT
        return wait(pull, lambda sha: github.evidence(repo, sha),
                    lambda files: proof.dispatch(repo, branch, files, (("base", base),)),
                    lambda job: log_of(repo, job), seconds=minutes * 60, say=lambda text: print(text, flush=True))
    except github.Unreachable as down:
        print(f"ci-wait: GitHub did not answer, so nothing is known: {down}. Run `make ci-wait` again.")
        return CANNOT


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
