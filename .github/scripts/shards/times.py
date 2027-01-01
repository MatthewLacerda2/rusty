"""`times.tsv`, the seconds each timed test took, and how it is read out of CI's logs.

A line is `seconds<TAB>binary_id<TAB>name`. A stale line costs nothing but balance.
"""

from __future__ import annotations

import re
import statistics
from pathlib import Path

TABLE = Path(__file__).with_name("times.tsv")
#: Tests under this many seconds are left to the guess (`deal.UNTIMED`).
FLOOR = 1.0
#: A row of `slowest_tests.py`'s list in a job's log.
ROW = re.compile(r"Z\s+(\d+\.\d+)s\s+(\S+) (\S+)\s*$", re.M)


def read(text: str) -> dict[tuple[str, str], float]:
    rows = (line.split("\t") for line in text.splitlines() if line and not line.startswith("#"))
    return {(binary, name): float(seconds) for seconds, binary, name in rows}


def load() -> dict[tuple[str, str], float]:
    return read(TABLE.read_text())


def merged(logs: list[str]) -> dict[tuple[str, str], float]:
    """Each test's seconds over the jobs' logs that list it, `FLOOR` up: the median,
    each log's times first divided by its runner's speed, read from the tests it
    shares with the other logs."""
    jobs = [{(binary, name): float(seconds) for seconds, binary, name in ROW.findall(log)} for log in logs]
    slow = [1.0] * len(jobs)
    for _ in range(5):
        seen: dict[tuple[str, str], list[float]] = {}
        for job, factor in zip(jobs, slow):
            for test, seconds in job.items():
                seen.setdefault(test, []).append(seconds / factor)
        mid = {test: statistics.median(s) for test, s in seen.items()}
        shared = [[s / mid[t] for t, s in job.items() if len(seen[t]) > 1 and mid[t] >= FLOOR] for job in jobs]
        slow = [statistics.median(r) if r else 1.0 for r in shared]
        middle = statistics.median(slow or [1.0])
        slow = [factor / middle for factor in slow]
    return {test: s for test, s in mid.items() if s >= FLOOR}


def write(times: dict[tuple[str, str], float]) -> str:
    head = "# seconds\tbinary_id\tname: made by `.github/scripts/shard_times.py`; read by `shard_run.py`.\n"
    return head + "".join(f"{times[t]:.1f}\t{t[0]}\t{t[1]}\n" for t in sorted(times))
