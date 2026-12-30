"""Which root tests a changed file under `tests/` runs (`gate_suite.py`)."""

from __future__ import annotations

import unittest

import gate_readers
import gate_run
import gate_suite

from .fixtures import RECIPES
from .test_workspace import MEMBERS, SOURCES
from .test_workspace import plan as today

TEST = "#[test]\nfn t() {}\n"


def modules(path: str, **files: str) -> list[str] | None:
    """The modules `path` runs in a suite of `files` (`a__b` is `tests/a/b.rs`)."""
    sources = {"tests/main.rs": "mod gpu;", path: TEST,
               **{f"tests/{name.replace('__', '/')}.rs": text for name, text in files.items()}}
    found = gate_suite.readers(path, sources)
    return None if found is None else [r.module for r in found]


class Users(unittest.TestCase):
    PATH = "tests/gpu/fog/scene.rs"

    def test_a_test_nothing_uses_runs_alone(self):
        self.assertEqual(modules("tests/gpu/a.rs", gpu__mod="mod a;\nmod b;", gpu__b=TEST), ["gpu::a"])

    def test_every_way_a_path_reaches_a_module_runs_its_user(self):
        for text in ("fn t() { crate::gpu::fog::scene::make(); }", "use crate::gpu::fog::scene::make;",
                     "use crate::gpu::{fog::{haze, scene}, ui};", "use crate::gpu::fog::*;",
                     "use super::fog::scene;", "use crate::gpu::fog;\nfn t() { fog::scene::make(); }",
                     "use crate::gpu::fog as f;\nfn t() { f::scene::make(); }",
                     "use super::fog as f;\nfn t() { f::scene::make(); }"):
            with self.subTest(text=text):
                self.assertEqual(modules(self.PATH, gpu__user=text + TEST), ["gpu::fog::scene", "gpu::user"])

    def test_a_neighbour_names_it_bare_and_through_super(self):
        for text in ("use super::*;\nfn t() { scene::make(); }", "use super::scene::make;",
                     "mod inner { use super::super::scene::make; }"):
            with self.subTest(text=text):
                self.assertEqual(modules(self.PATH, gpu__fog__near=text + TEST), ["gpu::fog::near", "gpu::fog::scene"])

    def test_another_module_of_the_name_a_crate_a_comment_and_a_string_are_no_use(self):
        for text in ("use rusty::scene::Scene;", "use crate::gpu::ui::scene::make;", "use super::scene::make;",
                     "// crate::gpu::fog::scene::make", 'const S: &str = "crate::gpu::fog::scene";'):
            with self.subTest(text=text):
                self.assertEqual(modules(self.PATH, gpu__ui__x=text + TEST), ["gpu::fog::scene"])

    def test_the_users_of_a_user_run_too(self):
        self.assertEqual(modules(self.PATH, gpu__rig="use super::fog::scene;\npub fn rig() {}",
                                 other="use crate::gpu::rig::rig;\n" + TEST), ["gpu::fog::scene", "gpu::rig", "other"])

    def test_a_re_export_is_followed_to_its_folder(self):
        self.assertEqual(modules(self.PATH, gpu__fog__mod="mod scene;\npub use scene::make;",
                                 gpu__x="use super::fog::make;\n" + TEST), ["gpu::fog", "gpu::fog::scene", "gpu::x"])

    def test_a_helper_most_of_the_suite_uses_is_not_narrowed(self):
        users = {f"u{n}": "use crate::play::run;\n" + TEST for n in range(gate_suite.WIDEST)}
        self.assertIsNone(modules("tests/play.rs", **users))


class Declarations(unittest.TestCase):
    def test_a_file_of_mod_lines_runs_the_layout_guard_alone(self):
        text = '//! Doc.\n#![allow(dead_code)]\npub use b::{c, d};\n#[cfg(feature = "dev")]\nmod a;\npub mod b;\n'
        self.assertEqual(modules("tests/gpu/mod.rs", gpu__mod=text, layout=TEST), ["layout"])

    def test_one_line_more_runs_its_module(self):
        for line in ("fn f() {}", "const N: u32 = 1;", '#[path = "x.rs"]\nmod x;'):
            with self.subTest(line=line):
                self.assertEqual(modules("tests/gpu/mod.rs", gpu__mod="mod a;\n" + line), ["gpu"])

    def test_the_guard_runs_beside_a_changed_test(self):
        self.assertEqual(modules("tests/a.rs", layout=TEST), ["a", "layout"])


class Today(unittest.TestCase):
    """On this repository's suite."""

    def test_adding_a_gpu_test_does_not_run_them_all(self):
        p = today("tests/main.rs", "tests/gpu/mod.rs", "tests/gpu/camera_background.rs")
        self.assertEqual((p.fallback, p.crates), (None, []))
        self.assertEqual({r.module for r in p.readers}, {"gpu::camera_background", "layout"})
        self.assertTrue(p.clippy and p.doc)
        self.assertNotIn("test-doc", [name for name, _ in gate_run.steps(p, RECIPES)])

    def test_a_helper_of_the_whole_suite_runs_the_smoke_set(self):
        for path in ("tests/play.rs", "tests/temp.rs"):
            p = today(path)
            self.assertEqual((p.crates, p.smoke), ([], f"{path}: most of the suite uses it"))
            self.assertIn("layout", p.modules["rusty"])

    def test_a_file_that_names_a_helper_by_crate_path_is_among_its_users(self):
        for helper, by in (("yardstick", "crate::yardstick::"), ("spawn", "crate::spawn::")):
            found = {r.module for r in gate_suite.readers(f"tests/{helper}.rs", SOURCES)}
            users = [f for f, text in SOURCES.items() if f.startswith("tests/") and f != "tests/main.rs"
                     and any(by in line.split("//")[0] for line in text.splitlines())]
            self.assertTrue(users)
            for file in users:
                with self.subTest(helper=helper, file=file):
                    self.assertIn(gate_readers.module_of(file, "", SOURCES), found)

    def test_a_file_beside_the_tests_runs_the_test_that_names_it(self):
        p = today("tests/scene_format/scene.fingerprint")
        self.assertEqual((p.crates, [r.module for r in p.readers], p.clippy), ([], ["scene_format"], False))
        self.assertEqual(today("tests/ui/nobody.lua").crates, [MEMBERS[""]])


if __name__ == "__main__":
    unittest.main()
