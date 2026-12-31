#!/usr/bin/env python3
"""The stamps the gates write, and the ready-gate hook reads (#2787).

"A ready PR claims it passes" (root `CLAUDE.md`) was held by nothing: a coder
readied #2723 after a `make test` cut off by `timeout` at about 7,865 of 8,472
tests. So each gate verb that passes leaves a stamp, `target/gates/<gate>`, and
`.claude/hooks/ready-gate.sh` (`ready_gate.py`) refuses to ready a pull request
whose gates are not stamped at its head.

A stamp is one line, `<HEAD sha> clean|dirty`: the commit the gate ran on and
whether the tree held anything git does not (an edit, a new file). It holds no
time and nothing machine-specific. Times only print (#2958): the start time lives
in `.begun/<gate>`, deleted by `end`, and `target/gates/.times` keeps the laps of
one run for its `gates-summary:` line, which is the last line `make gates`,
`make quick-gates` and `make test` print. The state is taken when the gate *begins*
(`begin`, which also deletes the old stamp, so a gate that fails leaves none) and
the stamp is written when it passes (`end`) only if the state is the same then: a
commit or an edit made while it ran leaves no stamp, since the gate tested
neither tree. A step run over the commits since `<sha>` alone (`gate_run.py`'s
`--since`) stamps `<gate>.since`, its line ending in `<sha>`, beside the full run's.

    gate_stamp.py begin <gate>...         delete each stamp, note the state
    gate_stamp.py end <gate>...           stamp each begun gate, if the state held
    gate_stamp.py end-test <failed> <part>...
                                          `make test`'s parts: stamp `test-<part>`
                                          for each part no entry of `<failed>` names
    gate_stamp.py reset                   start a run's laps
    gate_stamp.py lap <name>              print `gate-time:` for the time since the last lap, and
                                          a warning for a test part over `PART_LIMIT`
    gate_stamp.py summary                 print the run's `gates-summary:` line

`end` always exits 0: a gate's verdict is its own exit, never the stamp's.
Stdlib only.
"""

from __future__ import annotations

import os
import re
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DIR = ROOT / "target" / "gates"
PENDING = DIR / ".begun"
TIMES = DIR / ".times"  # one `<name> <seconds>` line per lap of the run in progress
LAST = DIR / ".last"  # when the last lap ended
#: The seconds past which a part of `make test` is close to a cloud tool call's ten
#: minutes. A signal: it never fails the run.
PART_LIMIT = 420
SINCE = ".since"  # the suffix of a narrowed run's stamp


def git(*args: str) -> str | None:
    run = subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True)
    return run.stdout if run.returncode == 0 else None


def state() -> str | None:
    """`<HEAD sha> clean|dirty` for this checkout, or `None` when git cannot say."""
    head, status = git("rev-parse", "HEAD"), git("status", "--porcelain")
    if head is None or status is None:
        return None
    return f"{head.strip()} {'dirty' if status.strip() else 'clean'}"


def parse(text: str | None) -> tuple | None:
    """A stamp's (sha, clean), a narrowed one's (sha, clean, since), or `None` for a stamp
    that is missing or malformed."""
    parts = (text or "").split()
    if len(parts) not in (2, 3) or parts[1] not in ("clean", "dirty"):
        return None
    if len(parts) == 3 and not re.fullmatch(r"[0-9a-f]{40}", parts[2]):
        return None
    return (parts[0], parts[1] == "clean", *parts[2:])


def read(gate: str, where: Path = DIR) -> tuple | None:
    path = where / gate
    return parse(path.read_text()) if path.is_file() else None


def clock() -> float:
    return time.time()


def record(name: str, seconds: float, at: float) -> None:
    """Print `gate-time:` for a gate and keep it for the summary; `at` is when it ended."""
    seconds_text = f"{max(seconds, 0):.0f}"
    print(f"gate-time: {name} {seconds_text}s")
    DIR.mkdir(parents=True, exist_ok=True)
    with TIMES.open("a") as f:
        f.write(f"{name} {seconds_text}\n")
    LAST.write_text(f"{at}\n")


def reset() -> None:
    TIMES.unlink(missing_ok=True)
    DIR.mkdir(parents=True, exist_ok=True)
    LAST.write_text(f"{clock()}\n")


