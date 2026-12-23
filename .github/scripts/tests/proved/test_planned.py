"""A tree proved by a run stands in only for tests that run ran (#3007)."""

from __future__ import annotations

import unittest

import proved_tree
from merging.verdict import planned
from tests.proved.test_proved_tree import BEFORE, REPO, SHA, Fake, built_jobs
from tests.proved.test_pull_request import pr_fake
from tests.verdict.fixtures import gate

NEEDS = planned.parse(planned.line(["b"], ["rusty-editor"], [], False))


def jobs(paths: list[str], *crates: str) -> list[dict]:
    return [*built_jobs(), gate(planned.line(paths, list(crates), [], False))]


class Proved(unittest.TestCase):
    def push(self, ran: list[dict]) -> str | None:
        return proved_tree.verdict(Fake(jobs=ran), REPO, "ci.yml", SHA, BEFORE, needs=NEEDS)[0]

    def test_a_trains_run_covers_its_last_squash(self):
        self.assertIsNotNone(self.push(jobs(["a", "b"], "rusty-editor", "rusty-zimmer")))

    def test_a_run_that_tested_less_or_does_not_say_proves_nothing(self):
        self.assertIsNone(self.push(jobs(["a"], "rusty-zimmer")))
        self.assertIsNone(self.push(built_jobs()))

    def test_a_pull_requests_merge_asks_the_same(self):
        for crate, proved in (("rusty-editor", True), ("rusty-zimmer", False)):
            fake = pr_fake(jobs=jobs(["a"], crate))
            got = proved_tree.verdict(fake, REPO, "ci.yml", SHA, "", "pull_request", NEEDS)[0]
            self.assertEqual(got is not None, proved, crate)


if __name__ == "__main__":
    unittest.main()
