"""`make taa-quality`'s arguments and tables, and what it refuses before it renders."""

from __future__ import annotations

import contextlib
import importlib.util
import io
import json
import re
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import taaquality
from taaquality import COLUMNS, Refused, render

ROOT = Path(__file__).resolve().parents[4]
SPEC = importlib.util.spec_from_file_location("taa_quality_cmd", ROOT / ".github/scripts/taa-quality.py")
cmd = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(cmd)


def row(value: float) -> dict:
    return {key: value for key, _, _ in COLUMNS}


class Ask(unittest.TestCase):
    def test_modes_come_in_table_order_without_the_reference(self):
        self.assertEqual(taaquality.modes("taau_050,none,ref"), ["none", "taau_050"])
        self.assertEqual(len(taaquality.modes("")), 9)
        for bad in ("tsaa", "ref"):
            with self.assertRaises(Refused):
                taaquality.modes(bad)

    def test_a_view_is_a_pose_or_names(self):
        self.assertEqual(taaquality.views("1,-2.5,3,90,-.5", False), [("pose", "1, -2.5, 3, 90, -.5")])
        printed = "1e+20,-4.371139e-08,3,90,0"  # as Lua prints a huge and a near-zero coordinate
        self.assertEqual(taaquality.views(printed, False), [("pose", printed.replace(",", ", "))])
        self.assertEqual(taaquality.views("bars,strip,bars", True), [("bars", '"bars"'), ("strip", '"strip"')])
        self.assertEqual(taaquality.views("", False), [("camera", "")])
        self.assertEqual([v for v, _ in taaquality.views("", True)], list(taaquality.VIEWS))

    def test_a_view_that_is_neither_is_refused(self):
        for bad, own in (("1,2,3,4", False), ("1,2,3,4,nan", False), ("1,2,3,4,5e", False), ("../up", False), ('a"b', False), ("roof", True)):
            with self.subTest(view=bad), self.assertRaises(Refused):
                taaquality.views(bad, own)

    def test_the_test_game_has_every_view_named(self):
        recipe = (ROOT / "games/taa/recipe.lua").read_text()
        self.assertEqual(tuple(re.findall(r'\bview\("(\w+)"', recipe)), taaquality.VIEWS)

    def test_a_size_too_small_to_crop_or_malformed_is_refused(self):
        self.assertEqual(taaquality.size("64x36"), (64, 36))
        for bad in ("", "0x0", "16x16", "1920", "9999x100"):
            with self.subTest(size=bad), self.assertRaises(Refused):
                taaquality.size(bad)


class Tables(unittest.TestCase):
    def test_the_change_is_signed_and_names_what_it_cannot_compare(self):
        said = taaquality.change({"none": row(3.0), "taa": row(2.5)}, {"taa": row(3.0), "taau_050": row(1.0)})
        self.assertIn("-0.50", said)
        self.assertIn("not compared (in one run only): none, taau_050", said)
        self.assertNotIn("-0.0 ", taaquality.change({"taa": row(2.999)}, {"taa": row(3.0)}))

    def test_an_earlier_run_must_hold_the_view_at_this_size(self):
        with tempfile.TemporaryDirectory() as tmp:
            kept = Path(tmp, "bars")
            kept.mkdir()
            scores = kept / "scores.json"
            scores.write_text(json.dumps({"res": "64x36", "modes": {"taa": row(1.0)}}))
            self.assertEqual(cmd.earlier(Path(tmp), "bars", "64x36"), {"taa": row(1.0)})
            with self.assertRaisesRegex(Refused, "one size"):
                cmd.earlier(Path(tmp), "bars", "1920x1080")
            with self.assertRaisesRegex(Refused, "no scores"):
                cmd.earlier(Path(tmp), "water", "64x36")
            scores.write_text('{"res": "64x36", "mo')
            with self.assertRaisesRegex(Refused, "no scores"):
                cmd.earlier(Path(tmp), "bars", "64x36")


class Command(unittest.TestCase):
    def said(self, *argv: str, lacking=()) -> tuple[int, str]:
        err = io.StringIO()
        with (mock.patch.object(taaquality, "missing", lambda: list(lacking)), contextlib.redirect_stderr(err),
              mock.patch.object(render, "binaries", side_effect=AssertionError("built before refusing"))):
            return cmd.main(["--out", "/nowhere/out", *argv]), err.getvalue()

    def test_a_missing_tool_is_named_with_a_status_of_its_own(self):
        status, err = self.said(lacking=["ffmpeg (how)"])
        self.assertEqual(status, 3)
        self.assertIn("missing ffmpeg (how)", err)

    def test_what_cannot_run_is_refused_before_the_build(self):
        for argv, why in ((("--scene", "a.scene"), "give PROJECT too"), (("--before", "/nowhere/out"), "one folder"),
                          (("--modes", "x"), "unknown mode"), (("--res", "1x1"), "each side")):
            with self.subTest(argv=argv):
                status, err = self.said(*argv)
                self.assertEqual(status, 2)
                self.assertIn(why, err)

    def test_a_failed_check_is_said_rather_than_scored(self):
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "results.json").write_text(json.dumps({"expectations": [
                {"message": "fine", "passed": True}, {"message": "the setters took", "passed": False}]}))
            self.assertEqual(render.failure(Path(tmp), "noise"), "the setters took")
            self.assertEqual(render.failure(Path(tmp, "none"), "a\nplay: no scene"), "a\nplay: no scene")

    def test_a_lua_error_is_said_without_its_traceback(self):
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "results.json").write_text(json.dumps({"expectations": [], "passed": False}))
            log = Path(tmp, "console.log")
            log.write_text("[INFO] on\n[ERROR] a script's own\n[ERROR] [Scenario error] runtime error: ref.lua:16: no entity\n"
                           "named 'Entrence'\nstack traceback:\n\t[C]: in ?\n[INFO] off\n")
            self.assertEqual(render.failure(Path(tmp), "play: wrote it (passed: false)"),
                             "runtime error: ref.lua:16: no entity\nnamed 'Entrence'")
            log.write_text("[ERROR] [Scenario error] syntax error\n[WARN] next\n")
            self.assertEqual(render.failure(Path(tmp), "noise"), "syntax error")
            log.write_text("[ERROR] a script's own\n")
            self.assertEqual(render.failure(Path(tmp), "noise"), "noise")

    def test_a_run_that_dies_early_is_not_explained_by_the_last_ones_log(self):
        with tempfile.TemporaryDirectory() as tmp:
            old = Path(tmp, "taa", "run")
            old.mkdir(parents=True)
            Path(old, "console.log").write_text("[ERROR] [Scenario error] of the last run\n")
            with self.assertRaises(Refused) as refused:
                render.render("false", Path(tmp), None, "64x36", "", "taa", Path(tmp))
            self.assertNotIn("last run", str(refused.exception))


if __name__ == "__main__":
    unittest.main()
