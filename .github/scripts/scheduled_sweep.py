#!/usr/bin/env python3
"""Replay last night's scheduled runs through `main-health` (#2756).

`scheduled.yml` starts `ci`, `lint`, `cargo-test`, `coverage` and `board` with
`workflow_dispatch`, using its job's `GITHUB_TOKEN`. GitHub documents that a
token-made dispatch still starts the run; it does not document whether that
run's completion fires `main-health.yml`'s `workflow_run`. So the filing does
not rest on it: each night, before it dispatches anything, the scheduler hands
the newest completed run on `main` of every workflow it dispatches to
`main-health.sh` and `ci_headroom.py`, when that run was a dispatch (a push run
is `workflow_run`'s, which GitHub fires for it). Both write only when the
issue's last note differs from what the run shows, so a run `workflow_run`
already filed is a no-op here, and a red run is filed at most a night late.

A run of a workflow `main-health.sh` does not watch (`board`) is skipped by the
script itself. Off `main` (a proof dispatch of the scheduler on a branch) the
replay is a dry run: it prints what it would file and writes nothing.

Env: GH_TOKEN, REPO (owner/name), REF (the scheduler's branch).
"""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

from scheduled import DISPATCHED, gh

HERE = Path(__file__).resolve().parent


def to_replay(newest: dict[str, dict | None]) -> list[int]:
    """The run ids to replay: each workflow's newest completed run on `main`,
    when it was a dispatch, which is the scheduler's (proof runs are
    dispatched on their branch)."""
    return [int(r["id"]) for r in newest.values() if r and r.get("event") == "workflow_dispatch"]


def newest_completed(repo: str, workflow: str) -> dict | None:
    """`workflow`'s newest completed run on `main`, or None when unknown."""
    body = gh("api", f"repos/{repo}/actions/workflows/{workflow}/runs?branch=main&status=completed&per_page=1")
    try:
        runs = json.loads(body or "")["workflow_runs"]
    except (ValueError, KeyError, TypeError):
        return None
    return runs[0] if runs else None


def main() -> int:
    env = os.environ
    repo = env["REPO"]
    dry = "false" if env.get("REF") == "main" else "true"
    failed = 0
    for run_id in to_replay({w: newest_completed(repo, w) for w in DISPATCHED}):
        child = {**env, "RUN_ID": str(run_id), "DRY_RUN": dry}
        print(f"::group::main-health replay of run {run_id} (dry run: {dry})", flush=True)
        failed += subprocess.run(["bash", str(HERE / "main-health.sh")], env=child).returncode != 0
        # The headroom signal never fails its caller (main-health.yml runs it `continue-on-error`).
        subprocess.run([sys.executable, str(HERE / "ci_headroom.py")], env=child)
        print("::endgroup::", flush=True)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
