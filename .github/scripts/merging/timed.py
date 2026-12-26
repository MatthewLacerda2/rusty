"""A merge-queue compile and a timed leg never share the machine (#3131).

On the operator's desktop the queue ran its local `cargo check` while `make
bench-ab PR=3113` timed the pull request's leg: that leg's three runs spread
from 4.48 to 5.39 ms in `renderer_ms` against 4.48 to 4.70 on `main`, a stage
the change does not touch read 11% slower, and the whole run was repeated.
`bench-ab` looked for a compiler only between legs, so it saw the check after
the harm.

Two `flock`s in the repository's common git directory, which every worktree
shares; the kernel drops both when their process dies, however it dies, so a
dead holder never blocks and no PID file decides anything:

- [`LEG`]: `bench-ab` holds it exclusive while one leg (or one yard run) is
  timed; a queue compile holds it shared, so two compiles never wait for each
  other.
- [`WANTED`]: a queue compile holds it shared from the moment it asks until it
  has compiled. `bench-ab` starts no leg while it is held: `flock` is not fair,
  so without it the next leg would take [`LEG`] back before the queue's next
  poll.

**Who yields.** `bench-ab` yields between legs: it starts none while a compile
wants the machine, for up to `refuse.LIMIT`, then goes on to its busy check,
which refuses beside a compiler as it always did. The queue yields during a
leg: it waits up to [`LIMIT`] for the leg to end, then compiles anyway and says
so, and `bench-ab` sees the compiler and times that leg again (`bench/alone.py`).
Neither waits for the other for good. With no `bench-ab` running both locks are
free, and a compile starts at once and says nothing.
"""

from __future__ import annotations

import contextlib
import fcntl
import os
import subprocess
import time
from pathlib import Path

LEG = "timed-leg.lock"
WANTED = "timed-leg.wanted"
# How long a queue compile waits for a leg before it goes on. A leg of a game's
# scenes is minutes; past this the queue has waited long enough.
LIMIT = 1200.0
POLL = 2.0
# The clock and the sleep both sides wait with, so a test drives a fake one.
CLOCK = time.monotonic
SLEEP = time.sleep


def common_dir(work: str) -> Path | None:
    """The git directory every worktree of `work`'s repository shares, `None` outside one."""
    try:
        done = subprocess.run(["git", "-C", work, "rev-parse", "--path-format=absolute", "--git-common-dir"],
                              capture_output=True, text=True, check=False)
    except OSError:
        return None
    return Path(done.stdout.strip()) if done.returncode == 0 and done.stdout.strip() else None


def _open(path: Path):
    return os.fdopen(os.open(path, os.O_RDWR | os.O_CREAT, 0o644), "r+")  # state-ok: an flock, never written


def _take(handle, mode: int) -> bool:
    try:
        fcntl.flock(handle, mode | fcntl.LOCK_NB)
    except BlockingIOError:
        return False
    return True


def _poll(ready, limit: float) -> bool:
    """`ready()` asked every [`POLL`] s until it says yes (True) or `limit` s have passed (False)."""
    start = CLOCK()
    while not ready():
        if CLOCK() - start >= limit:
            return False
        SLEEP(POLL)
    return True


@contextlib.contextmanager
def compiling(common: Path | None, say):
    """The queue's side: held around a compile, after waiting out the timed leg in progress."""
    if common is None:
        yield
        return
    with _open(common / WANTED) as wanted, _open(common / LEG) as leg:
        # Blocks only for the instant `bench-ab` probes it.
        fcntl.flock(wanted, fcntl.LOCK_SH)
        if not _take(leg, fcntl.LOCK_SH):
            say(f"waiting for a timed leg of `make bench-ab` to end before compiling "
                f"(up to {LIMIT / 60:.0f} min).")
            start = CLOCK()
            if _poll(lambda: _take(leg, fcntl.LOCK_SH), LIMIT):
                say(f"the timed leg ended after {CLOCK() - start:.0f} s; compiling.")
            else:
                say(f"waited {CLOCK() - start:.0f} s and a timed leg still runs: compiling anyway; "
                    "`bench-ab` times that leg again.")
        yield


@contextlib.contextmanager
def leg(common: Path | None, say, limit: float):
    """`bench-ab`'s side: held while one leg is timed, after letting in a compile that waits.

    Past `limit` s it goes on without the lock: the busy check that follows refuses beside a compiler."""
    if common is None or not common.is_dir():
        yield
        return
    with _open(common / WANTED) as wanted, _open(common / LEG) as held:
        def free() -> bool:
            if not _take(wanted, fcntl.LOCK_EX):
                return False
            fcntl.flock(wanted, fcntl.LOCK_UN)
            return _take(held, fcntl.LOCK_EX)

        if not free():
            say("bench-ab: the merge queue compiles (or waits to): the next leg starts after it")
            if not _poll(free, limit):
                say(f"bench-ab: waited {limit:.0f} s for the merge queue's compile; going on to the busy check")
        yield
