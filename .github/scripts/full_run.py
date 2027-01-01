#!/usr/bin/env python3
"""`make full-run`: run `ci.yml` and `lint.yml` whole on `main`, wait, and say which failed (#3288).

The gate plan runs what a diff can break and misses what no name shows
(`gate_plan.py`), so a batch ends with this: every test, the test games, the
fuzz target's check, on random proptest seeds; `deny` against the advisories of
the day; and `main`'s caches saved again. Until #3288 a nightly clock started
it (`scheduled.yml`, #2756); of 21 nights 8 went red, and the full `ci` run was
never the one named, so it runs when a batch gives it something to find.

- It dispatches each of [`WORKFLOWS`] with no `base`, which plans nothing and
  runs everything, and waits for the run ids GitHub answers with
  (`return_run_details`). A dispatch it cannot follow is a failure, never a silence.
- Only `main` draws random seeds: `REF=<branch>` is that branch's proof run, on
  the gates' fixed seed (`ci.yml`'s `PROPTEST_RNG_SEED`), as any proof is.
- It ends 0 when every run is `success`, and 1 naming each that is not, with its
  link and the jobs that failed. A run still going at [`WAIT_MINUTES`] is a
  failure too. This output is the report; a red run on `main` is also filed by
  `main-health`, since a dispatch made with a person's login fires
  `workflow_run` (one a workflow's `GITHUB_TOKEN` makes does not, #2778).
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from typing import Callable

import ghrest

#: What is run whole, and the inputs `main`'s run passes beside the ref.
WORKFLOWS: dict[str, dict[str, str]] = {"ci.yml": {"random_seed": "true"}, "lint.yml": {}}
#: A signal this runs nothing of: it compiles for a minute or more on this machine, so it is only named.
DEAD_PUB = "full-run: signal, by hand: `make dead-pub` lists the pub items nothing uses"
#: Past every job's limit in `ci.yml` (changes 5, a shard 30, the gate 5), with
#: room for runs queued behind the merge queue's.
WAIT_MINUTES = 150
POLL_SECONDS = 60
#: A job's conclusions that are no failure (`ci-gate` reads them the same way).
PASSED = ("success", "skipped", "neutral")

Get = Callable[[str], object]


def fields(ref: str, inputs: dict[str, str]) -> list[str]:
    """The dispatch's arguments: `main` alone passes the workflow's inputs."""
    given = inputs if ref == "main" else {}
    return ["-f", f"ref={ref}", "-F", "return_run_details=true",
            *(a for name, value in given.items() for a in ("-f", f"inputs[{name}]={value}"))]


def api(*args: str) -> object:
    """`gh api`'s parsed answer; `None` when the call failed or answered nothing."""
    done = subprocess.run(["gh", "api", *args], capture_output=True, text=True, check=False)
    if done.returncode != 0:
        print(f"full-run: gh api {args[0]}: {done.stderr.strip()}", file=sys.stderr)
        return None
    try:
        return json.loads(done.stdout)
    except ValueError:
        return None


def start(repo: str, ref: str, workflow: str) -> int | None:
    """Dispatch `workflow` on `ref`; its run's id, or `None` when there is none to follow."""
    answer = api(f"repos/{repo}/actions/workflows/{workflow}/dispatches", "--method", "POST",
                 *fields(ref, WORKFLOWS[workflow]))
    return answer.get("workflow_run_id") if isinstance(answer, dict) else None


def wait(ids: dict[str, int], read: Callable[[int], dict | None], clock: Callable[[], float],
         sleep: Callable[[float], None], limit: float = WAIT_MINUTES * 60) -> dict[str, dict]:
    """Each run as last read, once all have completed or `limit` seconds passed.
    A read that fails keeps the one before it."""
    since, runs = clock(), {w: {} for w in ids}
    while True:
        for workflow, run_id in ids.items():
            if runs[workflow].get("status") != "completed":
                runs[workflow] = read(run_id) or runs[workflow]
        if all(r.get("status") == "completed" for r in runs.values()) or clock() - since >= limit:
            return runs
        sleep(POLL_SECONDS)


def failed_jobs(jobs: list[dict] | None) -> list[str]:
    """The lines naming a red run's failed jobs, each with its link."""
    if jobs is None:
        return ["    its jobs could not be read"]
    return [f"    {j['name']} ({j.get('conclusion') or 'unfinished'}) {j.get('html_url', '')}"
            for j in jobs if j.get("conclusion") not in PASSED]


def report(ids: dict[str, int | None], runs: dict[str, dict], jobs_of: Callable[[int], list[dict] | None]) -> tuple[list[str], bool]:
    """What each workflow came to, a line each and its failed jobs, and whether all are green."""
    lines, green = [], True
    for workflow, run_id in ids.items():
        if run_id is None:
            lines.append(f"{workflow}: not started, or GitHub named no run to follow")
            green = False
            continue
        run = runs[workflow]
        ended = run.get("status") == "completed"
        said = run.get("conclusion") if ended else f"still {run.get('status', 'unread')} after {WAIT_MINUTES} minutes"
        lines.append(f"{workflow}: {said} {run.get('html_url', f'run {run_id}')}")
        if said != "success":
            green = False
            lines += failed_jobs(jobs_of(run_id)) if ended else []
    return lines, green


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(prog="full_run.py", description=__doc__.split("\n")[0])
    parser.add_argument("ref", nargs="?", default="main", help="the branch to run on (main)")
    ref, repo = parser.parse_args(argv).ref, ghrest.slug()
    ids = {w: start(repo, ref, w) for w in WORKFLOWS}
    for workflow, run_id in ids.items():
        if run_id is not None:
            print(f"full-run: {workflow} on {ref}: https://github.com/{repo}/actions/runs/{run_id}", flush=True)
    followed = {w: i for w, i in ids.items() if i is not None}
    runs = wait(followed, lambda i: api(f"repos/{repo}/actions/runs/{i}"), time.monotonic, time.sleep)
    lines, green = report(ids, runs, lambda i: ghrest.pages(api, f"repos/{repo}/actions/runs/{i}/jobs?filter=latest", "jobs"))
    print("\n".join(lines))
    if ref == "main":
        print(DEAD_PUB)
    print(f"full-run: {'every run is green' if green else 'NOT green'} on {ref}")
    return 0 if green else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
