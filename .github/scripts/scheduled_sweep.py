#!/usr/bin/env python3
"""Replay the scheduled runs since the last night through `main-health` (#2756).

`scheduled.yml` starts `ci`, `lint`, `cargo-test`, `coverage` and `board` with
`workflow_dispatch`, using its job's `GITHUB_TOKEN`. GitHub documents that a
token-made dispatch still starts the run; it does not document whether that
run's completion fires `main-health.yml`'s `workflow_run`. So the filing does
not rest on it: each night, before it dispatches anything, the scheduler hands
`main-health.sh` and `ci_headroom.py` each dispatched workflow's newest
*dispatched* run on `main` (a push run is `workflow_run`'s, which GitHub fires
for it, and is never the one that hides a scheduled red) that completed since
the previous successful scheduler run started. That window replays a run at
most once: a run the previous night already replayed, or one an issue closed
since, is outside it, so a fixed red is never filed again. A failed scheduler
run checked nothing, so the next night's window still starts at the last
successful one and retries what it held. With no successful run to start from,
each workflow's newest dispatched run is replayed. Both scripts write only when
the issue's last note differs from what the run shows, so a run `workflow_run`
already filed is a no-op here, and a red run is filed at most a night late.

A run of a workflow `main-health.sh` does not watch (`board`) is skipped by the
script itself. Off `main` (a proof dispatch of the scheduler on a branch) the
replay is a dry run over `main`'s window: it prints what it would file and
writes nothing.

Env: GH_TOKEN, REPO (owner/name), REF (the scheduler's branch).
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

from scheduled import DISPATCHED, gh, previous_run

HERE = Path(__file__).resolve().parent


def to_replay(runs: dict[str, list[dict] | None], since: str | None) -> list[int]:
    """The run ids to replay: for each workflow, the newest of its completed
    dispatched runs on `main` (`runs`, newest first) that completed after
    `since` (an ISO-8601 UTC time; None replays the newest)."""
    def fresh(r: dict) -> bool:
        return r.get("event") == "workflow_dispatch" and (since is None or str(r.get("updated_at", "")) > since)
    newest = (next((r for r in rs or [] if fresh(r)), None) for rs in runs.values())
    return [int(r["id"]) for r in newest if r]


def dispatched_runs(repo: str, workflow: str) -> list[dict] | None:
    """`workflow`'s newest completed dispatched runs on `main`, newest first,
    or None when unknown."""
    body = gh("api", f"repos/{repo}/actions/workflows/{workflow}/runs"
                     "?branch=main&event=workflow_dispatch&status=completed&per_page=20")
    try:
        return list(json.loads(body or "")["workflow_runs"])
    except (ValueError, KeyError, TypeError):
        return None


def window_start(repo: str, run_id: str) -> str | None:
    """When the previous successful scheduler run on `main` started, or None."""
    previous = previous_run(repo, "main", run_id)
    return str(previous.get("run_started_at") or previous.get("created_at")) if previous else None


def main() -> int:
    env = os.environ
    repo = env["REPO"]
    dry = "false" if env.get("REF") == "main" else "true"
    since = window_start(repo, env.get("RUN_ID", ""))
    print(f"Replaying dispatched runs on main completed after {since or 'ever (no earlier successful run)'}.")
    failed = 0
    for run_id in to_replay({w: dispatched_runs(repo, w) for w in DISPATCHED}, since):
        child = {**env, "RUN_ID": str(run_id), "DRY_RUN": dry}
        print(f"::group::main-health replay of run {run_id} (dry run: {dry})", flush=True)
        failed += subprocess.run(["bash", str(HERE / "main-health.sh")], env=child).returncode != 0
        # The headroom signal never fails its caller (main-health.yml runs it `continue-on-error`).
        subprocess.run([sys.executable, str(HERE / "ci_headroom.py")], env=child)
        print("::endgroup::", flush=True)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
