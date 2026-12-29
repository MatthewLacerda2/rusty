"""What a changed test game runs (`gate_content.py`)."""

from __future__ import annotations

import re
import unittest

import gate_content
import gate_plan
import gate_run

from .fixtures import CI
from .test_workspace import SOURCES
from .test_workspace import plan as today

MEMBERS = {"": "rusty", "crates/a": "a"}


def plan(path: str, **sources: str) -> gate_plan.Plan:
    """`a__x` is `crates/a/src/x.rs`, `t__x` is `tests/x.rs`."""
    named = {("tests/" + k[3:] if k.startswith("t__") else "crates/a/src/" + k[3:]).replace("__", "/") + ".rs": v
             for k, v in sources.items()}
    return gate_plan.plan([path], MEMBERS, CI, sources={"tests/main.rs": "", **named})


def ran(p: gate_plan.Plan) -> list[tuple[str, str | None]]:
    return [(r.crate, r.module) for r in p.readers]


def test(literal: str) -> str:
    return f"#[test]\nfn t() {{ {literal}; }}"


class Games(unittest.TestCase):
    PLAYED = [("rusty", "gpu::test_games::city"), ("rusty", gate_content.EVERY_GAME)]

    def test_a_game_runs_its_own_play_test_and_what_generates_it(self):
        p = plan("games/city/recipe.lua", a__kit_tests=test('find(&games_dir(), "city")'),
                 t__origin=test('engine_bin!("game").args(["city", "--out"])'),
                 t__other=test('engine_bin!("game").arg("lab")'), t__word=test('"city"'))
        self.assertEqual(sorted(ran(p)), sorted([("a", "kit_tests"), ("rusty", "origin"), *self.PLAYED]))
        self.assertEqual((p.fallback, p.crates, p.clippy), (None, [], False))

    def test_a_test_of_one_game_beside_the_play_tests_runs_with_that_game(self):
        p = plan("games/sparks/recipe.lua",
                 t__gpu__test_games__station_x=test('copy(&games_dir().join("sparks"))'),
                 t__gpu__test_games__shots=test('copy(&games_dir().join("lab"))'))
        self.assertIn(("rusty", "gpu::test_games::station_x"), ran(p))
        self.assertNotIn(("rusty", "gpu::test_games::shots"), ran(p))

    def test_the_shared_scripts_run_every_game(self):
        p = plan("games/shared/hud.lua", a__hud_tests=test('"games/shared"'))
        self.assertEqual(ran(p), [("rusty", "gpu::test_games"), ("a", "hud_tests")])
        self.assertNotIn(gate_content.PLAYED, gate_run.picked(p))

    def test_the_generator_runs_every_game_and_no_other_change_plays_one(self):
        for path in ("crates/dev/src/game/generate.rs", "src/bin/game.rs"):
            with self.subTest(path=path):
                p = today(path)
                self.assertTrue(p.games)
                self.assertIn("gpu::test_games", {r.module for r in p.readers})
        for p in (today("tests/gpu/test_games/mod.rs"), gate_plan.Plan(crates=["rusty"])):
            self.assertIn(gate_content.PLAYED, gate_run.picked(p))
        self.assertNotIn("test_games", gate_run.picked(today("crates/render/src/ibl/realtime/refresh.rs")))

    def test_a_file_of_no_game_is_not_placed(self):
        self.assertIn("no rule names it", plan("games/notes.txt").fallback)

    def test_every_game_of_today_has_the_test_its_plan_names(self):
        suite = SOURCES[gate_content.PLAY_FILE]
        self.assertIn(f"fn {gate_content.EVERY_GAME.rsplit('::', 1)[1]}(", suite)
        listed = re.search(r"\ngames! \{(.*?)\n\}", suite, re.S)[1]
        for game in (gate_plan.ROOT / "games").iterdir():
            if game.is_dir() and game.name != gate_content.SHARED:
                with self.subTest(game=game.name):
                    self.assertRegex(listed, rf"\b{game.name},")
                    self.assertIn(f"gpu::test_games::{game.name}", {r.module for r in today(f"games/{game.name}/x.lua").readers})

    def test_whoever_starts_the_game_binary_and_names_a_game_is_in_its_plan(self):
        found = {r.file for r in today("games/city/recipe.lua").readers}
        self.assertLessEqual({"tests/floating_origin/city.rs", "crates/dev/src/game/city_kit_tests.rs",
                              "crates/dev/src/game/city_pieces_tests.rs"}, found)
        self.assertIn("tests/gpu/taa_quality.rs", {r.file for r in today("games/taa/recipe.lua").readers})


if __name__ == "__main__":
    unittest.main()
