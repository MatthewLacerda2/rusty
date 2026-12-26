"""A file is a test file when only a test build reaches it, whatever its name (#3121)."""

from __future__ import annotations

import unittest

from fixproof import declared
from tests.fix_proof.rust_repo import BUGGY, FIXED, LIB, NOTHING, PROVES, proved

SRC = "crates/a/src/"
GATED = "#[cfg(test)]\nmod gpu;\n"


def inline(body: str, calc: str) -> str:
    return f"{calc}\n#[cfg(test)]\nmod tests {{\n    use super::*;\n{body}}}\n"


class AnyName(unittest.TestCase):
    """`gpu/highlight.rs`, a module of a `#[cfg(test)] mod gpu;`."""

    def head(self, test: str) -> dict[str, str]:
        return {SRC + "lib.rs": LIB + GATED, SRC + "gpu/mod.rs": "mod highlight;\n",
                SRC + "gpu/highlight.rs": test}

    def test_a_new_one_that_fails_without_the_fix_proves_it(self):
        status, out = proved({}, self.head(PROVES))
        self.assertEqual(status, 0, out)
        self.assertIn("fails on the merge base: highlight::adds", out)

    def test_a_new_one_that_passes_without_the_fix_is_refused(self):
        status, out = proved({}, self.head(NOTHING))
        self.assertEqual(status, 1, out)
        self.assertIn("passes: highlight::adds", out)

    def test_a_changed_one_under_an_unchanged_declaration(self):
        for test, want in ((PROVES, 0), (NOTHING + "// changed\n", 1)):
            status, out = proved(self.head(NOTHING), {SRC + "gpu/highlight.rs": test})
            self.assertEqual(status, want, out)

    def test_a_file_the_library_builds_too_is_not_laid(self):
        for gate in ("", '#[cfg(any(test, feature = "dev"))]\n', "#[cfg(not(test))]\n"):
            status, out = proved({}, {SRC + "lib.rs": f"{LIB}{gate}mod extra;\n", SRC + "extra.rs": PROVES})
            self.assertEqual(status, 1, out)
            self.assertIn("tests changed inside crates/a/src/extra.rs", out)


class Inline(unittest.TestCase):
    """A test module inside the source file the fix changes."""

    BASE = {SRC + "calc.rs": inline(NOTHING, BUGGY)}

    def test_a_changed_inline_module_is_refused_naming_the_file(self):
        status, out = proved(self.BASE, {SRC + "calc.rs": inline(PROVES, FIXED)})
        self.assertEqual(status, 1, out)
        self.assertIn("tests changed inside crates/a/src/calc.rs cannot run without the fix", out)
        self.assertNotIn("adds or changes no test", out)

    def test_moved_to_a_file_of_its_own_as_the_message_says_it_proves(self):
        moved = f'{FIXED}\n#[cfg(test)]\n#[path = "calc_adds.rs"]\nmod calc_adds;\n'
        status, out = proved(self.BASE, {SRC + "calc.rs": moved, SRC + "calc_adds.rs": PROVES})
        self.assertEqual(status, 0, out)
        self.assertIn("fails on the merge base: calc_adds::adds", out)

    def test_a_fix_beside_an_untouched_inline_module_names_no_file(self):
        status, out = proved(self.BASE, {SRC + "calc.rs": inline(NOTHING, FIXED)})
        self.assertEqual(status, 1, out)
        self.assertNotIn("tests changed inside", out)


class TestOnly(unittest.TestCase):
    def only(self, files: dict[str, str], path: str, pathed: dict[str, list[str]] | None = None) -> bool:
        return declared.test_only(files.get, path, pathed or {})

    def test_every_file_below_a_gated_module_is_one(self):
        files = {"s/lib.rs": "mod lod;\n", "s/lod.rs": '#[cfg(all(test, feature = "dev"))]\nmod fade;\n',
                 "s/lod/fade.rs": "mod ring;\n", "s/lod/fade/ring.rs": ""}
        self.assertTrue(self.only(files, "s/lod/fade/ring.rs"))
        self.assertFalse(self.only(files, "s/lod.rs"))

    def test_a_path_attribute_reaches_across_folders_and_an_inner_cfg_counts(self):
        files = {"s/p/mod.rs": '#[cfg(test)]\n#[path = "../cases.rs"]\nmod cases;\n', "s/cases.rs": "",
                 "s/own.rs": "#![cfg(test)]\n"}
        self.assertTrue(self.only(files, "s/cases.rs", {"cases.rs": ["s/p/mod.rs"]}))
        self.assertTrue(self.only(files, "s/own.rs"))

    def test_one_ungated_declaration_is_enough_to_build_it(self):
        files = {"s/lib.rs": "mod a;\n#[cfg(test)]\nmod b;\n", "s/b.rs": '#[path = "a.rs"]\nmod again;\n', "s/a.rs": ""}
        self.assertFalse(self.only(files, "s/a.rs", {"a.rs": ["s/b.rs"]}))


if __name__ == "__main__":
    unittest.main()
