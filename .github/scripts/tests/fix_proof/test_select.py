"""Which files are tests, and which tests a diff touches."""

from __future__ import annotations

import unittest

from fixproof import select

RUST = """use super::*;

fn helper() -> u32 {
    1
}

#[test]
fn adds() {
    assert_eq!(helper(), 1);
}

/// Doc.
#[test]
#[ignore = "slow"]
fn subtracts() {
    let s = "{";
    assert_eq!(s, "{");
}
"""


class Kind(unittest.TestCase):
    def test_test_files_are_told_apart_from_source(self):
        cases = {
            "crates/ai/src/perception/budget_tests.rs": "rust", "crates/x/src/a/tests.rs": "rust",
            "crates/x/src/a/tests/b.rs": "rust", "tests/scene/load.rs": "rust",
            ".github/scripts/tests/queue/test_x.py": "python", "tools/launcher/tests/test_y.py": "python",
            "tests/fixtures/project/scenarios/smoke.lua": "lua",
            "crates/x/src/a.rs": None, ".github/scripts/ready_gate.py": None, "engine/scripts/a.lua": None,
            "tests/README.md": None,
        }
        for path, want in cases.items():
            self.assertEqual(select.kind(path), want, path)


class Touched(unittest.TestCase):
    def test_added_ranges_and_a_pure_removal(self):
        diff = "@@ -1,0 +2,2 @@\n+a\n+b\n@@ -9 +10 @@\n-c\n+d\n@@ -20,3 +21,0 @@\n-e\n"
        self.assertEqual(select.touched(diff), {2, 3, 10, 21, 22})


class RustTests(unittest.TestCase):
    def test_a_line_inside_a_test_picks_that_test(self):
        self.assertEqual(select.rust_tests(RUST, {9}), ["adds"])

    def test_an_attribute_line_belongs_to_its_test_and_a_brace_in_a_string_does_not_end_it(self):
        self.assertEqual(select.rust_tests(RUST, {15}), ["subtracts"])
        self.assertEqual(select.rust_tests(RUST, {18}), ["subtracts"])

    def test_a_helper_or_a_new_file_stands_for_every_test(self):
        self.assertEqual(select.rust_tests(RUST, {4}), ["adds", "subtracts"])
        self.assertEqual(select.rust_tests(RUST, None), ["adds", "subtracts"])


class PythonTests(unittest.TestCase):
    PATH = ".github/scripts/tests/queue/test_x.py"
    TEXT = "import unittest\n\n\nclass A(unittest.TestCase):\n    def test_one(self):\n        pass\n\n" \
           "    def test_two(self):\n        pass\n"

    def test_the_touched_method_by_its_unittest_id(self):
        self.assertEqual(select.python_tests(self.PATH, self.TEXT, {9}), ["tests.queue.test_x.A.test_two"])
        self.assertEqual(select.python_module(self.PATH), (".github/scripts", "tests.queue.test_x"))

    def test_an_import_change_stands_for_every_test_and_a_syntax_error_for_its_module(self):
        self.assertEqual(len(select.python_tests(self.PATH, self.TEXT, {1})), 2)
        self.assertEqual(select.python_tests(self.PATH, "def (:", None), ["tests.queue.test_x"])


class LuaTests(unittest.TestCase):
    def test_the_rust_tests_naming_the_scenario(self):
        sources = {"tests/a.rs": '#[test]\nfn plays() {\n    run("scenarios/smoke.lua");\n}\n'
                                 '#[test]\nfn other() {\n    run("x.lua");\n}\n'}
        self.assertEqual(select.lua_tests("tests/fixtures/project/scenarios/smoke.lua", sources), ["plays"])


if __name__ == "__main__":
    unittest.main()
