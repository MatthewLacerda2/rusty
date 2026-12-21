"""The routines listing follows the API's pages: a coder on a later page is still listed.

The routines API answers in pages of 20 with `has_more` and `next_cursor`; a listing that
read only the first page let the coder count miss a running coder past the twentieth routine.
"""

from __future__ import annotations

import unittest

from dispatch import launch, remote, running
from tests.dispatch.test_running import FIRED, hub, pr


def page(names: list[str], cursor: str | None = None) -> dict:
    """One answer of the routines API: its routines, and a cursor while more follow."""
    answer = {"data": [{"name": name} for name in names], "has_more": cursor is not None}
    if cursor is not None:
        answer["next_cursor"] = cursor
    return answer


class Pages:
    """A routines API answering from a list of pages, keyed by the cursor it was called with."""

    def __init__(self, *answers: tuple[int, dict]):
        # The first answer is asked for without a cursor; each later one is asked for with the
        # cursor the answer before it gave.
        requested = [None] + [answer[1].get("next_cursor") for answer in answers[:-1]]
        self.answers = dict(zip(requested, answers))
        self.calls: list[dict] = []

    def __call__(self, arguments: dict):
        self.calls.append(arguments)
        return self.answers[arguments.get("cursor")]


class Paging(unittest.TestCase):
    def test_every_page_is_listed_in_order(self):
        api = Pages((200, page([f"rusty #{n} x" for n in range(20)], cursor="c1")),
                    (200, page(["rusty #2812 coder"])))
        names = [routine["name"] for routine in launch.routines(api)]
        self.assertEqual(len(names), 21)
        self.assertEqual(names[-1], "rusty #2812 coder")
        self.assertEqual(api.calls, [{"action": "list"}, {"action": "list", "cursor": "c1"}])

    def test_a_single_page_is_one_call(self):
        api = Pages((200, page(["rusty #1 x"])))
        self.assertEqual(len(launch.routines(api)), 1)
        self.assertEqual(len(api.calls), 1)

    def test_a_later_page_that_fails_raises_and_never_returns_a_partial_list(self):
        api = Pages((200, page(["rusty #1 x"], cursor="c1")), (500, {"error": "down"}))
        with self.assertRaises(remote.RemoteError):
            launch.routines(api)

    def test_more_to_follow_with_no_cursor_raises_and_never_returns_a_partial_list(self):
        api = Pages((200, {"data": [{"name": "rusty #1 x"}], "has_more": True}))
        with self.assertRaises(remote.RemoteError):
            launch.routines(api)

    def test_a_cursor_that_never_ends_raises_naming_the_bound(self):
        api = Pages((200, page(["rusty #1 x"], cursor="same")), (200, page(["rusty #2 x"], cursor="same")))
        with self.assertRaisesRegex(remote.RemoteError, str(launch.MAX_PAGES)):
            launch.routines(api)
        self.assertEqual(len(api.calls), launch.MAX_PAGES)


class LaterPages(unittest.TestCase):
    def test_a_fired_coder_with_a_draft_on_page_two_is_counted(self):
        api = Pages((200, page([f"rusty #{n} x" for n in range(100, 120)], cursor="c1")),
                    (200, {"data": [FIRED], "has_more": False}))
        counted, _ = running.coders(launch.routines(api), 0, hub([pr(2, True)]))
        self.assertEqual([found["name"] for found, _ in counted], [FIRED["name"]])


if __name__ == "__main__":
    unittest.main()
