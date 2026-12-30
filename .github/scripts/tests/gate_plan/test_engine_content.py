"""What a changed content file of the engine runs (`gate_content.py`)."""

from __future__ import annotations

import unittest

import gate_content
import gate_plan

from .fixtures import CI
from .test_workspace import SOURCES
from .test_workspace import plan as today

MEMBERS = {"": "rusty", "crates/a": "a", "crates/core": "rusty-core"}
LIBRARY = "engine/textures/library/"
RECIPE, PART = LIBRARY + "rust.graph.json", LIBRARY + "parts/pits.graph.json"
FILES = {RECIPE: f'{{"path": "{PART}"}}', PART: "{}", LIBRARY + "flat.graph.json": "{}",
         "engine/scripts/ui/axis.lua": "", "engine/scripts/ui/slider.lua": 'local A = require("ui.axis")',
         "games/city/scripts/s.lua": f'local L = "{LIBRARY}"\nlocal a = L .. "rust.graph.json"',
         "games/lab/scripts/s.lua": f'-- "{RECIPE}"\nlocal L = "{LIBRARY}"'}


def test(literal: str) -> str:
    return f"#[test]\nfn t() {{ {literal}; }}"


def plan(path: str, **sources: str) -> gate_plan.Plan:
    """`x` is `tests/x.rs`; `files` and `seeder`, sources of the crate `a`."""
    named = {f"crates/a/src/{k}.rs" if k in ("files", "seeder") else f"tests/{k}.rs": v for k, v in sources.items()}
    named[gate_content.HASHED] = test("")
    return gate_plan.plan([path], MEMBERS, CI, sources={"tests/main.rs": "", **named}, content=FILES)


def ran(p: gate_plan.Plan) -> set[str]:
    return {r.module for r in p.readers if r.crate == "rusty"}


class Readers(unittest.TestCase):
    def test_a_recipe_runs_who_names_it_or_a_folder_over_it_and_the_game_that_wears_it(self):
        p = plan(RECIPE, folder=test('join("textures").join("library")'), full=test(f'"{RECIPE}"'),
                 made=test('format!("engine/textures/library/{m}.graph.json")'),
                 invented=test(f'"{LIBRARY}gone.graph.json"'), sibling=test(f'"{LIBRARY}flat.graph.json"'),
                 lone=test('"textures"'), project=test('"assets/textures"'))
        self.assertEqual(ran(p), {"folder", "full", "made", "invented", "gpu::test_games::city"})
        self.assertEqual((p.fallback, p.smoke, p.crates, p.games), (None, None, [], {"gpu::test_games::city"}))
        self.assertIn(gate_content.HASHED, {r.file for r in p.readers})

    def test_a_part_runs_the_readers_of_what_uses_it(self):
        p = plan(PART, full=test(f'"{RECIPE}"'), other=test(f'"{LIBRARY}flat.graph.json"'))
        self.assertEqual(ran(p), {"full", "gpu::test_games::city"})

    def test_a_script_runs_the_readers_of_who_requires_it_and_of_its_seeded_copy(self):
        p = plan("engine/scripts/ui/axis.lua", seeded=test('"assets/scripts/ui/slider.lua"'),
                 lone=test('engine_dir().join("scripts")'))
        self.assertEqual(ran(p), {"seeded", "lone"})

    def test_saying_a_production_readers_module_is_not_reading_the_file(self):
        p = plan("engine/icon/new.png", files='pub fn f() { "engine/icon/new.png"; }', other=test("files::g()"))
        self.assertNotIn("other", ran(p))

    def test_a_name_alone_counts_where_the_engines_folder_is_asked_for_or_the_file_is_seeded(self):
        p = plan("engine/icon/new.png", asks=test('engine_dir().join("new.png")'), theirs=test('"new.png"'))
        self.assertEqual(ran(p), {"asks"})
        self.assertEqual(ran(plan("engine/scripts/ui/axis.lua", named=test('"axis.lua"'))), {"named"})

    def test_a_file_nothing_names_runs_the_smoke_set(self):
        p = plan("engine/icon/new.png", scene_roundtrip=test(""))
        self.assertIsNone(p.fallback)
        self.assertIn("nothing names it", p.smoke)
        self.assertEqual(ran(p), {"scene_roundtrip"})


