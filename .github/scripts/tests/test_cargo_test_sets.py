"""The `cargo-test` signal runs its feature sets apart (#3167): one job per set,
each with its own time limit and cache, neither cancelling the other."""

from __future__ import annotations

import unittest

from tests.workflows import jobs, read

WANTED = {
    "a matrix over both sets": "        set: [default, dev]\n",
    "one set's failure cancels the other": "      fail-fast: false\n",
    "a time limit on each job": "    timeout-minutes: 60\n",
    "a cache per set": "          key: ${{ matrix.set }}\n",
    "the default step only in its job": "        if: matrix.set == 'default'\n        run: cargo test --locked --no-fail-fast",
    "the dev step only in its job": "        if: matrix.set == 'dev'\n        run: cargo test --locked --features dev --tests",
    "a summary of the job's own set": "fs='${{ matrix.set }}'\n",
}


def faults(body: str) -> list[str]:
    return [what for what, text in WANTED.items() if text not in body]


class Sets(unittest.TestCase):
    def test_each_feature_set_runs_as_its_own_job(self):
        self.assertEqual(faults(jobs(read("cargo-test.yml"))["cargo-test"]), [])

    def test_the_check_flags_one_job_running_both_sets_in_turn(self):
        both = ("    timeout-minutes: 60\n      - name: cargo test (default)\n"
                "        run: cargo test --locked --no-fail-fast\n")
        self.assertIn("a matrix over both sets", faults(both))
        self.assertIn("the default step only in its job", faults(both))

    def test_the_dead_pub_job_follows_its_input(self):
        text = read("cargo-test.yml")
        self.assertIn("      dead_pub:\n", text)
        self.assertIn("    if: inputs.dead_pub\n", text)


if __name__ == "__main__":
    unittest.main()
