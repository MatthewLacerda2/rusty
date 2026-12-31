"""A narrowed shard holds other tests than the full run's (#3335): a suite's shards count as one set."""

from __future__ import annotations

import unittest

from ready_gate import missing

HEAD, A, B = "a" * 40, "b" * 40, "c" * 40
DEV = [f"test-dev{k}" for k in range(1, 9)]
RED = "test-dev4"


def asked(sha: str) -> set | None:
    """Since `A` the fix `B` can break every shard; since `B` and `HEAD`, nothing."""
    return {A: set(DEV), B: set(), HEAD: set()}.get(sha)


def full(sha: str, gates: list[str] = DEV) -> dict:
    return {gate: (sha, True) for gate in gates}


def narrow(since: str, gates: list[str] = DEV) -> dict:
    return {f"{gate}.since": (HEAD, True, since) for gate in gates}


class Shards(unittest.TestCase):
    def setUp(self):
        self.others = [gate for gate in DEV if gate != RED]
        self.mixed = {**full(A, self.others), **full(HEAD, [RED])}

    def test_a_full_shard_does_not_stand_beside_narrowed_runs_of_the_others(self):
        gaps = missing(DEV, {**self.mixed, **narrow(A, self.others)}, asked)
        self.assertEqual([(gate, since) for gate, _, since in gaps], [(RED, A)])

    def test_after_a_red_shard_it_runs_in_full_and_all_run_narrowed(self):
        gaps = missing(DEV, full(A, self.others), asked)
        self.assertEqual([(gate, since) for gate, _, since in gaps],
                         [(gate, A) for gate in DEV[:3]] + [(RED, None), (RED, A)] + [(gate, A) for gate in DEV[4:]])
        self.assertEqual(missing(DEV, {**self.mixed, **narrow(A)}, asked), [])

    def test_narrowed_runs_need_each_shards_full_run(self):
        self.assertEqual([gate for gate, _, _ in missing(DEV, {**full(A, self.others), **narrow(A)}, asked)], [RED])

    def test_every_shard_full_at_head_or_narrowed_since_the_full_runs_passes(self):
        self.assertEqual(missing(DEV, full(B), asked), [])
        self.assertEqual(missing(DEV, {**full(A), **narrow(A)}, asked), [])
        self.assertEqual(missing(DEV, {"gates": (A, True), **narrow(A)}, asked), [])

    def test_the_default_suites_parts_are_a_set_of_their_own(self):
        defaults = ["test-default1", "test-default2"]
        asked_all = lambda sha: {A: {*defaults, *DEV}, B: set(), HEAD: set()}.get(sha)
        stamps = {**full(A, defaults), **full(HEAD, defaults[1:]), **narrow(A, defaults[:1])}
        gaps = missing(defaults, stamps, asked_all)
        self.assertEqual([(gate, since) for gate, why, since in gaps], [("test-default2", A)])
        self.assertIn("the `default` parts are one set", gaps[0][1])
        self.assertEqual(missing([*defaults, *DEV], {**full(HEAD), **stamps, **narrow(A, defaults)}, asked_all), [])

    def test_narrowed_runs_since_two_commits_are_no_set(self):
        stamps = {**full(A), **narrow(A, DEV[:4]), **narrow(B, DEV[4:])}
        self.assertEqual([gate for gate, _, _ in missing(DEV, stamps, asked)], DEV[4:])


if __name__ == "__main__":
    unittest.main()
