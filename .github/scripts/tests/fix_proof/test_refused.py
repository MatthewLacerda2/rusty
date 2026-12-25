"""A fix with no test stays refused, and only a declaration is copied (#3121)."""

from __future__ import annotations

import unittest

from fixproof import tree
from tests.fix_proof.rust_repo import LIB, NOTHING, PROVES, proved

SRC = "crates/a/src/"
HELPER = "pub fn f() {}\n"
NEW = {SRC + "lib.rs": LIB + "mod util;\n", SRC + "util.rs": "#[cfg(test)]\nmod fixture;\n"}


class NoTest(unittest.TestCase):
    """A helper only tests build is no test, however its module fails to build."""

    def test_a_new_helper_under_a_new_file_is_refused(self):
        status, out = proved({}, {**NEW, SRC + "util/fixture.rs": HELPER})
        self.assertEqual(status, 1, out)
        self.assertIn("adds or changes no test", out)

    def test_an_inline_test_beside_that_helper_is_named(self):
        util = NEW[SRC + "util.rs"] + f"#[cfg(test)]\nmod tests {{\n{PROVES}}}\n"
        status, out = proved({}, {**NEW, SRC + "util.rs": util, SRC + "util/fixture.rs": HELPER})
        self.assertEqual(status, 1, out)
        self.assertIn("tests changed inside crates/a/src/util.rs", out)

    def test_a_test_below_a_new_module_still_proves_it(self):
        status, out = proved({}, {**NEW, SRC + "util/fixture.rs": "mod cases;\n",
                                  SRC + "util/fixture/cases.rs": PROVES})
        self.assertEqual(status, 0, out)
        self.assertIn("not built without the fix", out)

    def test_a_helper_that_does_not_compile_is_no_proof(self):
        head = {SRC + "lib.rs": LIB + "#[cfg(test)]\nmod cases;\n#[cfg(test)]\nmod help;\n",
                SRC + "cases.rs": NOTHING, SRC + "help.rs": "fn h() {\n    fixed_only();\n}\n"}
        status, out = proved({}, head)
        self.assertEqual(status, 1, out)
        self.assertNotIn("proved: a test fails", out)

    def test_a_test_that_does_not_compile_proves_it(self):
        head = {SRC + "lib.rs": LIB + "#[cfg(test)]\nmod cases;\n",
                SRC + "cases.rs": "#[test]\nfn t() {\n    fixed_only();\n}\n"}
        status, out = proved({}, head)
        self.assertEqual(status, 0, out)


class Declaration(unittest.TestCase):
    """What is copied onto the merge base."""

    def found(self, text: str) -> list[str] | None:
        return tree.declaration(text, "s/atlas/fixture.rs", "s/atlas/mod.rs")

    def test_comments_above_a_mod_are_left_behind(self):
        for comment in ("//! Docs.", '// see path "x.rs"', "/// The cases."):
            text = f"{comment}\n#[cfg(test)]\n// why\nmod fixture;\n"
            self.assertEqual(self.found(text), ["#[cfg(test)]", "mod fixture;"], comment)

    def test_a_path_that_only_ends_like_the_name_is_another_module(self):
        other = '#[path = "gpu_fixture.rs"]\nmod gpu_fixture;\n'
        self.assertEqual(self.found(other + "#[cfg(test)]\nmod fixture;\n"), ["#[cfg(test)]", "mod fixture;"])
        self.assertIsNone(self.found(other))


if __name__ == "__main__":
    unittest.main()