class Held(unittest.TestCase):
    EMBED = 'pub const AXES: &[&str] = &[include_str!("engine/scripts/ui/axis.lua")];'
    SEED = "pub fn seed() { write(AXES) }\npub fn other() {}"

    def test_who_names_the_constant_holding_the_file_or_what_seeds_from_it_runs(self):
        p = plan("engine/scripts/ui/axis.lua", files=self.EMBED, seeder=self.SEED, direct=test("AXES.len()"),
                 seeded=test("seeder::seed()"), by_path=test("seeder::other()"))
        self.assertEqual(ran(p), {"direct", "seeded"})

    def test_a_helper_in_a_folders_mod_runs_the_folders_tests(self):
        sources = {"tests/ui/mod.rs": "mod drag;\nfn new() { seeder::seed() }", "tests/ui/drag.rs": test("")}
        p = gate_plan.plan(["engine/scripts/ui/axis.lua"], MEMBERS, CI, content=FILES, sources={
            "tests/main.rs": "mod ui;", "crates/a/src/files.rs": self.EMBED, "crates/a/src/seeder.rs": self.SEED,
            gate_content.HASHED: test(""), **sources})
        self.assertIn("ui", ran(p))

    def test_a_script_is_named_by_its_stem_where_its_instance_is_asked_for(self):
        p = plan("engine/scripts/ui/axis.lua", asks=test('"Scene.GetScript(find(\'a\'), \'axis\').value"'),
                 word=test('"axis"'))
        self.assertEqual(ran(p), {"asks"})


class Today(unittest.TestCase):
    def test_an_embedded_script_runs_the_tests_that_reach_it_through_what_seeds_it(self):
        for script, module in (("ui/slider", "ui::widgets"), ("ui/range_axis", "ui::widgets"),
                               ("player_controller", "scenario_api"), ("bot", "nav::off_floor")):
            with self.subTest(script=script):
                self.assertIn(module, today(f"engine/scripts/{script}.lua").modules["rusty"])

    def test_asphalt_runs_the_librarys_readers_and_the_city(self):
        p = today(LIBRARY + "asphalt.graph.json")
        self.assertEqual((p.fallback, p.smoke, p.crates, p.games), (None, None, [], {"gpu::test_games::city"}))
        self.assertIn("texture_library", p.modules["rusty"])
        self.assertIn("project::content", p.modules["rusty-core"])
        self.assertIn("authoring::material::graphs", p.modules["rusty-edit"])
        self.assertIn("api::texture::ops", p.modules["rusty-script"])
        self.assertNotIn("rusty-dev", p.modules)

    def test_a_recipe_the_city_names_by_its_stem_alone_is_worn(self):
        self.assertEqual(today(LIBRARY + "brick_wall.graph.json").games, {"gpu::test_games::city"})

    def test_a_script_no_game_names_plays_none_whoever_else_names_it(self):
        p = today("engine/scripts/bot.lua")
        self.assertEqual((p.fallback, p.games), (None, set()))
        self.assertNotIn("gpu::test_games", {r.module for r in p.readers})

    def test_the_diff_that_ran_every_gate_runs_the_librarys_readers(self):
        p = today(LIBRARY + "ceramic_tile.graph.json", LIBRARY + "parts/grunge.graph.json",
                  "tests/texture_library/marks.rs", "tests/fixtures/project/scenarios/library/previews.lua")
        self.assertIsNone(p.fallback)
        # `Material.ApplyStyle` bakes the graphs in `marks/`, which use the grunge.
        self.assertEqual((p.crates, p.smoke, p.games), (["rusty-edit"], None, {"gpu::test_games::city"}))
        self.assertEqual(set(p.modules["rusty"]), {"gpu::test_games::city", "layout", "texture_library"})

    def test_what_is_in_no_folder_the_rule_knows_still_runs_everything(self):
        for path in ("engine/new/a.bin", "engine/README.txt"):
            with self.subTest(path=path):
                self.assertIn("no rule names it", today(path).fallback)

    def test_no_source_reads_the_fixture_the_plan_skips(self):
        folder = gate_plan.UNREAD_FIXTURES.removeprefix("tests/fixtures/project/").removesuffix("/**")
        self.assertTrue((gate_plan.ROOT / "tests/fixtures/project" / folder).is_dir())
        self.assertFalse([f for f, text in SOURCES.items() if folder in text])


if __name__ == "__main__":
    unittest.main()
