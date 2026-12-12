"""The one schedule carries the verdict of the runs it started (#2778).

`scheduled_results.py` finds each dispatched run, waits for it, and fails
naming every one not green: one red, one cancelled, one never found and one
still running at the wait's end are each named; all green is green.
"""

from __future__ import annotations

import unittest

import scheduled_results as results

SINCE = "2026-12-12T13:00:00Z"
BOT = {"login": "github-actions[bot]"}


def run(name: str, conclusion: str | None = "success", status: str = "completed", **extra) -> dict:
    return {"name": name, "status": status, "conclusion": conclusion, "id": 1, "created_at": SINCE,
            "html_url": f"https://gh/runs/{name}", "triggering_actor": BOT, **extra}


STARTED = ["ci.yml", "lint.yml", "cargo-test.yml"]


class Verdict(unittest.TestCase):
    def test_all_green_is_green(self):
        lines, failures = results.verdict(STARTED, {w: run(w[:-4]) for w in STARTED})
        self.assertEqual(failures, [])
        self.assertIn("All 3 green.", lines)

    def test_a_red_and_a_cancelled_run_are_each_named_with_their_link(self):
        runs = {"ci.yml": run("ci"), "lint.yml": run("lint", "cancelled"), "cargo-test.yml": run("cargo-test", "failure")}
        _, failures = results.verdict(STARTED, runs)
        self.assertEqual(failures, ["lint (cancelled) https://gh/runs/lint",
                                    "cargo-test (failure) https://gh/runs/cargo-test"])

    def test_a_run_never_found_or_still_running_is_red(self):
        runs = {"ci.yml": run("ci"), "lint.yml": None, "cargo-test.yml": run("cargo-test", None, "in_progress")}
        lines, failures = results.verdict(STARTED, runs)
        self.assertEqual(failures, ["lint (never found)", "cargo-test (still running) https://gh/runs/cargo-test"])
        self.assertIn("2 of 3 not green; this run fails, naming each.", lines)


class Pick(unittest.TestCase):
    def test_the_oldest_bot_run_since_the_dispatch_is_ours(self):
        early = run("ci", id=1, created_at="2026-12-12T12:59:59Z")
        by_hand = run("ci", id=2, created_at="2026-12-12T13:00:05Z", triggering_actor={"login": "someone"})
        ours, later = run("ci", id=3, created_at="2026-12-12T13:00:01Z"), run("ci", id=4, created_at="2026-12-12T13:00:09Z")
        self.assertEqual(results.pick([later, by_hand, early, ours], SINCE)["id"], 3)
        self.assertIsNone(results.pick([early, by_hand], SINCE))


class Wait(unittest.TestCase):
    def poll(self, answers: dict[str, list], wait_s=600.0, find_s=120.0):
        now, calls = [0.0], []

        def find(w):
            calls.append(w)
            queue = answers[w]
            return queue.pop(0) if len(queue) > 1 else queue[0]

        def sleep(s):
            now[0] += s
        return results.wait(list(answers), find, lambda: now[0], sleep, wait_s, find_s, 60), now[0], calls

    def test_it_waits_until_every_run_completes(self):
        runs, waited, _ = self.poll({"ci.yml": [None, run("ci", None, "queued"), run("ci")], "lint.yml": [run("lint")]})
        self.assertEqual(runs["ci.yml"]["conclusion"], "success")
        self.assertEqual(waited, 120)

    def test_a_completed_run_is_not_asked_again(self):
        _, _, calls = self.poll({"ci.yml": [None, None, run("ci")], "lint.yml": [run("lint")]})
        self.assertEqual(calls.count("lint.yml"), 1)

    def test_it_stops_looking_and_stops_waiting_at_their_limits(self):
        runs, waited, _ = self.poll({"ci.yml": [None]}, find_s=120)
        self.assertIsNone(runs["ci.yml"])
        self.assertEqual(waited, 120)
        runs, waited, _ = self.poll({"ci.yml": [run("ci", None, "in_progress")]}, wait_s=300)
        self.assertEqual((runs["ci.yml"]["status"], waited), ("in_progress", 300))


if __name__ == "__main__":
    unittest.main()
