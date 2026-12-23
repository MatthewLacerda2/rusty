"""#2796: a ready pull request that owes a `Needs:` is named by the poll, whatever put it there.

Must say, with the shepherd on, an owed `queue` verdict and an owed `queue` label (alone) once per
head (its poll and its "turned ready" line together say it once, a restart not again, a new head
again, and the lines left when a `Done:` answered some, #3026), also on a head a shepherd was started on, or under `--no-shepherd` a head that had its
ready line; a head whose "past its verdict" line was said is still named when a record on it owes;
must start no shepherd on it; the queue's take must still refuse it.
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

    def test_an_owed_queue_label_alone_is_said_and_starts_no_shepherd(self):
        github, said = self.poll_with(ready(labels=("queue",), owed=OWED))
        self.assertEqual(github.started, [])
        self.assertEqual(len(said), 1, said)
        self.assertIn("owes: a desktop look", said[0])

    def owed_after_a_first_poll(self, github: Ready) -> list[str]:
        stream = self.stream(github)
        stream.poll()
        github.pull = ready(verdict="queue", owed=OWED)  # the record posted on the same head
        github.pulls[0]["updated_at"] = "u2"
        stream.poll()
        github.pulls[0]["updated_at"] = "u3"
        stream.poll()
        self.stream(github).poll()
        return [s for s in self.effects.said if "owes:" in s]

    def test_a_head_a_shepherd_was_started_on_is_named_when_its_record_owes(self):
        github = Ready()
        owes = self.owed_after_a_first_poll(github)
        self.assertEqual(github.started, [7])
        self.assertEqual(len(owes), 1, self.effects.said)

    def test_a_head_that_had_its_ready_line_without_a_shepherd_is_named_when_its_record_owes(self):
        github = Ready(on=False)
        owes = self.owed_after_a_first_poll(github)
        self.assertEqual(len(self.effects.said), 2, self.effects.said)
        self.assertEqual(len(owes), 1, self.effects.said)

    def test_a_past_verdict_line_does_not_stand_for_the_owes_line_on_its_head(self):
        github = Ready()
        github.pull = ready(verdict="queue", owed=OWED, current=False)
        stream = self.stream(github)
        stream.poll()
        github.pull = ready(verdict="queue", owed=OWED)  # a record on this head, the `Needs:` unanswered
        github.pulls[0]["updated_at"] = "u2"
        stream.poll()
        said = self.effects.said
        self.assertEqual(len(said), 2, said)
        self.assertIn("past its", said[0])
        self.assertIn("owes: a desktop look", said[1])
        self.assertEqual(github.started, [])

    def test_the_queue_still_refuses_what_is_owed(self):
        self.assertFalse(board.queued(ready(verdict="queue", owed=OWED)))
        self.assertFalse(board.queued(ready(labels=("queue",), verdict="queue", owed=OWED)))
        self.assertFalse(board.queued(ready(labels=("queue",), owed=OWED)))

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

    def test_the_lines_left_on_the_same_head_are_said_once_more(self):  # #3026
        github = Ready()
        github.pull = ready(verdict="queue", owed=("a bench", "a look"))
        stream = self.stream(github)
        stream.poll()
        github.pull = ready(verdict="queue", owed=("a look",))
        for stamp in ("u2", "u3"):
            github.pulls[0]["updated_at"] = stamp
            stream.poll()
        self.stream(github).poll()
        self.assertEqual(len(self.effects.said), 2, self.effects.said)
        self.assertIn("owes: a look.", self.effects.said[1])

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
