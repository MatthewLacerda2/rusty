"""The deal puts every test in exactly one shard, by time, the same way each time."""

# reads: .config/nextest.toml
from __future__ import annotations

import re
import unittest

import gate_mirror
from shards import deal

BIN = "rusty::integration"
GPU = [(BIN, f"gpu::case_{i}") for i in range(12)]
CPU = [("rusty-a", f"tests::case_{i}") for i in range(60)]
TIMES = {**{t: float(100 - 5 * i) for i, t in enumerate(GPU)}, **{t: 30.0 for t in CPU[:36:6]}}
ALL = GPU + CPU


def dealt(n: int, tests=ALL, times=TIMES):
    return deal.deal(tests, n, times, {t for t in tests if deal.is_gpu(t, {BIN})})


def seconds(shard) -> float:
    return sum(TIMES.get(t, 0.0) for t in shard)


class Deal(unittest.TestCase):
    def test_every_test_is_in_exactly_one_shard(self):
        for n in (1, 5, 6, 12, 100):
            with self.subTest(n=n):
                self.assertEqual(deal.gaps(ALL, dealt(n)), [])

    def test_a_test_in_none_two_or_unlisted_is_flagged(self):
        a, b = CPU[:2]
        self.assertEqual(len(deal.gaps([a, b], [[a], []])), 1)
        self.assertEqual(len(deal.gaps([a], [[a], [a]])), 1)
        self.assertEqual(len(deal.gaps([a], [[a], [b]])), 1)

    def test_the_shards_are_even_where_a_deal_in_turn_is_not(self):
        spread = [seconds(s) for s in dealt(6)]
        self.assertLess(max(spread), 1.2 * sum(spread) / 6)
        in_turn = [seconds(ALL[k::6]) for k in range(6)]
        self.assertGreater(max(in_turn), 1.2 * sum(in_turn) / 6)

    def test_the_gpu_tests_are_spread_first(self):
        gpu = [sum(TIMES.get(t, 0.0) for t in s if t in GPU) for s in dealt(6)]
        self.assertLess(max(gpu), 1.2 * sum(gpu) / 6)

    def test_a_long_cpu_test_takes_no_shards_gpu_share(self):
        long = ("rusty-a", "long")
        gpu = {t: 10.0 for t in GPU}
        shards = dealt(6, tests=[*GPU, long], times={**gpu, long: 100.0})
        self.assertEqual([sum(t in gpu for t in s) for s in shards], [2] * 6)

    def test_ci_shard_j_is_the_local_parts_k_equal_j_mod_six(self):
        six, twelve = dealt(6), dealt(12)
        for j in range(6):
            self.assertEqual(sorted(twelve[j] + twelve[j + 6]), sorted(six[j]))

    def test_the_order_listed_does_not_change_the_deal(self):
        self.assertEqual(dealt(6), dealt(6, tests=list(reversed(ALL))))

    def test_a_new_name_runs_and_a_stale_line_is_ignored(self):
        times = {**TIMES, ("rusty-a", "gone"): 500.0}
        shards = dealt(6, tests=[*ALL, ("rusty-a", "new")], times=times)
        self.assertEqual(deal.gaps([*ALL, ("rusty-a", "new")], shards), [])
        self.assertNotIn(("rusty-a", "gone"), [t for s in shards for t in s])

    def test_ci_shards_is_cis_matrix(self):
        ci = (gate_mirror.ROOT / ".github/workflows/ci.yml").read_text()
        counts = {int(m["n"]) for m in gate_mirror.SHARD_ENTRY.finditer(ci) if "features: dev" in m["body"]}
        self.assertEqual(counts, {deal.CI_SHARDS})


class Names(unittest.TestCase):
    def test_gpu_is_nextests_rule(self):
        toml = (gate_mirror.ROOT / ".config/nextest.toml").read_text()
        self.assertIn(f"filter = '(kind(test) & test(/^gpu::/)) | test(/{deal.GPU_NAME.pattern}/)'", toml)
        self.assertTrue(deal.is_gpu((BIN, "gpu::a"), {BIN}))
        self.assertTrue(deal.is_gpu(("rusty-a", "x::gpu_a"), set()))
        self.assertFalse(deal.is_gpu(("rusty-a", "gpu::pipelines::a"), {BIN}))

    def test_filtersets_name_each_test_in_its_binary_under_the_limit(self):
        parts = deal.filtersets(ALL, limit=200)
        self.assertTrue(all(len(p.encode()) < 200 for p in parts), parts)
        named = [(b, n) for p in parts for b in re.findall(r"^binary_id\(=([^)]*)\)", p)
                 for n in re.findall(r"test\(=([^)]*)\)", p)]
        self.assertEqual(sorted(named), sorted(ALL))

    def test_an_empty_shard_picks_nothing(self):
        self.assertEqual(deal.filtersets([]), ["none()"])


if __name__ == "__main__":
    unittest.main()
