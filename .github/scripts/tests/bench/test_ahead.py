#!/usr/bin/env python3
"""#3131: `BUILD=1` builds both trees and stops, the run after it builds nothing while neither
head moved, and beside `make test-gpu` it takes half the cores and asks for memory."""

from __future__ import annotations

import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from bench import ahead, built, gpu_tree, refuse, space, trees
from merging.watch import lock as flock
from tests.bench.test_stress_flow import Fake, bench_ab


class Real(Fake):
    """`Fake` with builds that leave their binaries behind, as cargo does."""

    def __init__(self):
        super().__init__()
        self.heads, self.seen = ("m" * 40, "p" * 40), []
        (self.root / ".git").mkdir()

    def take(self, *a, **kw):
        tree = super().take(*a, **kw)
        tree.mkdir(parents=True, exist_ok=True)
        return tree

    def main(self, *argv):
        def build(tree, bins, jobs=None):
            self.log.append(("build", tree.name, bins))
            self.seen.append((jobs, flock.written(self.root / refuse.LOCK)))
            (tree / "target/release").mkdir(parents=True, exist_ok=True)
            for name in bins:
                (tree / "target/release" / name).write_text("bin")
            return tree / "target/release" / bins[0]

        patched = {"trees.build": build, "trees.fetch": lambda pr, again: self.heads}
        with mock.patch.dict("os.environ"), mock.patch.object(ahead.os, "cpu_count", lambda: 16):
            os.environ.pop("CARGO_BUILD_JOBS", None)
            return super().main(*argv, over=patched)

    def builds(self):
        return [e[1] for e in self.log if e[0] == "build"]


class Ahead(unittest.TestCase):
    def test_build_alone_builds_both_trees_and_times_nothing(self):
        fake = Real()
        code, said = fake.main("--build")
        self.assertEqual(code, 0, said)
        self.assertEqual(fake.builds(), ["bench-main", "pr-7-head"])
        self.assertEqual([e[0] for e in fake.log if e[0] in ("run", "ask")], [])
        self.assertFalse((fake.root / "out/bench/ab/pr-7/table.md").exists(), "no table of no legs")
        self.assertEqual({jobs for jobs, _ in fake.seen}, {8}, "half the cores")
        self.assertTrue(all(refuse.only_builds(holder) for _, holder in fake.seen), fake.seen)

    def test_the_run_after_it_builds_nothing_until_a_head_moves(self):
        fake, project = Real(), str(Path(tempfile.mkdtemp()))
        fake.main("--build")
        fake.log.clear()
        code, said = fake.main("--project", project, "--stress")
        self.assertEqual(code, 0, said)
        self.assertEqual(fake.builds(), [])
        self.assertIn("already built", said)
        fake.heads = ("m" * 40, "q" * 40)
        fake.main("--project", project)
        self.assertEqual(fake.builds(), ["pr-7-head"], "main did not move")

    def test_a_build_that_failed_is_built_again(self):
        tree = Path(tempfile.mkdtemp())
        (tree / "target/release").mkdir(parents=True)
        (tree / "target/release/play").write_text("old")

        def ok(tree, bins):
            return tree / "target/release/play"

        def broken(tree, bins):
            raise RuntimeError("no")

        with mock.patch.object(trees, "build", ok):
            built.build(tree, ["a"], ("play",), lambda line: None)
        with mock.patch.object(trees, "build", broken), self.assertRaises(RuntimeError):
            built.build(tree, ["b"], ("play",), lambda line: None)
        self.assertEqual(built.noted(tree, ["a"]), set(), "the binary may be half of `b`'s")


class BesideTestGpu(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp())
        (self.root / ".git").mkdir()

    def hold(self, path: Path):
        handle, _ = flock.hold(path)
        self.addCleanup(handle.close)
        return handle

    def test_test_gpu_starts_beside_a_build_and_not_beside_a_timed_run(self):
        handle = self.hold(self.root / refuse.LOCK)
        self.assertIn("bench-ab", gpu_tree.bench_refusal(self.root))
        ahead.mark(handle, 7)
        self.assertIsNone(gpu_tree.bench_refusal(self.root))

    def test_short_of_memory_it_refuses_beside_a_test_run(self):
        self.hold(self.root / ".git" / gpu_tree.LOCK)
        meminfo = self.root / "meminfo"
        meminfo.write_text("MemAvailable: 1048576 kB\n")
        with mock.patch.object(space, "MEMINFO", meminfo), self.assertRaises(SystemExit) as stop:
            bench_ab.settled(1, bench_ab.Gate(True), self.root, True)
        self.assertIn("1.0 GiB of memory", str(stop.exception.code))

    def test_with_room_it_goes_on_counting_the_test_runs_build(self):
        self.hold(self.root / ".git" / gpu_tree.LOCK)
        with mock.patch.object(ahead, "memory_refusal", lambda: None):
            beside = bench_ab.settled(1, bench_ab.Gate(False), self.root, True)
        self.assertEqual(beside, [(trees.path(self.root, "test-gpu"), "debug")])

    def test_a_bench_is_not_a_compiler(self):
        self.assertEqual(ahead.benches("1 cargo\n2 play\n3 rustc\n", 0), ["play (PID 2)"])


if __name__ == "__main__":
    unittest.main()
