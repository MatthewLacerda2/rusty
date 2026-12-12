#!/usr/bin/env python3
"""The one schedule's `results` job: wait for the runs `scheduled.py` started, and carry their verdict (#2778).

`scheduled.py` starts `ci`, `lint`, `cargo-test`, `coverage` and `board` with a
`workflow_dispatch` through its job's `GITHUB_TOKEN`, and an event that token
makes starts no new workflow run: a forced dispatch on 2026-12-12 (`scheduled`
run 48977359173) showed `main-health.yml`'s `workflow_run` never firing for the
runs it started. So a red nightly run filed nothing. The scheduler's own run
does fire it, so this job makes that run's verdict theirs:

- For each workflow started, it finds the run: that workflow's
  `workflow_dispatch` run on the branch, created at or after the dispatch
  (`since`, a second early), triggered by `github-actions[bot]`; the oldest such.
- It polls until each has completed, then fails naming every one that is not
  `success`: its workflow, its conclusion and its run link, in the job summary
  and as one `::error` annotation each, titled [`TITLE`]. `main-health.sh`
  reads those annotations to name the failed workflows in the board's issue.
- A run never found within `FIND_MINUTES` is red ("never found"), and so is one
  still running at `WAIT_MINUTES` ("still running"): the job's own
  `timeout-minutes` sits above that, so the verdict is always written.

Env: GH_TOKEN, REPO (owner/name), REF (the branch), STARTED (workflow files,
space-separated), SINCE (ISO time of the dispatch), WAIT_MINUTES (default
150), FIND_MINUTES (default 10), POLL_SECONDS (default 60),
GITHUB_STEP_SUMMARY (optional; the summary also goes to stdout).
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
import time
from typing import Callable

#: The annotation title `main-health.sh` looks for on a failed `results` job.
TITLE = "scheduled-run"
#: Who a run the scheduler dispatched is triggered by.
BOT = "github-actions[bot]"


def pick(runs: list[dict], since: str) -> dict | None:
    """The run the scheduler started among a workflow's dispatched runs: the
    oldest created at or after `since` by the bot. ISO times compare as text."""
    ours = [r for r in runs if str(r.get("created_at", "")) >= since
            and (r.get("triggering_actor") or r.get("actor") or {}).get("login") == BOT]
    return min(ours, key=lambda r: (str(r.get("created_at")), r.get("id", 0)), default=None)


def outcome(workflow: str, run: dict | None) -> tuple[str, str, str]:
    """(name, conclusion, link) of one started workflow's run, as told."""
    if run is None:
        return workflow.removesuffix(".yml"), "never found", ""
    name = str(run.get("name") or workflow.removesuffix(".yml"))
    if run.get("status") != "completed":
        return name, "still running", str(run.get("html_url", ""))
    return name, str(run.get("conclusion") or "no conclusion"), str(run.get("html_url", ""))


def verdict(started: list[str], runs: dict[str, dict | None]) -> tuple[list[str], list[str]]:
    """The summary lines and the failures (`name (conclusion) link`, one per
    workflow not `success`) of the runs `started`, found as `runs` holds."""
    lines, failures = ["### What the schedule started", ""], []
    for workflow in started:
        name, concl, link = outcome(workflow, runs.get(workflow))
        lines.append(f"- `{name}`: {concl}" + (f" ({link})" if link else ""))
        if concl != "success":
            failures.append(f"{name} ({concl})" + (f" {link}" if link else ""))
    lines += ["", f"{len(failures)} of {len(started)} not green; this run fails, naming each."
              if failures else f"All {len(started)} green."]
    return lines, failures


def gh_json(path: str) -> dict | None:
    out = subprocess.run(["gh", "api", path], text=True, capture_output=True)
    if out.returncode != 0:
        print(f"gh api {path} failed: {out.stderr.strip()}", file=sys.stderr)
        return None
    try:
        return json.loads(out.stdout)
    except ValueError:
        return None


def wait(started: list[str], find: Callable[[str], dict | None], clock: Callable[[], float],
         sleep: Callable[[float], None], wait_s: float, find_s: float, poll_s: float) -> dict[str, dict | None]:
    """Poll `find` for each workflow until every run has completed, the wait is
    over, or (for a run not yet seen) the finding time is."""
    start, runs = clock(), {w: None for w in started}
    while True:
        for w in started:
            if runs[w] is None or runs[w].get("status") != "completed":
                runs[w] = find(w) or runs[w]
        elapsed = clock() - start
        looking = [w for w in started if runs[w] is None and elapsed < find_s]
        running = [w for w in started if runs[w] is not None and runs[w].get("status") != "completed"]
        if (not looking and not running) or elapsed >= wait_s:
            return runs
        sleep(poll_s)


def main() -> int:
    env = os.environ
    repo, ref, since = env["REPO"], env["REF"], env["SINCE"]
    started = env.get("STARTED", "").split()

    def find(workflow: str) -> dict | None:
        body = gh_json(f"repos/{repo}/actions/workflows/{workflow}/runs"
                       f"?event=workflow_dispatch&branch={ref}&created=%3E%3D{since}&per_page=20")
        return pick((body or {}).get("workflow_runs") or [], since)

    runs = wait(started, find, time.monotonic, time.sleep, float(env.get("WAIT_MINUTES", 150)) * 60,
                float(env.get("FIND_MINUTES", 10)) * 60, float(env.get("POLL_SECONDS", 60)))
    lines, failures = verdict(started, runs)
    text = "\n".join(lines) + "\n"
    print(text)
    if env.get("GITHUB_STEP_SUMMARY"):
        with open(env["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
            summary.write(text)
    for failure in failures:
        print(f"::error title={TITLE}::{failure}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
