#!/usr/bin/env python3
"""[`proof.again`]: a draft's run in flight at the take is asked about again.

The take reads a run in flight as an answer, so it dispatches nothing; a
draft's run then ends having built nothing, and readying starts no run
(#2789). These drive [`waiting.wait_for`] through that, with `gh`, `git` and
the clock replaced: the wait dispatches once, waits out the dispatched run's
appearance from the dispatch, and goes on it.
"""

from __future__ import annotations

import subprocess
import unittest
from unittest import mock

from merging.queue import gitio, outcomes, polling, proof, pulls, waiting
from merging.verdict import github

from tests.queue.test_listing_flicker import Clock
from tests.verdict import fixtures
from tests.verdict.fixtures import SHA, built, drafted, run

PULL = {**fixtures.READY, "headRefName": "524-thing", "files": [{"path": "src/app/mod.rs"}]}
POLL, DEADLINE = 30.0, 45 * 60.0
GOING = {"status": "in_progress", "conclusion": None}
# The draft's runs, still going; then ended, every gated job skipped.
DRAFT_GOING = ([run("ci", **GOING), run("lint", **GOING)], {1: fixtures.gates_running(), 2: []})
DRAFT_DONE = ([run("ci"), run("lint")], {1: drafted("ci"), 2: drafted("lint")})
# The dispatched runs beside them, going and then green.
OURS = [run("ci", id=11), run("lint", id=12)]
OURS_GOING = (DRAFT_DONE[0] + [r | GOING for r in OURS], {**DRAFT_DONE[1], 11: [], 12: []})
OURS_DONE = (DRAFT_DONE[0] + OURS, {**DRAFT_DONE[1], 11: built("ci"), 12: built("lint")})
# A ready head's own `ci` run in flight, dropped by one listing, then green.
CI_GOING = ([run("ci", **GOING), run("lint")], {1: fixtures.gates_running(), 2: built("lint")})
CI_DROPPED = ([run("lint")], {2: built("lint")})
CI_DONE = ([run("ci"), run("lint")], {1: built("ci"), 2: built("lint")})


def waited(listings: list, refused=None, sent=None):
    """[`waiting.wait_for`] over these listings (the last repeats) with the
    re-check [`proof.again`] gives, and every dispatch it sent."""
    polls, last, dispatched = iter(listings), [listings[-1]], []

    def evidence(_repo, _sha):
        last[0] = next(polls, last[0])
        return last[0]

    def send(repo, ref, workflows, fields):
        dispatched.append(list(workflows))
        return refused

    base = subprocess.CompletedProcess([], 0, "b" * 40 + "\n", "")
    reprove = proof.again("o/r", ".", set() if sent is None else sent, send=send)
    with mock.patch.object(pulls, "look", return_value=PULL), \
        mock.patch.object(github, "evidence", side_effect=evidence), \
        mock.patch.object(gitio, "git", return_value=base), \
        mock.patch.object(waiting, "time", Clock()), \
        mock.patch("builtins.print"):
        state, lines = waiting.wait_for("o/r", 524, SHA, SHA, DEADLINE, POLL, reprove=reprove)
    return state, lines, dispatched


class Again(unittest.TestCase):
    def test_a_draft_run_that_ends_unbuilt_is_dispatched_once_then_merged(self):
        # The draft's run outlasts the absence grace, and ours takes most of
        # another to show: the grace counts from the dispatch, not the take.
        late = int(polling.RUN_APPEARS_SECONDS / POLL)
        listings = [DRAFT_GOING] * (late + 2) + [DRAFT_DONE] * (late - 1) + [OURS_GOING, OURS_DONE]
        state, lines, dispatched = waited(listings)
        self.assertEqual(state, outcomes.GO, lines)
        self.assertEqual(dispatched, [["lint.yml", "ci.yml"]])

    def test_without_the_re_check_the_same_take_strands(self):
        # What the review found: the draft's run ends, nothing builds the head.
        with mock.patch.object(pulls, "look", return_value=PULL), \
            mock.patch.object(github, "evidence", side_effect=[DRAFT_GOING] + [DRAFT_DONE] * 99), \
            mock.patch.object(waiting, "time", Clock()), mock.patch("builtins.print"):
            state, lines = waiting.wait_for("o/r", 524, SHA, SHA, DEADLINE, POLL)
        self.assertEqual(state, outcomes.STOP)
        self.assertIn("ran a gated job", lines[0])

    def test_what_the_take_dispatched_is_not_dispatched_again(self):
        state, _, dispatched = waited([DRAFT_DONE, DRAFT_DONE, OURS_DONE], sent={"lint.yml", "ci.yml"})
        self.assertEqual((state, dispatched), (outcomes.GO, []))

    def test_a_run_seen_then_dropped_by_the_listing_is_not_dispatched(self):
        # The take dispatched nothing for `ci` (its run was in flight); a later
        # listing omits it, the flicker `polling.progress` waits out.
        state, lines, dispatched = waited([CI_GOING, CI_DROPPED, CI_DROPPED, CI_DONE])
        self.assertEqual((state, dispatched), (outcomes.GO, []), lines)

    def test_a_refused_dispatch_ends_the_wait_to_be_taken_again(self):
        state, lines, _ = waited([DRAFT_GOING, DRAFT_DONE], refused="could not dispatch lint.yml: HTTP 500")
        self.assertEqual(state, outcomes.NOT_READY)
        self.assertIn("HTTP 500", lines[0])


if __name__ == "__main__":
    unittest.main()
