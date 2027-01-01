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
    """Each test's median seconds over the jobs' logs that list it, `FLOOR` up."""
    seen: dict[tuple[str, str], list[float]] = {}
    for log in logs:
        for seconds, binary, name in ROW.findall(log):
            seen.setdefault((binary, name), []).append(float(seconds))
    mid = {test: statistics.median(s) for test, s in seen.items()}
    return {test: s for test, s in mid.items() if s >= FLOOR}


def write(times: dict[tuple[str, str], float]) -> str:
    head = "# seconds\tbinary_id\tname: made by `.github/scripts/shard_times.py`; read by `shard_run.py`.\n"
    return head + "".join(f"{times[t]:.1f}\t{t[0]}\t{t[1]}\n" for t in sorted(times))
