"""#2796: a ready pull request that owes a `Needs:` is named by the poll, whatever put it there.

Must say, with the shepherd on, an owed `queue` verdict and an owed `queue` label once per head
(its poll and its "turned ready" line together say it once, a restart not again, a new head
again); must start no shepherd on it; the queue's take must still refuse it.
"""

from __future__ import annotations

import unittest

from merging.watch import board
from tests.view.test_quiet import ready
from tests.view.test_shepherd_polls import Case, Ready

OWED = ("a desktop look",)


class Owed(Case):
    def poll_with(self, pull: dict) -> tuple[Ready, list[str]]:
        github = Ready()
        github.pull = pull
        self.stream(github).poll()
        return github, self.effects.said

    def test_an_owed_queue_verdict_is_said_by_the_poll_and_starts_no_shepherd(self):
        github, said = self.poll_with(ready(verdict="queue", owed=OWED))
        self.assertEqual(github.started, [])
        self.assertEqual(len(said), 1, said)
        self.assertIn("owes: a desktop look", said[0])

    def test_an_owed_queue_label_is_said_by_the_poll(self):
        _, said = self.poll_with(ready(labels=("queue",), verdict="queue", owed=OWED))
        self.assertEqual(len(said), 1, said)
        self.assertIn("owes: a desktop look", said[0])

    def test_the_queue_still_refuses_what_is_owed(self):
        self.assertFalse(board.queued(ready(verdict="queue", owed=OWED)))
        self.assertFalse(board.queued(ready(labels=("queue",), verdict="queue", owed=OWED)))

    def test_once_per_head_across_polls_a_ready_line_and_a_restart(self):
        github = Ready()
        github.pull = ready(verdict="queue", owed=OWED)
        self.effects.pull = github.pull
        stream = self.stream(github)
        stream.poll()
        github.pulls[0]["updated_at"] = "u2"
        stream.poll()
        stream.line("queue: watch: #7 is ready and unqueued.")
        self.stream(github).poll()
        self.assertEqual(len(self.effects.said), 1, self.effects.said)

    def test_a_new_head_is_said_again(self):
        github = Ready()
        github.pull = ready(verdict="queue", owed=OWED)
        self.stream(github).poll()
        github.pulls[0] = {**github.pulls[0], "updated_at": "u3", "head": {"sha": "e" * 40}}
        github.pull = {**github.pull, "headRefOid": "e" * 40}
        self.stream(github).poll()
        self.assertEqual(len(self.effects.said), 2, self.effects.said)

    def test_a_pull_request_owing_nothing_says_nothing(self):
        _, said = self.poll_with(ready(verdict="queue"))
        self.assertEqual(said, [])


if __name__ == "__main__":
    unittest.main()
