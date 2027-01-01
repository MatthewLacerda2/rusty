"""`make test`'s parts add up to each whole suite, no test twice.

`--partition count:k/n`, nextest's own or `shard_run.py`'s, puts each test in one of
`n` parts, so a suite's parts cover it exactly once when they run `count:1/n` to
`count:n/n`. The real recipe is run here,
`cargo` stubbed to log its arguments: once whole, and once a part at a time, by the
names `make gates` and the ready hook read (`gate_mirror.test_parts`).
"""

from __future__ import annotations

import os
import subprocess
import tempfile
import unittest
from pathlib import Path

import gate_mirror

MAKEFILE = (gate_mirror.ROOT / "Makefile").read_text()
PARTS = gate_mirror.test_parts(MAKEFILE)


def runs(makefile: str, part: str = "") -> list[str]:
    """The `cargo` calls `make test PART=<part>` makes, one line of arguments each."""
    with tempfile.TemporaryDirectory() as tmp:
        log = Path(tmp, "log")
        for name in ("cargo", "cargo-nextest", "python3"):
            Path(tmp, name).write_text(f'#!/bin/sh\necho "$@" >> {log}\n')
            Path(tmp, name).chmod(0o755)
        Path(tmp, "Makefile").write_text(makefile)
        env = {k: v for k, v in os.environ.items() if not k.startswith(("MAKE", "MFLAGS"))}
        env["PATH"] = f"{tmp}{os.pathsep}{env['PATH']}"
        quiet = [f"{name}=true" for name in ("STAMP", "STAMP_RESET", "STAMP_SUMMARY")]
        subprocess.run(["make", "-s", "-f", str(Path(tmp, "Makefile")), "test", f"PART={part}",
                        "PROPTEST_RNG_SEED=1", *quiet], cwd=gate_mirror.ROOT, env=env, check=True,
                       capture_output=True)
        return log.read_text().splitlines()


def gaps(makefile: str, calls: list[str]) -> list[str]:
    """What keeps `calls` from running each partitioned suite once, in the split."""
    splits = gate_mirror.test_parts(makefile)
    found = []
    for suite, dev in (("default", False), ("dev", True)):
        n = sum(p.startswith(suite) and p[len(suite):].isdigit() for p in splits)
        values = [c.split("--partition ")[1].split()[0] for c in calls
                  if "--partition" in c and ("--features dev" in c) == dev]
        if sorted(values) != sorted(f"count:{k}/{n}" for k in range(1, n + 1)):
            found.append(f"{suite}: runs {values}, not count:1/{n} to count:{n}/{n} once each")
    return found


class TestParts(unittest.TestCase):
    def test_a_whole_run_runs_each_suite_once(self):
        self.assertEqual(gaps(MAKEFILE, runs(MAKEFILE)), [])

    def test_the_parts_run_one_by_one_are_the_whole_run(self):
        by_part = [call for part in PARTS for call in runs(MAKEFILE, part)]
        self.assertEqual(sorted(by_part), sorted(runs(MAKEFILE)))
        for part in PARTS[:-1]:
            with self.subTest(part=part):
                self.assertEqual(len(runs(MAKEFILE, part)), 1)

    def test_flags_a_loop_that_leaves_a_part_out_or_runs_one_twice(self):
        for old, new in (("$$(seq $(DEV_SPLIT))", "$$(seq 2 $(DEV_SPLIT))"),
                         ("$$(seq $(DEFAULT_SPLIT))", "1 1")):
            with self.subTest(new=new):
                self.assertIn(f"for k in {old}", MAKEFILE)
                broken = MAKEFILE.replace(f"for k in {old}", f"for k in {new}")
                self.assertNotEqual(gaps(broken, runs(broken)), [])


if __name__ == "__main__":
    unittest.main()
