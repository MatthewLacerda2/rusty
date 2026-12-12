#!/usr/bin/env python3
"""The one schedule (#2756): decide which scheduled runs tonight's needs, and start them.

`.github/workflows/scheduled.yml` is the only workflow with a `schedule:`
trigger; every other scheduled run is started from here with a
`workflow_dispatch` carrying `scheduled=true`, so each workflow keeps its own
name, run history, concurrency group and `main-health` dedupe. Before this
each workflow kept its own clock, and the nightly three rebuilt, linted and
retested `main` on the half of the nights nothing had merged.

The rule, in the order it is asked:

- `force` (a hand dispatch's input) or a **Monday** (UTC): the weekly set, run
  whatever moved: `ci`, `lint`, `cargo-test` with its `dead-pub` job,
  `coverage` and `board`.
- **Any other night**: the nightly set (`ci`, `lint`, `cargo-test` without
  `dead-pub`) only when the branch's head moved since the head the previous
  *successful* run of this workflow checked, and moved by more than Markdown
  no code reads (`merging.verdict.changes.inert`, CI's own `code` test).
  A run that failed checked nothing, so the next night retries its head.
- A lookup that fails (no previous run, an API error, a compare too large to
  list) runs the nightly set: a night run for nothing costs runner time, a
  night skipped wrongly costs a missed finding.

A dispatch that GitHub refuses fails this run (after trying the others), so
it does not count as having checked its head. What it started, and when, go to
the step's outputs (`started`, `since`) for `scheduled_results.py`, which waits
for those runs and fails this workflow's run when one of them is red (#2778):
a run this job's `GITHUB_TOKEN` dispatched fires no `workflow_run`, so
`main-health` never sees it, only this workflow's run. A night whose runs went
red is a failed run too, so the next night retries its head.

Env: GH_TOKEN, REPO (owner/name), SHA (the head), REF (the branch, `main` on
the schedule), RUN_ID (this run, never its own "previous"), FORCE ('true' or
not), GITHUB_STEP_SUMMARY (optional; the summary also goes to stdout),
GITHUB_OUTPUT (optional; `started` and `since`).
"""

from __future__ import annotations

import datetime as dt
import json
import os
import subprocess
import sys
from dataclasses import dataclass, field

from merging.verdict.changes import inert

#: This workflow's file, whose previous successful run is the head last checked.
SELF = "scheduled.yml"
#: GitHub's compare lists at most this many files; a compare that reaches it is
#: not known to be inert.
COMPARE_CAP = 300


@dataclass(frozen=True)
class Dispatch:
    """One workflow to start, with the inputs beside `scheduled=true`."""
    workflow: str
    inputs: dict[str, str] = field(default_factory=dict)


#: Every night `main` moved: the build caches re-saved, the random proptest
#: seed (`ci.yml`'s `PROPTEST_RNG_SEED`), the process-per-test signal.
NIGHTLY = (Dispatch("ci.yml"), Dispatch("lint.yml"), Dispatch("cargo-test.yml", {"dead_pub": "false"}))
#: Mondays and `force`: everything, `deny`'s new advisories against unchanged
#: code and the weekly signals included.
WEEKLY = (Dispatch("ci.yml"), Dispatch("lint.yml"), Dispatch("cargo-test.yml", {"dead_pub": "true"}),
          Dispatch("coverage.yml"), Dispatch("board.yml"))
#: Every workflow this starts; each declares the `scheduled` input
#: (`test_one_schedule.py` holds that).
DISPATCHED = tuple(dict.fromkeys(d.workflow for d in WEEKLY))


