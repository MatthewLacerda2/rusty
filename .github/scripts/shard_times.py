#!/usr/bin/env python3
"""Rewrite `shards/times.tsv` from full runs of `ci.yml` on GitHub.

    shard_times.py <run id> [<run id> …]

Each `build-test` job's log lists its slowest tests (`slowest_tests.py`); a test's time is
its median over the runs given, each job's runner speed divided out. Give several, since
runners differ by half and a job's speed is read from tests another job ran too. A test no
given run lists keeps its old line, so name full runs: a narrowed one times only a part.
"""

from __future__ import annotations

import json
import subprocess
import sys

import ghrest
from shards import times


def gh(path: str) -> str:
    return subprocess.run(["gh", "api", path], check=True, capture_output=True, text=True).stdout


def main(runs: list[str]) -> int:
    if not runs:
        print(__doc__)
        return 2
    repo = ghrest.slug()
    logs = []
    for run in runs:
        jobs = json.loads(gh(f"repos/{repo}/actions/runs/{run}/jobs?per_page=100"))["jobs"]
        logs += [gh(f"repos/{repo}/actions/jobs/{job['id']}/logs") for job in jobs
                 if job["name"].startswith("build-test")]
    found = times.merged(logs)
    times.TABLE.write_text(times.write({**(times.load() if times.TABLE.exists() else {}), **found}))
    print(f"{times.TABLE}: {len(found)} tests timed by {len(logs)} logs")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