def lap(name: str) -> None:
    """The time since the last lap (or the reset), for a gate that does not begin and end."""
    now = clock()
    try:
        since = float(LAST.read_text())
    except (OSError, ValueError):
        since = now
    record(name, now - since, now)
    if name.startswith("test-") and now - since > PART_LIMIT:
        print(f"warning: {name} took over {PART_LIMIT}s: each part of `make test` has to fit one cloud tool "
              "call of ten minutes (cloud-brief.md, *The container*). If the build was warm, split the "
              "parts further (`DEFAULT_SPLIT`, `DEV_SPLIT` in the Makefile).")


def cache_part() -> str:
    """`, cache <hits>/<requests>` when sccache wraps rustc; nothing when it does not or errors."""
    if Path(os.environ.get("RUSTC_WRAPPER", "")).name != "sccache":
        return ""
    try:
        run = subprocess.run([os.environ["RUSTC_WRAPPER"], "--show-stats"], capture_output=True, text=True, timeout=30)
        out = run.stdout if run.returncode == 0 else ""
    except (OSError, subprocess.SubprocessError):
        return ""
    count = {}
    for key in ("Compile requests", "Cache hits"):
        m = re.search(rf"^{key}\s+(\d+)\s*$", out, re.MULTILINE)
        if m is None:
            return ""
        count[key] = m.group(1)
    return f", cache {count['Cache hits']}/{count['Compile requests']}"


def summary_line(laps: list[tuple[str, int]], cache: str = "") -> str:
    parts = ", ".join(f"{n} {s}s" for n, s in laps)
    return f"gates-summary: {parts + ', ' if parts else ''}total {sum(s for _, s in laps)}s{cache}"


def summary() -> None:
    laps = []
    for row in (TIMES.read_text().splitlines() if TIMES.is_file() else []):
        name, _, secs = row.rpartition(" ")
        laps.append((name, int(secs)))
    TIMES.unlink(missing_ok=True)
    print(summary_line(laps, cache_part()))


def begin(gates: list[str], now: str | None) -> None:
    PENDING.mkdir(parents=True, exist_ok=True)
    for gate in gates:
        (DIR / gate).unlink(missing_ok=True)
        if now is None:
            (PENDING / gate).unlink(missing_ok=True)
        else:
            (PENDING / gate).write_text(f"{now}\n{clock()}\n")


def end(gates: list[str], now: str | None, timed: bool = True) -> None:
    finished = clock()
    for gate in gates:
        pending = PENDING / gate
        lines = pending.read_text().splitlines() if pending.is_file() else []
        noted = lines[0].strip() if lines else None
        if timed and len(lines) > 1 and gate not in ("gates", "quick-gates"):
            try:
                record(gate, finished - float(lines[1]), finished)
            except ValueError:
                pass
        pending.unlink(missing_ok=True)
        if noted is not None and noted == now:
            DIR.mkdir(parents=True, exist_ok=True)
            (DIR / gate).write_text(noted + "\n")
        else:
            why = "git could not say" if now is None or noted is None else "the tree changed while it ran"
            print(f"gate-stamp: {gate} passed but is not stamped ({why}); the ready hook will ask for it again")


def passed_parts(failed: str, parts: list[str]) -> list[str]:
    """The parts of `make test` that no entry of its `failed` list names: an entry is
    the part's name, or its name and a run (`doc (dev)`)."""
    entries = [e.strip() for e in failed.split(",") if e.strip()]
    return [p for p in parts if not any(e == p or e.startswith(p + " ") for e in entries)]


def main(argv: list[str]) -> int:
    if not argv or argv[0] not in ("begin", "end", "end-test", "reset", "lap", "summary"):
        print(__doc__)
        return 2
    verb, args = argv[0], argv[1:]
    if verb == "reset":
        reset()
    elif verb == "lap":
        lap(args[0])
    elif verb == "summary":
        summary()
    elif verb == "begin":
        begin(args, state())
    elif verb == "end":
        end(args, state())
    else:
        failed, parts = (args[0], args[1:]) if args else ("", [])
        ok = passed_parts(failed, parts)
        end([f"test-{p}" for p in ok], state(), timed=False)  # the recipe laps each part
        for gone in sorted(set(parts) - set(ok)):
            (PENDING / f"test-{gone}").unlink(missing_ok=True)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
