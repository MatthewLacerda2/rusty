#!/usr/bin/env python3
"""The least memory a runner had free while the suite ran (#2363).

The `gpu` test group's cap (`.config/nextest.toml`) is how many headless renderers
exist at once, and a software adapter (lavapipe) allocates each in system RAM, so
raising the cap is only safe with the runner's memory in view. A suite job builds
its tests first (`cargo nextest run --no-run`), so rustc and the linker are not
sampled, starts this in the background for the run itself, and the "Slowest
tests" step prints the result beside the shard's accounting:

    python3 .github/scripts/memory_floor.py watch mem-floor.txt &   # after the build
    python3 .github/scripts/memory_floor.py report mem-floor.txt    # after the suite

`watch` samples every second and rewrites the file with the lowest available
memory seen, the total, the sample count and the samples it could not read;
`report` prints one `memory:` line. A sample that fails keeps the floor already
collected and the watch goes on. Each rewrite goes to a temporary file renamed
over the last, so the `kill` that ends the watch never leaves a half-written one.
Available memory is Linux's `MemAvailable` (`/proc/meminfo`): what the kernel
can hand out without swapping. A sampler that could not read the memory, or never ran, prints why and
exits 0: this informs, it never gates.
"""

from __future__ import annotations

import os
import re
import sys
import time
from pathlib import Path

def linux(meminfo: str) -> tuple[int, int]:
    """(available, total) KiB from `/proc/meminfo`'s text."""
    fields = dict(re.findall(r"^(\w+):\s+(\d+) kB$", meminfo, flags=re.M))
    return int(fields["MemAvailable"]), int(fields["MemTotal"])


def sample() -> tuple[int, int]:
    """This machine's (available, total) KiB."""
    return linux(Path("/proc/meminfo").read_text())


def lower(floor: tuple[int, int, int] | None, now: tuple[int, int]) -> tuple[int, int, int]:
    """The floor (lowest available, total, samples) after one more sample."""
    if floor is None:
        return now[0], now[1], 1
    return min(floor[0], now[0]), now[1], floor[2] + 1


def line(text: str) -> str:
    """The `memory:` line for a floor file's text."""
    try:
        least, total, samples, failed = (int(v) for v in text.split())
    except ValueError:
        return (f"memory: no floor ({text.strip()!r} is not "
                "`<least KiB> <total KiB> <samples> <unreadable samples>`)")
    gib = 1024 * 1024
    missed = f", {failed} unreadable" if failed else ""
    return (f"memory: at least {least / gib:.1f} GiB of {total / gib:.1f} GiB available "
            f"({100 * least / total:.0f}%) over {samples} one-second samples during the tests{missed}")


def write(path: Path, text: str) -> None:
    """Replace `path` with `text` whole: a temporary file, then a rename."""
    tmp = path.with_name(path.name + ".tmp")
    tmp.write_text(text)
    os.replace(tmp, path)


def record(floor: tuple[int, int, int] | None, failed: int, err: str) -> str:
    """The floor file's text: the floor and the failed count, or why there is none."""
    if floor is None:
        return f"unreadable: {err}\n"
    return " ".join(map(str, (*floor, failed))) + "\n"


def watch(path: Path, interval: float = 1.0, read=sample, samples: int | None = None) -> None:
    """Sample until killed (or `samples` times, for a test), keeping the floor
    across a sample that fails."""
    floor, failed, err = None, 0, ""
    while samples is None or samples > 0:
        try:
            floor = lower(floor, read())
        except (OSError, KeyError, TypeError, ValueError) as e:
            failed, err = failed + 1, str(e)
        write(path, record(floor, failed, err))
        samples = None if samples is None else samples - 1
        time.sleep(interval)


def main(argv: list[str]) -> int:
    if len(argv) != 3 or argv[1] not in ("watch", "report"):
        print(f"usage: {argv[0]} watch|report <file>", file=sys.stderr)
        return 2
    path = Path(argv[2])
    if argv[1] == "watch":
        watch(path)
        return 0
    try:
        print(line(path.read_text()))
    except OSError as err:
        print(f"memory: no floor ({err})")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
