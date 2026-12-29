"""What a changed shader runs (`gate_shaders.py`)."""

from __future__ import annotations

import unittest

import gate_plan
import gate_shaders

from .fixtures import CI
from .test_workspace import SOURCES
from .test_workspace import plan as today

MEMBERS = {"": "rusty", "crates/a": "a", "crates/render": "rusty-render", "crates/shadergen": "rusty-shadergen"}
TESTED = "\n#[cfg(test)]\nmod tests {\n#[test]\nfn t() {}\n}"
WGSL = {"common.wgsl": "", "sky/look.wgsl": "#define_import_path sky::look\n#import common::PI",
        "fog/air.wgsl": "#import sky::look::{colour}", "fog.wgsl": "#import fog::air", "ui.wgsl": "#import sky::lookup"}
RUST = {f"crates/render/src/{name}/mod.rs": f'fn f() {{ load("{name}.wgsl"); }}{TESTED}' for name in ("fog", "ui")}


def plan(file: str, wgsl=None, **rust: str) -> gate_plan.Plan:
    """`a__x` is `crates/a/src/x.rs`, `t__x` is `tests/x.rs`."""
    named = {("tests/" if k.startswith("t__") else "crates/a/src/") + k[3:].replace("__", "/") + ".rs": v for k, v in rust.items()}
    return gate_plan.plan([gate_shaders.SHADERS + file], MEMBERS, CI, sources={"tests/main.rs": "", **RUST, **named}, shaders=wgsl or WGSL)


def test(literal: str) -> str:
    return f"#[test]\nfn t() {{ {literal}; }}"


class Pipelines(unittest.TestCase):
    def test_a_shader_runs_the_module_that_loads_it_through_its_imports_and_compiles_no_rust(self):
        p = plan("sky/look.wgsl")
        self.assertEqual((p.fallback, p.crates, p.modules), (None, ["rusty-shadergen"], {"rusty-render": ["fog"]}))
        self.assertEqual((p.smoke, p.clippy, p.doc, p.code), (None, False, False, True))

    def test_one_most_pipelines_import_runs_the_smoke_set_in_their_place(self):
        many = {f"p{n}.wgsl": "#import common::PI" for n in range(gate_shaders.WIDEST + 1)}
        loads = {f"a__p{n}": f'fn f() {{ load("p{n}.wgsl"); }}{TESTED}' for n in range(gate_shaders.WIDEST + 1)}
        p = plan("common.wgsl", {**WGSL, **many}, **loads)
        self.assertIn("most pipelines are built from it", p.smoke)
        self.assertEqual(p.modules, {})

    def test_one_nothing_loads_runs_the_smoke_set(self):
        self.assertIn("no test of a pipeline", plan("sky/lost.wgsl").smoke)


    def test_every_way_an_import_is_written_is_followed(self):
        for line in ("#import sky::{look, moon}", "#import sky::{\n    moon,\n    look, // the sky\n}", "#import sky::look as l",
                     "#import sky::{moon::{a, b}, look::{colour}}", "#import sky::look::colour"):
            with self.subTest(line=line):
                self.assertEqual(plan("sky/look.wgsl", {**WGSL, "ui.wgsl": line}).modules, {"rusty-render": ["fog", "ui"]})
        self.assertEqual(plan("sky/look.wgsl", {**WGSL, "ui.wgsl": "#import sky::{lookup, moon}"}).modules, {"rusty-render": ["fog"]})

    def test_a_loader_with_no_test_runs_who_builds_it_the_folder_over_it_and_the_smoke_set(self):
        rust = {"crates/render/src/bake/gather/mod.rs": 'pub fn gather_pass() { load("lost.wgsl"); }',
                "crates/render/src/bake/mod.rs": "mod gather;" + TESTED, "crates/a/src/dir_tests.rs": test('"engine/shaders"')}
        for user, modules, smoke in (("", ["bake"], True), ("fn f() { gather_pass(); }", ["bake", "user"], False)):
            with self.subTest(user=user):
                p = gate_plan.plan([gate_shaders.SHADERS + "lost.wgsl"], MEMBERS, CI, shaders={"lost.wgsl": ""}, sources={
                    "tests/main.rs": "", **rust, "crates/render/src/user.rs": user + TESTED})
                self.assertEqual((p.modules, bool(p.smoke)), ({"a": ["dir_tests"], "rusty-render": modules}, smoke))


class Readers(unittest.TestCase):
    def test_a_test_naming_the_file_or_the_folder_runs_by_its_module(self):
        for literal in ('include_str!("../../../engine/shaders/sky/look.wgsl")', '"sky/look.wgsl"',
                        '"engine/shaders"', 'root().join("engine").join("shaders")', '"../engine/shaders/"'):
            with self.subTest(literal=literal):
                self.assertEqual(plan("sky/look.wgsl", a__mirror_tests=test(literal)).modules.get("a"), ["mirror_tests"])

    def test_another_shader_of_the_name_is_no_reader(self):
        for literal in ('"engine/shaders/look.wgsl"', '"dusky/look.wgsl"', '"engine/shaders/sky"', '"assets/shaders"'):
            with self.subTest(literal=literal):
                self.assertNotIn("a", plan("sky/look.wgsl", a__mirror_tests=test(literal)).modules)

    def test_a_helper_that_reads_it_and_a_file_that_is_no_shader_run_everything(self):
        self.assertIsNotNone(plan("sky/look.wgsl", t__common__mod='pub fn f() { "engine/shaders"; }').fallback)
        self.assertIsNotNone(plan("notes.txt").fallback)


class Today(unittest.TestCase):
    def test_every_file_naming_a_shader_is_in_its_plan(self):
        # Found independently: a line of code outside the composer holding the path.
        for shader in ("common.wgsl", "sky/look.wgsl", "forward/lightmap.wgsl", "forward/specular_aa.wgsl", "postfx/ssil.wgsl"):
            self.assertTrue((gate_plan.ROOT / gate_shaders.SHADERS / shader).is_file())
            p = today(gate_shaders.SHADERS + shader)
            said = {f for f, text in SOURCES.items() if not f.startswith("crates/shadergen/")
                    and any(f"engine/shaders/{shader}" in l.split("//")[0] for l in text.splitlines())}
            for file in said:
                with self.subTest(shader=shader, file=file):
                    self.assertIn(file.rsplit("/", 1)[0], {r.file.rsplit("/", 1)[0] for r in p.readers})

    def test_a_part_of_the_surface_shader_runs_the_surface_pipelines_tests(self):
        for shader in ("forward/parallax.wgsl", "forward/detail.wgsl"):
            self.assertIn("gpu::pipelines::surface::surface_tests", today(gate_shaders.SHADERS + shader).modules["rusty-render"])

    def test_a_pass_runs_its_own_folder_and_no_other_pass(self):
        p = today("engine/shaders/postfx/ssil.wgsl")
        self.assertTrue(p.modules["rusty-render"])
        self.assertFalse([m for m in p.modules["rusty-render"] if m.startswith(("postfx", "passes")) and "ssil" not in m])


if __name__ == "__main__":
    unittest.main()
