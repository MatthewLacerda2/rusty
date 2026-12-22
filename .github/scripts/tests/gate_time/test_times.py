"""`gate_stamp`'s times (#2958): the `gate-time:` lines and the `gates-summary:` line."""

from __future__ import annotations

import contextlib
import io
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import gate_stamp


def run(*argv: str) -> str:
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        gate_stamp.main(list(argv))
    return out.getvalue()


class Times(unittest.TestCase):
    def setUp(self):
        tmp = Path(tempfile.mkdtemp())
        self.addCleanup(lambda: [p.unlink() for p in tmp.rglob("*") if p.is_file()])
        for name, value in (("DIR", tmp), ("PENDING", tmp / ".begun"), ("TIMES", tmp / ".times"), ("LAST", tmp / ".last")):
            patcher = mock.patch.object(gate_stamp, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        self.now = 1000.0
        clock = mock.patch.object(gate_stamp, "clock", lambda: self.now)
        clock.start()
        self.addCleanup(clock.stop)
        state = mock.patch.object(gate_stamp, "state", lambda: "abc clean")
        state.start()
        self.addCleanup(state.stop)

    def test_a_gate_begun_and_ended_prints_its_seconds(self):
        run("begin", "clippy")
        self.now += 140
        self.assertEqual(run("end", "clippy"), "gate-time: clippy 140s\n")
        self.assertEqual((gate_stamp.DIR / "clippy").read_text(), "abc clean\n")  # the stamp holds no time

    def test_a_failed_test_part_still_prints_its_lap_and_is_not_stamped(self):
        run("reset")
        run("begin", "test-default", "test-dev1")
        self.now += 310
        self.assertEqual(run("lap", "test-default"), "gate-time: test-default 310s\n")
        self.now += 20
        self.assertEqual(run("lap", "test-dev1"), "gate-time: test-dev1 20s\n")
        run("end-test", "dev1", "default", "dev1")
        self.assertTrue((gate_stamp.DIR / "test-default").is_file())
        self.assertFalse((gate_stamp.DIR / "test-dev1").exists())

    def test_a_test_part_over_the_limit_warns_and_no_other_lap_does(self):
        run("reset")
        for name, seconds, warns in (("test-dev1", gate_stamp.PART_LIMIT, False), ("fmt", 500, False),
                                     ("test-dev2", gate_stamp.PART_LIMIT + 1, True)):
            with self.subTest(name=name, seconds=seconds):
                self.now += seconds
                out = run("lap", name)
                self.assertEqual("warning:" in out, warns, out)
                self.assertEqual("cloud-brief.md" in out, warns, out)

    def test_the_summary_lists_each_lap_and_a_total_and_clears_them(self):
        run("reset")
        self.now += 2
        run("lap", "fmt")
        self.now += 1
        run("lap", "size")
        with mock.patch.dict("os.environ", {"RUSTC_WRAPPER": ""}):  # no sccache: no cache part
            self.assertEqual(run("summary"), "gates-summary: fmt 2s, size 1s, total 3s\n")
            self.assertEqual(run("summary"), "gates-summary: total 0s\n")

    def test_the_cache_part_reads_sccache_only_when_it_wraps_rustc(self):
        stats = "Compile requests                    120\nCache hits                           90\n"
        done = mock.Mock(returncode=0, stdout=stats)
        with mock.patch.dict("os.environ", {"RUSTC_WRAPPER": "/usr/bin/sccache"}), \
                mock.patch.object(gate_stamp.subprocess, "run", return_value=done):
            self.assertEqual(gate_stamp.cache_part(), ", cache 90/120")
            self.assertEqual(gate_stamp.summary_line([("fmt", 2)], gate_stamp.cache_part()),
                             "gates-summary: fmt 2s, total 2s, cache 90/120")
        with mock.patch.dict("os.environ", {"RUSTC_WRAPPER": ""}):
            self.assertEqual(gate_stamp.cache_part(), "")

    def test_an_sccache_that_errors_drops_the_cache_part(self):
        with mock.patch.dict("os.environ", {"RUSTC_WRAPPER": "sccache"}):
            with mock.patch.object(gate_stamp.subprocess, "run", side_effect=OSError):
                self.assertEqual(gate_stamp.cache_part(), "")
            with mock.patch.object(gate_stamp.subprocess, "run", return_value=mock.Mock(returncode=1, stdout="")):
                self.assertEqual(gate_stamp.cache_part(), "")
            with mock.patch.object(gate_stamp.subprocess, "run", return_value=mock.Mock(returncode=0, stdout="nonsense")):
                self.assertEqual(gate_stamp.cache_part(), "")
