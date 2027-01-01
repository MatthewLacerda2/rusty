"""`shard_run.py` runs its shard by name, passes an empty one and refuses a wrong one;
`shards/times.py` reads the logs CI writes."""

from __future__ import annotations

import io
import unittest
from contextlib import redirect_stdout
from unittest import mock

import shard_run
from shards import deal, times

RUN = ["cargo", "nextest", "run", "--features", "dev", "--no-tests=pass"]
TESTS = [("rusty-a", "one"), ("rusty-a", "two")]


def run(argv: list[str], *listings) -> tuple[int | None, list[str], str]:
    """The exit code, the command exec'd and what was printed, nextest's listings stubbed."""
    said = io.StringIO()
    with mock.patch.object(shard_run, "listing", side_effect=[(t, set()) for t in listings]), \
         mock.patch.object(shard_run.os, "execvp") as execvp, redirect_stdout(said):
        code = shard_run.main(argv)
    return code, execvp.call_args.args[1] if execvp.called else [], said.getvalue()


class Run(unittest.TestCase):
    def test_it_runs_its_tests_by_name_in_place_of_the_filterset(self):
        argv = ["--partition", "count:1/1", *RUN, "-E", "package(=rusty-a)"]
        _, command, _ = run(argv, TESTS, TESTS)
        self.assertEqual(command, [*RUN, "-E", "binary_id(=rusty-a) & (test(=one)|test(=two))"])

    def test_a_shard_left_with_nothing_runs_nothing_and_passes(self):
        _, command, _ = run(["--partition", "count:3/6", *RUN[:-1], "-E", "none()"], [])
        self.assertEqual(command[-3:], ["--no-tests=pass", "-E", "none()"])

    def test_it_fails_when_nextest_reads_the_names_as_other_tests(self):
        code, command, said = run(["--partition", "count:1/1", *RUN], TESTS, TESTS[:1])
        self.assertEqual((code, command), (1, []))
        self.assertIn("other tests", said)

    def test_it_fails_a_whole_suite_that_lists_nothing(self):
        self.assertEqual(run(["--partition", "count:1/6", *RUN], [])[:2], (1, []))

    def test_it_refuses_a_split_it_cannot_read(self):
        for argv in (["--partition", "count:7/6", *RUN], ["--partition", "hash:1/6", *RUN], RUN):
            with self.subTest(argv=argv), self.assertRaises(SystemExit):
                shard_run.parse(argv)


class Times(unittest.TestCase):
    def test_a_tests_time_is_its_median_over_the_logs(self):
        row = "2027-01-01T00:00:00Z   {}s  rusty-a {}\n"
        logs = [row.format("10.000", "slow") + row.format("0.100", "quick"), row.format("20.000", "slow"),
                row.format("90.000", "slow")]
        self.assertEqual(times.merged(logs), {("rusty-a", "slow"): 20.0})
        self.assertEqual(times.read(times.write(times.merged(logs))), {("rusty-a", "slow"): 20.0})

    def test_a_slow_runner_does_not_make_its_tests_look_heavy(self):
        def log(factor: float, *names: str) -> str:
            return "".join(f"2027-01-01T00:00:00Z   {10 * factor:.3f}s  rusty-a {n}\n" for n in names)

        found = times.merged([log(1, "a", "b"), log(1, "b", "c"), log(2, "a", "c", "only_slow")])
        self.assertAlmostEqual(found[("rusty-a", "only_slow")], 10.0, delta=0.1)  # 20 uncorrected

    def test_the_committed_table_reads(self):
        self.assertTrue(all(s >= 0 and binary and name for (binary, name), s in times.load().items()))
        self.assertGreater(len(times.load()), deal.CI_SHARDS)


if __name__ == "__main__":
    unittest.main()
