"""The open issues are read as one listing, not once per fired coder with no pull request."""

from __future__ import annotations

import unittest
from datetime import timedelta

from dispatch import launch, running
from tests.dispatch.test_running import FIRED, SOON

LATE = SOON + timedelta(days=3)


def coder(number: int) -> dict:
    return {**FIRED, "name": f"rusty #{number} x"}


def reader(open_issues, now=SOON, reads=None):
    """A `launch.github` over a fake `gh` that notes each path and answers the open-issues listing."""
    reads = [] if reads is None else reads

    def gh(path: str):
        reads.append(path)
        if "/pulls" in path:
            return []
        if "/issues?" in path:
            return open_issues if "page=1" in path and open_issues is not None else ([] if open_issues is not None else None)
        if "/comments" in path:
            return []
        return {"state": "open"}

    return launch.github(gh, "o/r", now), reads


class Listing(unittest.TestCase):
    def test_200_closed_coders_read_one_listing_and_no_issue(self):
        github, reads = reader([])
        github.now = LATE
        placed = running.placements([coder(n) for n in range(1000, 1200)], 0, github)
        self.assertTrue(all(p == "ended" and why.endswith("is closed") for _, p, why in placed))
        self.assertEqual([r for r in reads if "/issues/" in r], [])
        self.assertEqual(len([r for r in reads if "/issues?" in r]), 1)

    def test_an_open_issue_without_a_pull_request_is_stale(self):
        github, _ = reader([{"number": 2}], now=LATE)
        self.assertEqual(running.state(FIRED, github), ("ended", running.STALE))

    def test_a_fresh_fire_missing_from_the_listing_is_read_and_counted(self):
        github, reads = reader([])
        self.assertEqual(running.state(FIRED, github), ("running", "no pull request yet"))
        self.assertEqual([r for r in reads if r.endswith("/issues/2")], ["repos/o/r/issues/2"])

    def test_an_unreadable_listing_is_unknown_named_and_not_counted(self):
        github, _ = reader(None, now=LATE)
        self.assertEqual(running.state(FIRED, github), ("unknown", "could not read #2"))
        counted, noted = running.coders([FIRED], 99, github)
        self.assertEqual((counted, [(f["name"], p) for f, p, _ in noted]), ([], [("rusty #2 b", "unknown")]))

    def test_a_pull_request_is_not_taken_for_an_open_issue(self):
        github, _ = reader([{"number": 2, "pull_request": {}}], now=LATE)
        self.assertEqual(running.state(FIRED, github), ("ended", "#2 is closed"))


if __name__ == "__main__":
    unittest.main()
