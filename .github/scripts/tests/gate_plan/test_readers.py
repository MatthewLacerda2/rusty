"""The tests a code-read Markdown change runs: the sources that name it (#3005)."""

from __future__ import annotations

import unittest

import gate_plan
import gate_run

from .fixtures import CI, RECIPES

MEMBERS = {"": "rusty", "crates/a": "a", "crates/dev": "rusty-dev"}
PAGE = "docs/api/Time.md"


def plan(sources: dict[str, str], *paths: str) -> gate_plan.Plan:
    return gate_plan.plan(list(paths or [PAGE]), MEMBERS, CI, sources={"tests/main.rs": "", **sources})


class Found(unittest.TestCase):
    def test_a_test_naming_the_folder_or_the_page_runs_its_module(self):
        for literal in ('"docs/api"', '"docs/api/"', '"docs/api/{name}"', f'"{PAGE}"'):
            with self.subTest(literal=literal):
                p = plan({"tests/drift/mod.rs": f"#[test]\nfn t() {{ {literal}; }}"})
                self.assertEqual([(r.crate, r.module) for r in p.readers], [("rusty", "drift")])
                self.assertIn("(package(=rusty) & test(/^drift(::|$)/))", gate_run.picked(p))

    def test_a_join_chain_reads_as_its_path(self):
        source = '#[test]\nfn t() { dir()\n    .join("docs")\n    .join("api"); }'
        self.assertEqual([r.module for r in plan({"tests/layout.rs": source}).readers], ["layout"])

    def test_another_page_or_a_comment_is_no_reader(self):
        sources = {"tests/a.rs": '#[test]\nfn t() { "docs/api/Sound.md"; }',
                   "tests/b.rs": '#[test]\nfn t() {} // "docs/api"\n/* "docs/api" */'}
        self.assertIn("no reader is found", plan(sources).fallback)

    def test_a_production_reader_runs_its_whole_crate(self):
        p = plan({"crates/a/src/load.rs": 'fn load() { "docs/api"; }\n#[cfg(test)]\nmod t {}'})
        self.assertEqual((p.crates, p.readers), (["a"], []))

    def test_a_production_reader_of_a_large_crate_runs_as_a_change_to_it(self):
        p = plan({"crates/dev/src/mcp/load.rs": 'pub fn guide() { "docs/api"; }\n#[cfg(test)]\nmod t {}',
                  "crates/dev/src/far/x.rs": "#[cfg(test)]\nmod t {}"})
        self.assertEqual((p.crates, p.modules), ([], {"rusty-dev": ["mcp"]}))

    def test_the_tests_naming_a_production_reader_run_too(self):
        sources = {"crates/a/src/hooks.rs": 'fn docs() { "docs/api"; }',
                   "tests/layers.rs": "use a::hooks::docs;\n#[test]\nfn t() {}",
                   "tests/other.rs": "#[test]\nfn t() {}"}
        self.assertEqual([r.module for r in plan(sources).readers], ["layers"])

    def test_a_literal_in_a_cfg_test_block_runs_that_module_alone(self):
        p = plan({"crates/a/src/mcp/res.rs": 'fn f() {}\n#[cfg(test)]\nmod t {\n#[test]\nfn t() { "docs/api"; } }'})
        self.assertEqual((p.crates, p.readers[0].module), ([], "mcp::res"))

    def test_a_shared_helper_runs_everything(self):
        p = plan({"tests/common/mod.rs": 'pub fn page() { "docs/api"; }'})
        self.assertIn("a shared test helper", p.fallback)

    def test_a_module_placed_by_path_attribute_is_named_by_who_declares_it(self):
        test = '#[test]\nfn t() { "docs/api"; }'
        for declarer, module in (("lib.rs", "w"), ("b/mod.rs", "b::w"), ("b.rs", "b::w")):
            folder = "crates/a/src/" + ("b/" if "/" in declarer else "")
            with self.subTest(declarer=declarer):
                p = plan({f"crates/a/src/{declarer}": '#[cfg(test)]\n#[path = "w_tests.rs"]\nmod w;',
                          f"{folder}w_tests.rs": test})
                self.assertEqual((p.crates, [r.module for r in p.readers]), ([], [module]))

    def test_a_module_two_files_place_or_a_binary_does_runs_its_whole_crate(self):
        test, place = '#[test]\nfn t() { "docs/api"; }', '#[path = "w_tests.rs"]\nmod w;'
        for declarers in (("a.rs", "b.rs"), ("main.rs",)):
            with self.subTest(declarers=declarers):
                p = plan({"crates/a/src/w_tests.rs": test, **{f"crates/a/src/{d}": place for d in declarers}})
                self.assertEqual(p.crates, ["a"])

    def test_a_readers_only_plan_runs_no_doctest_and_is_named(self):
        p = plan({"tests/drift.rs": '#[test]\nfn t() { "docs/api"; }'})
        names = [name for name, _ in gate_run.steps(p, RECIPES)]
        self.assertIn("test-dev1", names)
        self.assertNotIn("test-doc", names)
        self.assertNotIn("clippy", names)
        self.assertIn(f"{PAGE} runs rusty::drift", gate_run.shown(p, RECIPES))


if __name__ == "__main__":
    unittest.main()
