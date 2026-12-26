#!/usr/bin/env python3
"""#3131: `make test-gpu` started **while** a `BUILD=1` runs counts that build on the disk
and asks for memory, for one PR and for several."""

from __future__ import annotations

import tempfile
import unittest
from pathlib import Path
from unittest import mock

from bench import ahead, gpu_share, refuse, space
from merging.watch import lock as flock
from tests.bench.test_gpu_tree import Repo

GIB = space.GIB


class Beside(unittest.TestCase):
    def setUp(self):
        self.repo = Repo()
        handle, _ = flock.hold(self.repo.root / refuse.LOCK)
        self.addCleanup(handle.close)
        ahead.mark(handle, 9)
        self.meminfo = Path(tempfile.mkdtemp()) / "meminfo"
        patched = mock.patch.object(space, "MEMINFO", self.meminfo)
        patched.start()
        self.addCleanup(patched.stop)
        self.available(32)

    def available(self, gib: int):
        self.meminfo.write_text(f"MemAvailable: {gib * 1024 * 1024} kB\n")

    def one(self, free: int):
        return gpu_share.gpu_tree.prepare(self.repo.root, 7, free=lambda _: free * GIB)

    def several(self, free: int):
        tree = gpu_share.Tree(self.repo.root, free=lambda _: free * GIB)
        tree.at(self.repo.main, [self.repo.main], "the shared run")

    def test_both_builds_are_counted_on_the_disk(self):
        for run in (self.one, self.several):
            # 15 GiB holds the tests' build and the headroom alone, not the BUILD=1 beside them
            with self.assertRaisesRegex(RuntimeError, "bench-main/target/release.*pr-9-head/target/release"):
                run(15)
            run(19)

    def test_short_of_memory_the_tests_do_not_start(self):
        self.available(4)
        for run in (self.one, self.several):
            with self.assertRaisesRegex(RuntimeError, "PR=9 BUILD=1.*4.0 GiB of memory"):
                run(100)


if __name__ == "__main__":
    unittest.main()
