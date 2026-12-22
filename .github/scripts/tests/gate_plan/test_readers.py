"""The tests a code-read Markdown change runs: the sources that name it (#3005)."""

from __future__ import annotations

import unittest

import gate_plan
import gate_readers
import gate_run

from .fixtures import CI, RECIPES

MEMBERS = {"": "rusty", "crates/a": "a"}
PAGE = "docs/api/Time.md"


def plan(sources: dict[str, str], *paths: str) -> gate_plan.Plan:
    return gate_plan.plan(list(paths or [PAGE]), MEMBERS, CI, sources={"tests/main.rs": "", **sources})


class Found(unittest.TestCase):
    def test_a_test_naming_the_folder_or_the_page_runs_its_module(self):
        for literal in ('"docs/api"', '"docs/api/"', '"docs/api/{name}"', f'"{PAGE}"'):
            with self.subTest(literal=literal):
                p = plan({"tests/drift/mod.rs": f"#[test]\nfn t() {{ {literal}; }}"})
                self.assertEqual([(r.crate, r.module) for r in p.readers], [("rusty", "drift")])
                self.assertIn("(package(=rusty) & test(/^drift::/))", gate_run.picked(p))

    def test_a_join_chain_reads_as_its_path(self):
        source = '#[test]\nfn t() { dir()\n    .join("docs")\n    .join("api"); }'
        self.assertEqual([r.module for r in plan({"tests/layout.rs": source}).readers], ["layout"])

    def test_another_page_or_a_comment_is_no_reader(self):
        sources = {"tests/a.rs": '#[test]\nfn t() { "docs/api/Sound.md"; }',
                   "tests/b.rs": '#[test]\nfn t() {} // "docs/api"\n/* "docs/api" */'}
        self.assertIn("no reader is found", plan(sources).fallback)

    def test_a_production_reader_runs_its_whole_crate(self):
        p = plan({"crates/a/src/load.rs": 'fn load() { "docs/api"; }\n#[cfg(test)]\nmod t {}'})
        self.assertEqual((p.crates, p.readers[0].module), (["a"], None))

    def test_the_tests_naming_a_production_reader_run_too(self):
        sources = {"crates/a/src/hooks.rs": 'fn docs() { "docs/api"; }',
                   "tests/layers.rs": "use a::hooks::docs;\n#[test]\nfn t() {}",
                   "tests/other.rs": "#[test]\nfn t() {}"}
        self.assertEqual([r.module for r in plan(sources).readers], [None, "layers"])

    def test_a_literal_in_a_cfg_test_block_runs_that_module_alone(self):
        p = plan({"crates/a/src/mcp/res.rs": 'fn f() {}\n#[cfg(test)]\nmod t {\n#[test]\nfn t() { "docs/api"; } }'})
        self.assertEqual((p.crates, p.readers[0].module), ([], "mcp::res"))

    def test_a_shared_helper_runs_everything(self):
        p = plan({"tests/common/mod.rs": 'pub fn page() { "docs/api"; }'})
        self.assertIn("a shared test helper", p.fallback)

    def test_a_module_placed_by_path_attribute_runs_its_whole_crate(self):
        p = plan({"crates/a/tests/suite/main.rs": '#[path = "x/written.rs"]\nmod w;',
                  "crates/a/tests/suite/x/written.rs": '#[test]\nfn t() { "docs/api"; }'})
        self.assertEqual(p.crates, ["a"])

    def test_a_readers_only_plan_runs_no_doctest_and_is_named(self):
        p = plan({"tests/drift.rs": '#[test]\nfn t() { "docs/api"; }'})
        names = [name for name, _ in gate_run.steps(p, RECIPES)]
        self.assertIn("test-dev1", names)
        self.assertNotIn("test-doc", names)
        self.assertNotIn("clippy", names)
        self.assertIn(f"reader: tests/drift.rs names {PAGE}, so the tests of drift::", gate_run.shown(p, RECIPES))


class Gpu(unittest.TestCase):
    """The root package's GPU tests run only when the change can reach them."""

    def skips(self, changed: str, **more: str) -> bool:
        sources = {"tests/main.rs": "mod gpu;", "tests/streaming/mod.rs": "#[test]\nfn t() {}",
                   "tests/gpu/draw.rs": "#[test]\nfn t() {}",
                   **{k.replace("__", "/") + ".rs": v for k, v in more.items()}}
        return gate_readers.skips_gpu([changed], sources)

    def test_a_test_module_of_its_own_skips_them(self):
        self.assertTrue(self.skips("tests/streaming/mod.rs"))

    def test_src_the_gpu_folder_and_the_binary_root_keep_them(self):
        for path in ("src/lib.rs", "tests/gpu/draw.rs", "tests/main.rs", "tests/shots/a.png"):
            self.assertFalse(self.skips(path), path)

    def test_a_module_a_gpu_test_uses_or_holds_keeps_them(self):
        self.assertFalse(self.skips("tests/streaming/mod.rs", tests__gpu__x="use crate::streaming::w;"))
        self.assertFalse(self.skips("tests/streaming/mod.rs", tests__gpu__x="use crate::{layout, streaming};"))
        self.assertFalse(self.skips("tests/streaming/mod.rs", tests__other="fn gpu_a() { crate::streaming::w(); }"))
        self.assertFalse(self.skips("tests/streaming/mod.rs", tests__gpu__x="use super::super::streaming::w;"))
        self.assertFalse(self.skips("tests/streaming/a.rs", tests__streaming__a="fn gpu_b() {}"))

    def test_the_plan_leaves_them_out(self):
        p = plan({"tests/streaming/mod.rs": "#[test]\nfn t() {}"}, "tests/streaming/mod.rs")
        self.assertIn("(package(=rusty) & not group(gpu*))", gate_run.picked(p))


if __name__ == "__main__":
    unittest.main()
