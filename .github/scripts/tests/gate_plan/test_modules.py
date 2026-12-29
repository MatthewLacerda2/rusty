"""What a changed `.rs` runs: its folder's tests and those of the files that name it."""

from __future__ import annotations

import unittest

import gate_modules
import gate_names
import gate_plan

from .fixtures import CI
from .test_workspace import MEMBERS as WORKSPACE
from .test_workspace import SOURCES

MEMBERS = {"": "rusty", "crates/render": "rusty-render", "crates/nav": "rusty-nav"}
TESTED = "#[cfg(test)]\nmod tests {\n#[test]\nfn t() {}\n}\n"
TREE = {
    "crates/render/src/lib.rs": "pub mod ibl;\npub mod fog;\npub mod setup;",
    "crates/render/src/ibl/mod.rs": "mod live;\nmod sky;\n" + TESTED,
    "crates/render/src/ibl/live/mod.rs": "mod refresh;\n#[cfg(test)]\nmod slice_tests;",
    "crates/render/src/ibl/live/refresh.rs": "pub(super) fn due_now() {}\n" + TESTED,
    "crates/render/src/ibl/live/slice_tests.rs": "#[test]\nfn t() {}",
    "crates/render/src/ibl/sky.rs": "pub fn sky_rows() {}\n" + TESTED,
    "crates/render/src/fog/mod.rs": "fn f() { crate::ibl::sky::sky_rows(); }\n" + TESTED,
    "crates/render/src/setup.rs": "pub fn quiet() {}",
    "crates/nav/src/lib.rs": "mod grid;\nmod walk;",
    "crates/nav/src/grid.rs": "pub fn grid_cells() {}\n" + TESTED,
    "crates/nav/src/walk.rs": TESTED,
    "tests/main.rs": "mod nav;\nmod other;",
    "tests/nav.rs": "use rusty::nav::grid_cells;\n#[test]\nfn t() { grid_cells(); }",
    "tests/other.rs": "#[test]\nfn t() {}",
}


def plan(path: str, **more: str) -> gate_plan.Plan:
    return gate_plan.plan([path], MEMBERS, CI, sources={**TREE, **more})


class Unit(unittest.TestCase):
    def test_a_file_runs_its_folder_and_not_the_folders_around_it(self):
        p = plan("crates/render/src/ibl/live/refresh.rs")
        self.assertEqual((p.crates, p.modules, p.smoke), ([], {"rusty-render": ["ibl::live"]}, None))

    def test_a_folders_other_subfolders_are_units_of_their_own(self):
        p = plan("crates/render/src/ibl/sky.rs")
        self.assertEqual(p.modules, {"rusty-render": ["fog", "ibl::sky", "ibl::tests"]})

    def test_a_changed_test_file_runs_alone(self):
        self.assertEqual(plan("crates/render/src/ibl/live/slice_tests.rs").modules, {"rusty-render": ["ibl::live::slice_tests"]})

    def test_a_test_file_that_is_gone_runs_its_folder(self):
        p = plan("crates/render/src/ibl/live/gone_tests.rs")
        self.assertEqual((p.modules, p.smoke), ({"rusty-render": ["ibl::live"]}, None))

    def test_a_small_crate_runs_whole_and_its_namers_by_name(self):
        p = plan("crates/nav/src/grid.rs")
        self.assertEqual((p.crates, p.modules), (["rusty-nav"], {"rusty": ["nav"]}))

    def test_a_dependent_that_names_nothing_of_it_does_not_run(self):
        self.assertEqual(plan("crates/nav/src/walk.rs").modules, {})

    def test_a_binary_with_tests_of_its_own_runs_its_whole_package(self):
        for text, crates in (("fn main() {}", []), ("fn main() {}\n" + TESTED, ["rusty"])):
            with self.subTest(text=text):
                self.assertEqual(plan("src/bin/tool.rs", **{"src/bin/tool.rs": text}).crates, crates)


class Smoke(unittest.TestCase):
    def test_a_crate_root_and_a_file_no_test_names_run_it(self):
        self.assertIn("the crate's root", plan("crates/render/src/lib.rs").smoke)
        self.assertIn("no test names it", plan("crates/render/src/setup.rs").smoke)

    def test_a_name_too_widely_said_runs_it_in_place_of_its_users(self):
        users = {f"crates/render/src/u{n}.rs": "fn f() { sky_rows(); }\n" + TESTED for n in range(gate_names.WIDEST)}
        p = plan("crates/render/src/ibl/sky.rs", **users)
        self.assertIn("everything goes through sky_rows", p.smoke)
        # `fog` goes through the module by path, which says more than the name does.
        self.assertEqual(p.modules, {"rusty-render": ["fog", "ibl::sky", "ibl::tests"]})

    def test_a_file_that_builds_a_pipeline_runs_the_test_that_counts_them(self):
        file, module = gate_modules.COUNTED
        p = plan("crates/render/src/ibl/live/refresh.rs", **{
            file: "#[test]\nfn t() {}", "crates/render/src/ibl/live/refresh.rs": "struct P(LazyPipeline);"})
        self.assertIn(module, p.modules["rusty-render"])
        self.assertIsNone(p.smoke)

    def test_every_row_is_a_test_of_today(self):
        names = gate_names.of(WORKSPACE, SOURCES)
        for file, module, why in gate_modules.SMOKE:
            with self.subTest(module=module):
                held = gate_modules.tests_of(file, names)
                name = module.rsplit("::", 1)[-1]
                self.assertTrue(module in held or f"fn {name}(" in SOURCES[file], held)
                self.assertTrue(why)
        self.assertLessEqual(set(gate_modules.NARROWED), set(WORKSPACE.values()))


class Folded(unittest.TestCase):
    def test_a_folder_is_said_once_only_when_all_its_tests_run(self):
        names = gate_names.of(MEMBERS, TREE)
        live = {"ibl::live::refresh::tests", "ibl::live::slice_tests"}
        self.assertEqual(gate_modules.folded("rusty-render", live, names), ["ibl::live"])
        self.assertEqual(gate_modules.folded("rusty-render", {"ibl::live::slice_tests"}, names), ["ibl::live::slice_tests"])


if __name__ == "__main__":
    unittest.main()
