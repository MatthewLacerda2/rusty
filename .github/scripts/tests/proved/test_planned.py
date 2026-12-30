"""A tree proved by a run stands in only for tests that run ran (#3007)."""

from __future__ import annotations

import unittest

import proved_tree
from merging.verdict import planned
from tests.proved.test_proved_tree import BEFORE, REPO, SHA, Fake, built_jobs
from tests.proved.test_pull_request import pr_fake
from tests.verdict.fixtures import gate

NEEDS = planned.parse(planned.line(["b"], True))


def jobs(*paths: str) -> list[dict]:
    return [*built_jobs(), gate(planned.line(list(paths), True))]


class Proved(unittest.TestCase):
    def push(self, ran: list[dict]) -> str | None:
        return proved_tree.verdict(Fake(jobs=ran), REPO, "ci.yml", SHA, BEFORE, needs=NEEDS)[0]

    def test_a_trains_run_covers_its_last_squash(self):
        self.assertIsNotNone(self.push(jobs("a", "b")))

    def test_a_run_that_tested_less_or_does_not_say_proves_nothing(self):
        self.assertIsNone(self.push(jobs("a")))
        self.assertIsNone(self.push(built_jobs()))

    def test_a_pull_requests_merge_asks_the_same(self):
        for paths, proved in ((("a", "b"), True), (("a",), False)):
            fake = pr_fake(jobs=jobs(*paths))
            got = proved_tree.verdict(fake, REPO, "ci.yml", SHA, "", "pull_request", NEEDS)[0]
            self.assertEqual(got is not None, proved, paths)


if __name__ == "__main__":
    unittest.main()
