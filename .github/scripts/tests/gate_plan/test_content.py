"""What a changed shader or test game runs (`gate_content.py`)."""

from __future__ import annotations

import re
import unittest

import gate_content
import gate_plan
import gate_readers

from .fixtures import CI
from .test_workspace import SOURCES
from .test_workspace import plan as today

MEMBERS = {"": "rusty", "crates/a": "a", "crates/render": "rusty-render", "crates/shadergen": "rusty-shadergen"}
SHADER = "engine/shaders/sky/look.wgsl"


def plan(path: str, **sources: str) -> gate_plan.Plan:
    """`a__x` is `crates/a/src/x.rs`, `t__x` is `tests/x.rs`."""
    named = {("tests/" + k[3:] if k.startswith("t__") else "crates/a/src/" + k[3:]).replace("__", "/") + ".rs": v
             for k, v in sources.items()}
    return gate_plan.plan([path], MEMBERS, CI, sources={"tests/main.rs": "", **named})


def ran(p: gate_plan.Plan) -> list[tuple[str, str | None]]:
    return [(r.crate, r.module) for r in p.readers]


def test(literal: str) -> str:
    return f"#[test]\nfn t() {{ {literal}; }}"


class Shaders(unittest.TestCase):
    def test_a_shader_runs_the_crates_it_is_the_source_of_and_compiles_no_rust(self):
        p = plan(SHADER)
        self.assertEqual((p.fallback, p.crates), (None, ["rusty-render", "rusty-shadergen"]))
        self.assertEqual((p.clippy, p.doc, p.code), (False, False, True))

    def test_a_test_naming_the_file_or_the_folder_runs_by_its_module(self):
        for literal in ('include_str!("../../../engine/shaders/sky/look.wgsl")', '"sky/look.wgsl"',
                        '"engine/shaders"', 'root().join("engine").join("shaders")', '"../engine/shaders/"'):
            with self.subTest(literal=literal):
                p = plan(SHADER, a__mirror_tests=test(literal))
                self.assertEqual((p.crates, ran(p)), (["rusty-render", "rusty-shadergen"], [("a", "mirror_tests")]))

    def test_another_shader_of_the_name_is_no_reader(self):
        for literal in ('"engine/shaders/look.wgsl"', '"dusky/look.wgsl"', '"engine/shaders/sky"', '"assets/shaders"'):
            with self.subTest(literal=literal):
                self.assertEqual(ran(plan(SHADER, a__mirror_tests=test(literal))), [])

    def test_production_code_that_reads_it_runs_its_crate(self):
        self.assertIn("a", plan(SHADER, a__load='fn f() { "engine/shaders"; }').crates)

    def test_a_helper_that_reads_it_and_a_file_that_is_no_shader_run_everything(self):
        self.assertIsNotNone(plan(SHADER, t__common__mod='pub fn f() { "engine/shaders"; }').fallback)
        self.assertIsNotNone(plan("engine/shaders/notes.txt").fallback)

    def test_every_file_naming_a_shader_of_today_is_in_its_plan(self):
        # Found independently: a line of code outside the two crates holding the path.
        root = gate_plan.ROOT / gate_content.SHADERS
        for shader in ("common.wgsl", "sky/look.wgsl", "forward/lightmap.wgsl", "forward/specular_aa.wgsl"):
            self.assertTrue((root / shader).is_file())
            p = today(gate_content.SHADERS + shader)
            for file, text in SOURCES.items():
                if f"engine/shaders/{shader}" in "\n".join(l.split("//")[0] for l in text.splitlines()):
                    with self.subTest(shader=shader, file=file):
                        crate = next((c for c in p.crates if file.startswith(f"crates/{c.removeprefix('rusty-')}/")), None)
                        self.assertTrue(crate or file in {r.file for r in p.readers})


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
        self.assertEqual(ran(plan("games/shared/hud.lua", a__hud_tests=test('"games/shared"'))),
                         [("a", "hud_tests"), ("rusty", "gpu::test_games")])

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
