"""`make bench-ab PR=<n> BUILD=1` (#3131): both trees compiled and nothing timed.

Nothing is timed, so this build may run **beside `make test-gpu PR=`**, whose
tests do not depend on speed: it takes half the cores ([`jobs`]), and beside a
live test run it starts only with `space.MEMORY` available and with room on the disk
for that run's build too; a test run started second asks the same of this build
(`gpu_tree.beside_a_build`). It holds the timed-run lock, so no timed run starts
beside it, and marks the lock as a build's ([`mark`]), which `test-gpu` lets
through (`gpu_tree.bench_refusal`). With no test run going it still waits for a
bench on the machine to end, which its compile would skew.
"""

from __future__ import annotations

import os
from pathlib import Path

from bench import gpu_tree, refuse, space, trees
from merging.watch import lock as flock

def jobs(env=None, cores: int | None = None) -> int | None:
    """Half the cores for cargo, `None` where `CARGO_BUILD_JOBS` is already set."""
    env = os.environ if env is None else env
    return None if "CARGO_BUILD_JOBS" in env else max(1, (cores or os.cpu_count() or 2) // 2)


def mark(handle, *prs: int) -> None:
    """Says in the held timed-run lock that this holder only builds (`refuse.only_builds`)."""
    handle.seek(0)
    handle.truncate()
    handle.write(f"{refuse.build_mark(os.getpid(), *prs)}\n")
    handle.flush()


def testing(root: Path) -> bool:
    """Whether a `make test-gpu PR=` run is going."""
    return flock.holder(trees.common_dir(root) / gpu_tree.LOCK) is not None


def benches(ps: str, me: int) -> list[str]:
    """The benches among `refuse.busy`'s finds: what a compile beside them would skew."""
    return [found for found in refuse.busy(ps, me) if found not in refuse.compilers(ps, me)]


def memory_refusal() -> str | None:
    """Why this build must not start beside a test run for lack of memory, or `None`."""
    left = space.short_of_memory()
    if left is None:
        return None
    return (f"a `make test-gpu` run is going and {space.gib(left)} of memory is available, under the "
            f"{space.gib(space.MEMORY)} a build beside it needs: run BUILD=1 after it")
