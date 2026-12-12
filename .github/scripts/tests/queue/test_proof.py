#!/usr/bin/env python3
"""[`proof`]: the queue dispatches the gates on a head it takes unpushed (#2789).

Readying starts no run, so a pull request already holding `main` has only its
draft's run (nothing built) unless a push or a dispatch built it. The queue
dispatches exactly the gating workflows nothing built, passing the merge base so
a Markdown-only change skips its build as a pull request's run does, and leaves
a run in flight, a red one and a pass alone.
"""

from __future__ import annotations

import subprocess
import unittest
from unittest import mock

from merging.queue import gitio, outcomes, proof, taking, update
from merging.verdict import runlist
from tests.verdict.fixtures import READY, SHA, built, drafted, gates_running, run

PULL = {**READY, "headRefName": "524-thing"}
BASE = "b" * 40


def state(**by_workflow: list[dict]):
    """The runs and jobs on [`SHA`]: each workflow's run with the jobs given."""
    runs = [run(w) for w in by_workflow]
    return runs, {r["id"]: by_workflow[r["name"]] for r in runs}


class Unproved(unittest.TestCase):
    def test_a_drafts_runs_alone_dispatch_both_lint_first(self):
        runs, jobs = state(ci=drafted("ci"), lint=drafted("lint"))
        self.assertEqual(proof.unproved(PULL, runs, jobs), ["lint.yml", "ci.yml"])

    def test_no_run_at_all_dispatches_too(self):
        self.assertEqual(proof.unproved(PULL, [], {}), ["lint.yml", "ci.yml"])

    def test_a_built_workflow_is_left_and_only_the_other_dispatched(self):
        runs, jobs = state(ci=built("ci"), lint=drafted("lint"))
        self.assertEqual(proof.unproved(PULL, runs, jobs), ["lint.yml"])

    def test_a_run_in_flight_or_red_is_left_to_the_wait(self):
        # Not dispatched at the take: the wait asks again once a run ends unbuilt (test_proof_again).
        going = [run("ci", status="in_progress", conclusion=None), run("lint")]
        self.assertEqual(proof.unproved(PULL, going, {1: gates_running(), 2: built("lint")}), [])
        red = [run("ci", conclusion="failure"), run("lint")]
        self.assertEqual(proof.unproved(PULL, red, {1: built("ci"), 2: built("lint")}), [])

    def test_its_workflows_are_the_gating_ones(self):
        self.assertEqual(set(proof.FILES), set(runlist.WORKFLOWS))


class Ensure(unittest.TestCase):
    def ensure(self, runs, jobs, base=BASE, refused=None):
        sent = []

        def send(repo, ref, workflows, fields):
            sent.append((repo, ref, list(workflows), dict(fields)))
            return refused

        found = subprocess.CompletedProcess([], 0, base + "\n", "")
        with mock.patch.object(gitio, "git", return_value=found), mock.patch.object(outcomes, "say") as said:
            why = proof.ensure("o/r", PULL, ".", read=lambda repo, sha: (runs, jobs), send=send)
        return why, sent, said

    def test_dispatches_on_the_branch_with_the_merge_base(self):
        why, sent, said = self.ensure(*state(ci=drafted("ci"), lint=drafted("lint")))
        self.assertIsNone(why)
        self.assertEqual(sent, [("o/r", "524-thing", ["lint.yml", "ci.yml"], {"base": BASE})])
        self.assertIn("dispatched lint.yml, ci.yml on 524-thing", said.call_args[0][0])

    def test_a_proved_head_dispatches_nothing(self):
        why, sent, _ = self.ensure(*state(ci=built("ci"), lint=built("lint")))
        self.assertEqual((why, sent), (None, []))

    def test_no_merge_base_or_a_refusal_is_said_and_nothing_claimed(self):
        why, sent, _ = self.ensure([], {}, base="")
        self.assertIn("nothing was dispatched", why)
        self.assertEqual(sent, [])
        why, _, said = self.ensure([], {}, refused="could not dispatch lint.yml on 524-thing: HTTP 422")
        self.assertIn("HTTP 422", why)
        said.assert_not_called()


class Dispatch(unittest.TestCase):
    def test_inputs_go_as_nested_fields_after_the_ref(self):
        calls = []

        def runner(argv, **kw):
            calls.append(argv)
            return subprocess.CompletedProcess(argv, 0, "", "")

        self.assertIsNone(proof.dispatch("o/r", "b", ["ci.yml"], (("base", BASE),), runner=runner))
        self.assertEqual(calls[0][-4:], ["-f", "ref=b", "-f", f"inputs[base]={BASE}"])


class Take(unittest.TestCase):
    """The take's two paths: a push brings its own run; no push dispatches."""

    def take(self, fresh, refused=None):
        opts = mock.Mock(root=".", dry_run=False, watch=True, no_merge=True, deadline=60, poll=0)
        with mock.patch.object(taking, "claims", return_value=None), \
            mock.patch.object(taking.pulls, "look", return_value=PULL), \
            mock.patch.object(taking.pulls, "is_bot", return_value=False), \
            mock.patch.object(gitio, "remote"), \
            mock.patch.object(taking.checks, "needs_lint", return_value=False), \
            mock.patch.object(taking.checks, "needs_check", return_value=False), \
            mock.patch.object(update, "advance", return_value=(fresh, [])), \
            mock.patch.object(taking.stamping, "stamp"), \
            mock.patch.object(proof, "ensure", return_value=refused) as ensured, \
            mock.patch.object(taking.waiting, "wait_for", return_value=(outcomes.GO, ["CI passed"])) as wait, \
            mock.patch.object(outcomes, "say"):
            result = taking.take("o/r", 524, opts)
        self.rechecked = wait.call_args and wait.call_args[0][-1] is not None
        return result, ensured

    def test_an_up_to_date_head_is_dispatched_then_waited_on(self):
        (_, state, _), ensured = self.take(SHA)
        ensured.assert_called_once()
        self.assertEqual(state, outcomes.GREEN)
        self.assertTrue(self.rechecked, "the wait re-checks a head the take did not push")

    def test_an_updated_head_brings_its_own_run(self):
        (_, state, _), ensured = self.take("f" * 40)
        ensured.assert_not_called()
        self.assertEqual(state, outcomes.GREEN)
        self.assertFalse(self.rechecked, "a pushed head brings its own run")

    def test_a_refused_dispatch_is_taken_again_not_handed_back(self):
        (_, state, why), _ = self.take(SHA, refused="could not dispatch ci.yml on 524-thing: HTTP 500")
        self.assertEqual(state, outcomes.NOT_READY)
        self.assertIn("HTTP 500", why)


if __name__ == "__main__":
    unittest.main()
