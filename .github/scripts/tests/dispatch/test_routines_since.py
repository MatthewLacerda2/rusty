"""What each caller asks the listing to reach back to, past `launch.HORIZON`: a brief's posting,
the oldest ask in the waiting line, the newest session already measured (#3229)."""

from __future__ import annotations

import tempfile
import unittest
from datetime import datetime, timezone
from pathlib import Path
from unittest import mock

from dispatch import launch, waiting
from merging import state
from tests import load
from tests.dispatch.coder_fakes import BRIEF, NOW, Board, Fake

cost_cli = load("coder-cost.py")


def at(stamp: str) -> datetime:
    return datetime.fromisoformat(stamp.replace("Z", "+00:00"))


def spy():
    return mock.patch.object(launch, "routines", wraps=launch.routines)


class Since(unittest.TestCase):
    def test_make_coder_reads_back_to_the_brief(self):
        fake = Fake()
        with spy() as listed:
            fake.run("9")
        # the first reading and the one under the line's lock, on one horizon
        self.assertEqual([call.args[1:] for call in listed.call_args_list], [(at(BRIEF["created_at"]), NOW)] * 2)

    def test_make_coders_reads_back_to_the_oldest_ask_in_the_line(self):
        board = Board({})
        board.open(10)
        board.open(11)
        self.assertIsNone(waiting.save(board.line, [
            {"issue": n, "brief": "u", "asked": asked} for n, asked in
            ((10, "2026-10-02T00:00:00Z"), (11, "2026-10-01T00:00:00Z"))]))
        with spy() as listed:
            board.coders()
        calls = [call.args[1:] for call in listed.call_args_list]
        self.assertGreater(len(calls), 1)  # the pass lists again before it launches
        self.assertEqual(set(calls), {(at("2026-10-01T00:00:00Z"), NOW)})

    def test_coder_cost_reads_back_to_the_newest_kept_session_and_all_with_none(self):
        with tempfile.TemporaryDirectory() as home, mock.patch.object(cost_cli.ghrest, "slug", return_value="o/r"):
            path = Path(home, "coder-cost.json")
            for kept, since in (({}, datetime.min.replace(tzinfo=timezone.utc)),
                                ({"a": {"fired": "2026-10-01T00:00:00Z"}, "b": {"fired": "2026-10-03T00:00:00Z"}},
                                 at("2026-10-03T00:00:00Z"))):
                self.assertIsNone(state.write(path, kept))
                with spy() as listed, mock.patch("builtins.print"):
                    cost_cli.main([], gh=lambda _: [], ask=lambda _: (200, {"data": []}, ""), path=path)
                self.assertEqual(listed.call_args.args[1], since)


if __name__ == "__main__":
    unittest.main()
