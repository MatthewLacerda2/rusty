"""#2264: a suite split across a matrix runs every shard of it.

`gate_mirror` drops `--partition` when it compares CI with `make gates`, so this
is what keeps a split honest: today's workflows must pass; a split missing a
shard, repeating one or naming one past its count, a `--partition` that does
not follow the matrix, and one whose split it cannot read must each be flagged.
"""

from __future__ import annotations

import re
import unittest

import gate_mirror

FOLLOWS = 'cargo nextest run --locked --partition "count:${{ matrix.shard }}"'


def workflow(*shards: str, run: str = FOLLOWS, matrix: str | None = None) -> str:
    entries = "\n".join(f"          - {{ features: dev, shard: {s} }}" for s in shards)
    return ("jobs:\n  build-test:\n    strategy:\n      matrix:\n        include:\n"
            f"{matrix if matrix is not None else entries}\n    steps:\n"
            "      # nextest's `--partition` splits the suite\n"
            f"      - name: Test\n        run: {run}\n  other:\n    steps:\n      - run: make scripts\n")


#: Where the canaries are.
# reads: crates/render/src/test_gpu.rs, crates/dev/src/bake/denoise/tests.rs
CANARIES = ("crates/render/src/test_gpu.rs", "crates/dev/src/bake/denoise/tests.rs")


class Shards(unittest.TestCase):
    def test_todays_workflows_run_every_shard(self):
        for name in gate_mirror.WORKFLOWS:
            with self.subTest(workflow=name):
                text = (gate_mirror.ROOT / ".github" / "workflows" / name).read_text()
                self.assertEqual(gate_mirror.shard_gaps(text), [])

    def test_a_whole_split_and_one_per_feature_set_pass(self):
        whole = workflow("1/2", "2/2").replace("dev, shard: 2/2 }", "dev, shard: 2/2 }\n          - { features: default, shard: 1/1 }")
        self.assertEqual(gate_mirror.shard_gaps(whole), [])
        self.assertEqual(gate_mirror.shard_gaps(workflow("1/1", run="cargo nextest run --partition=count:${{ matrix.shard }}")), [])

    def test_flags_a_missing_repeated_or_out_of_range_shard(self):
        for shards in (("1/2",), ("1/2", "1/2"), ("1/2", "3/2"), ("1/3", "2/3")):
            with self.subTest(shards=shards):
                self.assertNotEqual(gate_mirror.shard_gaps(workflow(*shards)), [])

    def test_flags_a_partition_that_does_not_follow_the_matrix(self):
        for run in ("cargo nextest run --partition count:1/2", "cargo nextest run --partition hash:${{ matrix.shard }}"):
            with self.subTest(run=run):
                self.assertNotEqual(gate_mirror.shard_gaps(workflow("1/2", "2/2", run=run)), [])

    def test_flags_a_partition_whose_split_it_cannot_read(self):
        block = "          - features: dev\n            shard: 1/2\n          - features: dev\n            shard: 2/2"
        self.assertNotEqual(gate_mirror.shard_gaps(workflow(matrix=block)), [])
        self.assertNotEqual(gate_mirror.shard_gaps(workflow(matrix="")), [])

    def test_a_partition_in_a_comment_or_a_job_without_one_passes(self):
        self.assertEqual(gate_mirror.shard_gaps(workflow("1/2", "2/2", run="cargo nextest run --locked")), [])

    def test_the_partition_flag_is_neutral_in_the_mirror(self):
        self.assertEqual(gate_mirror.normalise(FOLLOWS), gate_mirror.normalise("cargo nextest run --locked"))


LOCAL = "cargo nextest run --locked --features dev --partition count:{}"


class LocalParts(unittest.TestCase):
    """`make test`'s `dev` parts nest in CI's two `dev` shards (#2781): today's
    Makefile passes, as does a split in CI's count or a multiple of it; a part left
    out or repeated, a count CI's does not divide, or a non-`count:` partition is
    flagged."""

    def split(self, *shards: str) -> list[str]:
        return gate_mirror.local_split_gaps({"test": [LOCAL.format(s) for s in shards]}, workflow("1/2", "2/2"))

    def test_todays_makefile_runs_cis_shards(self):
        gates, _ = gate_mirror.load()
        text = (gate_mirror.ROOT / ".github" / "workflows" / "ci.yml").read_text()
        self.assertTrue(any("--partition" in c for c in gates["test"]), "make test runs no part: this holds nothing")
        self.assertEqual(gate_mirror.local_split_gaps(gates, text), [])

    def test_cis_split_passes(self):
        run = 'cargo nextest run --locked --features dev --partition "count:${{ matrix.shard }}"'
        text = workflow("1/2", "2/2", run=run)
        for n in (2, 4):
            with self.subTest(n=n):
                gates = {"test": [LOCAL.format(f"{k}/{n}") for k in range(1, n + 1)] + ["cargo test --doc --locked"]}
                self.assertEqual(gate_mirror.local_split_gaps(gates, text), [])

    def test_flags_a_missing_repeated_or_miscounted_part(self):
        run = 'cargo nextest run --locked --features dev --partition "count:${{ matrix.shard }}"'
        for shards in (("1/2",), ("1/2", "1/2"), ("1/4", "2/4", "3/4"), ("1/3", "2/3", "3/3"), ("hash:1/2", "hash:2/2")):
            with self.subTest(shards=shards):
                values = [s if ":" in s else f"count:{s}" for s in shards]
                gates = {"test": [LOCAL.replace("count:{}", "{}").format(v) for v in values]}
                self.assertNotEqual(gate_mirror.local_split_gaps(gates, workflow("1/2", "2/2", run=run)), [])

    def test_flags_a_split_ci_does_not_make(self):
        self.assertNotEqual(self.split("1/2", "2/2"), [])  # FOLLOWS has no `--features dev`


class Canaries(unittest.TestCase):
    """Each shard proves its own runner's GPU and OIDN: a `--partition` puts each
    canary in one shard, so every sharded job (`build-test`) runs the canary
    step on every entry, by names that exist."""

    def test_every_entry_runs_the_canaries_by_their_real_names(self):
        text = (gate_mirror.ROOT / ".github" / "workflows" / "ci.yml").read_text()
        sources = "\n".join((gate_mirror.ROOT / p).read_text() for p in CANARIES)
        sharded = [(job, body) for job, body in gate_mirror._jobs(text) if "--partition" in body]
        self.assertTrue(sharded, "no job of ci.yml holds a `--partition`: this test would hold nothing")
        for job, body in sharded:
            with self.subTest(job=job):
                self.assertIn("      - name: Canaries", body, "a sharded job runs the canaries (#2276)")
                step = body[body.index("      - name: Canaries"):]
                step = step[: step.index("\n      - name:", 1)]
                self.assertNotIn("matrix.", step.split("run:", 1)[0], "the canaries run on every matrix entry")
                names = re.findall(r"test\(=([\w:]+)\)", step)
                self.assertEqual(len(names), 2, step)
                for name in names:
                    self.assertRegex(sources, rf"#\[test\]\s*fn {name.rsplit('::', 1)[1]}\(",
                                     f"no canary of that name in {', '.join(CANARIES)}: moved, update CANARIES and `# reads:`")


if __name__ == "__main__":
    unittest.main()