def plan(today: dt.date, force: bool, head: str, previous: dict | None,
         files: list[str] | None) -> tuple[tuple[Dispatch, ...], str]:
    """What tonight starts and the sentence that says why. `previous` is the
    last successful run of this workflow (or None), `files` what changed since
    its head (None when unknown)."""
    if force:
        return WEEKLY, "Forced by hand: the full weekly set."
    if today.weekday() == 0:
        return WEEKLY, "Monday: the full weekly set, whatever moved."
    if previous is None:
        return NIGHTLY, "No earlier successful scheduled run to compare with: the nightly set."
    since = f"the run of {str(previous.get('created_at', '?'))[:10]} ({previous.get('head_sha', '?')[:10]})"
    if previous.get("head_sha") == head:
        return (), f"`main` at `{head[:10]}` is unchanged since {since}; nothing to run."
    if files is not None and inert(files):
        return (), (f"`main` at `{head[:10]}` moved only by Markdown no code reads since {since} "
                    f"({len(files)} file(s)); nothing to run.")
    return NIGHTLY, f"`main` moved to `{head[:10]}` since {since}: the nightly set."


def gh(*args: str) -> str | None:
    """`gh` with these arguments; its stdout, or None when it failed."""
    out = subprocess.run(["gh", *args], text=True, capture_output=True)
    if out.returncode != 0:
        print(f"gh {' '.join(args)} failed: {out.stderr.strip()}", file=sys.stderr)
        return None
    return out.stdout


def previous_run(repo: str, ref: str, run_id: str) -> dict | None:
    """This workflow's newest successful run on `ref` other than this one."""
    body = gh("api", f"repos/{repo}/actions/workflows/{SELF}/runs?branch={ref}&status=success&per_page=10")
    try:
        runs = json.loads(body or "")["workflow_runs"]
    except (ValueError, KeyError, TypeError):
        return None
    return next((r for r in runs if str(r.get("id")) != run_id), None)


def changed(repo: str, base: str, head: str) -> list[str] | None:
    """The paths that differ between `base` and `head`, or None when unknown."""
    body = gh("api", f"repos/{repo}/compare/{base}...{head}")
    try:
        files = [f["filename"] for f in json.loads(body or "")["files"]]
    except (ValueError, KeyError, TypeError):
        return None
    return None if len(files) >= COMPARE_CAP else files


def start(repo: str, ref: str, d: Dispatch) -> bool:
    """Dispatch `d` on `ref`, marked scheduled; whether GitHub took it."""
    inputs = {"scheduled": "true", **d.inputs}
    args = [a for k, v in inputs.items() for a in ("-f", f"inputs[{k}]={v}")]
    return gh("api", "-X", "POST", f"repos/{repo}/actions/workflows/{d.workflow}/dispatches",
              "-f", f"ref={ref}", *args) is not None


def main() -> int:
    env = os.environ
    repo, head, ref, run_id = env["REPO"], env["SHA"], env["REF"], env.get("RUN_ID", "")
    force = env.get("FORCE") == "true"
    today = dt.datetime.now(dt.timezone.utc).date()
    previous = None if force else previous_run(repo, ref, run_id)
    files = changed(repo, previous["head_sha"], head) if previous and previous.get("head_sha") != head else None
    todo, why = plan(today, force, head, previous, files)
    lines = ["### The one schedule", "", why, ""]
    failed, started = [], []
    # A second early, so a run GitHub stamps in the same second is still "after".
    since = (dt.datetime.now(dt.timezone.utc) - dt.timedelta(seconds=1)).strftime("%Y-%m-%dT%H:%M:%SZ")
    for d in todo:
        ok = start(repo, ref, d)
        extra = "".join(f", {k}={v}" for k, v in d.inputs.items())
        lines.append(f"- `{d.workflow}` (scheduled{extra}) on `{ref}`: {'started' if ok else '**refused**'}")
        failed += [] if ok else [d.workflow]
        started += [d.workflow] if ok else []
    if failed:
        lines += ["", f"GitHub refused {len(failed)} dispatch(es); this run fails so the next night retries."]
    text = "\n".join(lines) + "\n"
    print(text)
    if env.get("GITHUB_STEP_SUMMARY"):
        with open(env["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as summary:
            summary.write(text)
    if env.get("GITHUB_OUTPUT"):
        # What `scheduled_results.py` waits for, in the `results` job.
        with open(env["GITHUB_OUTPUT"], "a", encoding="utf-8") as out:
            out.write(f"started={' '.join(started)}\nsince={since}\n")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
