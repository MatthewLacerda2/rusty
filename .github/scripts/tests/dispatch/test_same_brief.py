"""#2690: a second launch on a brief a routine already names is refused, by hand or by the pass."""

from __future__ import annotations

import unittest

from dispatch import routine, waiting
from tests.dispatch.coder_fakes import BRIEF, Board, Fake, brief_on


def made_on(number: int, url: str, at: str = "2026-10-29T12:00:00Z") -> dict:
    """A coder routine as the API lists it, its prompt naming `url`."""
    prompt = routine.PROMPT.format(number=number, brief=url)
    return {"id": "trig_old", "name": f"rusty #{number} Do it", "created_at": at, "enabled": True,
            "job_config": {"ccr": {"environment_id": "env_cloud", "events": [{"data": {"message": {"content": prompt}}}]}}}


def listing(*made: dict) -> dict:
    return {"data": [*made]}


class Refusal(unittest.TestCase):
    def test_a_second_launch_on_the_same_brief_is_refused_and_creates_nothing(self):
        fake = Fake(routines=listing(made_on(9, BRIEF["html_url"])))
        code, _, err = fake.run("9")
        self.assertEqual(code, 2)
        self.assertEqual(fake.created(), [])
        self.assertIn("#9 was launched on this brief already (routine trig_old, created 2026-10-29T12:00:00Z)", err)

    def test_the_dry_run_says_what_it_would_refuse(self):
        fake = Fake(routines=listing(made_on(9, BRIEF["html_url"])))
        code, _, err = fake.run("9", "--dry-run")
        self.assertEqual(code, 2)
        self.assertIn("launched on this brief already", err)

    def test_a_new_brief_on_the_same_issue_launches(self):
        newer = {**BRIEF, "created_at": "2026-10-29T13:00:00Z",
                 "html_url": "https://github.com/o/r/issues/9#issuecomment-502"}
        fake = Fake(routines=listing(made_on(9, BRIEF["html_url"], "2026-10-29T10:30:00Z")), comments=[newer, BRIEF])
        self.assertEqual(fake.run("9")[0], 0)
        self.assertEqual(len(fake.created()), 1)

    def test_force_launches_anyway(self):
        fake = Fake(routines=listing(made_on(9, BRIEF["html_url"])))
        self.assertEqual(fake.run("9", "--force")[0], 0)
        self.assertEqual(len(fake.created()), 1)

    def test_a_longer_comment_id_that_starts_the_same_is_another_brief(self):
        self.assertIsNone(routine.on_brief([made_on(9, BRIEF["html_url"] + "7")], 9, BRIEF["html_url"]))
        self.assertIsNone(routine.on_brief([made_on(90, BRIEF["html_url"])], 9, BRIEF["html_url"]))


class Pass(unittest.TestCase):
    def test_the_drain_pass_drops_an_entry_whose_brief_a_hand_launch_already_took(self):
        board = Board({})
        board.open(9)
        url = brief_on(9)["html_url"]
        entry = {"issue": 9, "asked": "2026-10-29T14:00:00Z", "brief": url, "round": False, "priority": 0}
        waiting.save(board.line, [entry])
        board.routines = listing(made_on(9, url, "2026-10-29T09:00:00Z"))  # before the ask: `launched_since` misses it
        code, out = board.coders()
        self.assertEqual(board.created(), [])
        self.assertIn("already launched", out)
        self.assertEqual(waiting.load(board.line), [])
        self.assertEqual(code, 0)

    def _line(self, **extra):
        board = Board({})
        board.open(9)
        url = brief_on(9)["html_url"]
        waiting.save(board.line, [{"issue": 9, "asked": "2026-10-29T14:00:00Z", "brief": url, "round": False,
                                   "priority": 0, **extra}])
        board.routines = listing(made_on(9, url, "2026-10-29T09:00:00Z"))
        return board

    def test_a_forced_entry_is_launched_not_dropped(self):
        board = self._line(force=True)
        code, _ = board.coders()
        self.assertEqual(len(board.created()), 1)
        self.assertEqual(waiting.load(board.line), [])
        self.assertEqual(code, 0)

    def test_the_dry_pass_says_it_would_drop_and_goes_on(self):
        board = self._line()
        code, out = board.coders("--dry-run")
        self.assertEqual(board.created(), [])
        self.assertIn("would be dropped", out)
        self.assertEqual(code, 0)


if __name__ == "__main__":
    unittest.main()
