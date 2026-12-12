#!/usr/bin/env python3
"""Build a fresh cloud container's `target/` in the background, before the gates ask (#2792).

Every cloud session starts with an empty `target/`, and a coder's gates were 59% of
a review round's session (`make coder-cost`). Timed in a 4-core container on a
one-line round in one crate, `make round-gates` took about 16.5 minutes from empty,
and about 15 of them were compiling: clippy's three workspace builds about 3.5
minutes, the `default` and `dev` test builds about 8.5 (nextest's `Finished` lines),
while the tests the round picked ran in seconds. The same steps after a second
one-line edit, on the warm `target/`, took about 4 minutes.

So `.claude/hooks/session-start.sh` starts this script detached as the session
begins, and it builds what the gates build while the coder reads and writes: the
workspace's `cargo clippy` lines of the `clippy` recipe, then `$(TEST) --no-run`
for the `default` and `dev` feature sets, then `fuzz-check`'s compile (about a
minute, cold on every run that asks it, into its own `target/fuzz`), each exactly
as the `Makefile` writes it (read from there, so a changed gate changes what is warmed), so cargo reuses every
unit when the gate runs. It runs no gate verb, so it never leaves a gate's stamp,
and it ignores what a build reports: the gate says it. A gate started while it
runs waits on cargo's lock (`Blocking waiting for file lock`) for work it would do
anyway. Left out: `doc` (rustdoc re-documents the workspace on every run, warm or
cold, so warming saves nothing), `tools/lint`'s clippy (its own `target/`, seconds)
and the doctests (seconds). Measured after a 13-minute warm-up and a third one-line
edit, the same round's `make round-gates` took 413 s, against 994 s from empty.

A second start while one runs does nothing (a lock on `target/warm.lock`). The log
is `target/warm.log`; its last line is `warm: finished` with the minutes taken.

    warm_target.py          build, logging to stdout (the hook sends it to the log)
    warm_target.py --plan   print the builds and run nothing

Stdlib only.
"""

from __future__ import annotations

import fcntl
import re
import shlex
import subprocess
import sys
import time
from pathlib import Path

import gate_mirror

ROOT = Path(__file__).resolve().parents[2]
LOCK = ROOT / "target" / "warm.lock"
WORKSPACE_CLIPPY = "cargo clippy "
FUZZ_CHECK = "fuzz_gate.py check"


def builds(makefile: str) -> list[list[str]]:
    """The gates' workspace builds, in the order the gates run them."""
    gates = gate_mirror.makefile_gates(makefile)
    clippy = [shlex.split(c) for c in gates["clippy"]
              if c.startswith(WORKSPACE_CLIPPY) and "--manifest-path" not in c]
    test = shlex.split(re.search(r"^TEST := (.*)$", makefile, re.M)[1])
    # `fuzz-check`'s script, run as by name (always builds): its `$(FUZZ_CHECK)` dropped.
    fuzz = [[w for w in shlex.split(c) if not w.startswith("$(")]
            for c in gates.get("fuzz-check", []) if FUZZ_CHECK in c]
    return clippy + [[*test, "--no-run"], [*test, "--features", "dev", "--no-run"]] + fuzz


def main(argv: list[str]) -> int:
    todo = builds((ROOT / "Makefile").read_text())
    if "--plan" in argv:
        print("".join(f"  {shlex.join(cmd)}\n" for cmd in todo), end="")
        return 0
    LOCK.parent.mkdir(exist_ok=True)
    with open(LOCK, "w") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            print("warm: another warm-up holds target/warm.lock; nothing to do")
            return 0
        start = time.monotonic()
        for cmd in todo:
            began = time.monotonic()
            print(f"== warm: {shlex.join(cmd)}", flush=True)
            code = subprocess.run(cmd, cwd=ROOT).returncode
            print(f"== warm: exit {code} after {time.monotonic() - began:.0f}s", flush=True)
        print(f"warm: finished in {(time.monotonic() - start) / 60:.1f} min", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
