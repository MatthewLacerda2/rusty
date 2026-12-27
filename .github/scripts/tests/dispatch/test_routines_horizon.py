"""The listing stops at a horizon, not at a page count: the account's routines only grow, and
past 1,000 of them a bound on pages refused every launch (#3229)."""

from __future__ import annotations

import unittest
from datetime import datetime, timedelta, timezone

from dispatch import launch, remote
from tests.dispatch.test_routines_paging import Pages

NOW = datetime.now(timezone.utc)


def made(days: float, name: str = "rusty #1 x") -> dict:
    """A routine created `days` ago."""
    return {"name": name, "created_at": (NOW - timedelta(days=days)).strftime("%Y-%m-%dT%H:%M:%S.%fZ")}


def listing(*pages: list[dict]) -> Pages:
    """A listing of `pages`, the last one saying no more follow."""
    answers = [{"data": data, "has_more": True, "next_cursor": f"c{n}"} for n, data in enumerate(pages)]
    answers[-1] = {"data": pages[-1], "has_more": False}
    return Pages(*[(200, answer) for answer in answers])


class Horizon(unittest.TestCase):
    def test_sixty_pages_within_the_horizon_are_all_read(self):
        api = listing(*[[made(n / 10)] for n in range(60)])
        self.assertEqual(len(launch.routines(api)), 60)

    def test_no_page_past_the_horizon_is_asked_for(self):
        api = listing([made(1)], [made(13), made(15)], [made(16)], [made(17)])
        self.assertEqual(len(launch.routines(api)), 4)
        self.assertEqual(len(api.calls), 3)

    def test_a_since_older_than_the_horizon_reads_back_to_it(self):
        api = listing([made(1)], [made(20)], [made(31)], [made(32)])
        self.assertEqual(len(launch.routines(api, NOW - timedelta(days=30))), 3)

    def test_a_since_inside_the_horizon_does_not_shorten_it(self):
        api = listing([made(5)], [made(15)], [made(16)])
        self.assertEqual(len(launch.routines(api, NOW - timedelta(days=1))), 2)

    def test_a_routine_with_no_readable_created_at_does_not_end_the_reading(self):
        api = listing([{"name": "a"}, {"name": "b", "created_at": "soon"}, {"name": "c", "created_at": "2000-01-01"}],
                      [made(1)])
        self.assertEqual(len(launch.routines(api)), 4)

    def test_an_order_that_goes_back_raises_naming_both(self):
        for pages in ([[made(3, "older"), made(2, "newer")]], [[made(3, "older")], [made(2, "newer")]]):
            with self.assertRaisesRegex(remote.RemoteError, "'newer'.*'older'"):
                launch.routines(listing(*pages))


if __name__ == "__main__":
    unittest.main()
