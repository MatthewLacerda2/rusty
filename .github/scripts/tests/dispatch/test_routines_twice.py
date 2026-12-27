"""Two listings a moment apart differ by the routines made between them and no others, or
`drain.fresh` counts old ones as coders just launched and refuses free slots (#3229)."""

from __future__ import annotations

import unittest

from dispatch import drain, launch
from tests.dispatch.test_routines_horizon import listing, made


def paged(routines: list[dict]):
    """`routines` as the API answers them, 20 a page."""
    return listing(*[routines[n:n + 20] for n in range(0, len(routines), 20)])


class Twice(unittest.TestCase):
    def test_a_routine_made_between_two_listings_is_the_only_new_one_across_a_page(self):
        inside = [made(1 + n / 100, f"rusty #{100 + n} x") for n in range(40)]
        old = [made(20 + n / 100, f"rusty #{200 + n} x") for n in range(100)]
        old[30] = {"name": "rusty #999 no date"}
        first = launch.routines(paged(inside + old))
        second = launch.routines(paged([made(0, "rusty #1 new")] + inside + old))
        self.assertEqual(len(first), 40)
        self.assertEqual(drain.fresh(second, first), {1})


if __name__ == "__main__":
    unittest.main()
