"""The Rust side without cargo: the declaration a new test file needs, and how a
nextest run's output and exit status read."""

from __future__ import annotations

import tempfile
import unittest
from pathlib import Path

from fixproof import runs, tree

PASS = "        PASS [   0.004s] rusty-ai perception::budget_tests::adds\n"
#: nextest 0.9.1xx numbers each line; an older one does not.
FAIL = "        FAIL [   0.004s] (1/2) rusty-ai perception::budget_tests::caps\n"


def runner(*answers: tuple[int, str]):
    queue = list(answers)
    return lambda cmd, cwd: queue.pop(0)


class Declaration(unittest.TestCase):
    def test_the_mod_line_and_its_attributes(self):
        text = "mod budget;\n\n#[cfg(test)]\nmod budget_tests;\n"
        self.assertEqual(tree.declaration(text, "crates/ai/src/perception/budget_tests.rs", "crates/ai/src/perception/mod.rs"),
                         ["#[cfg(test)]", "mod budget_tests;"])

    def test_a_path_attribute_and_a_tests_folder(self):
        text = '#[cfg(test)]\n#[path = "load_tests.rs"]\nmod tests;\n'
        self.assertEqual(len(tree.declaration(text, "crates/s/src/load_tests.rs", "crates/s/src/lib.rs")), 3)
        self.assertEqual(tree.declaration("#[cfg(test)]\nmod tests;\n", "crates/s/src/a/tests/mod.rs", "crates/s/src/a/mod.rs")[-1], "mod tests;")
        self.assertIsNone(tree.declaration("mod other;\n", "crates/s/src/load_tests.rs", "crates/s/src/mod.rs"))
        self.assertIsNone(tree.declaration("mod features;\n", "x/tests/features.rs", "x/mod.rs"))


def files_at_head(files: dict[str, str]):
    """`git show <head>:<path>` answered from `files`, as the merge base's tree reads it."""
    def git(args, cwd):
        path = args[1].split(":", 1)[1]
        return (0, files[path]) if path in files else (128, "")
    return git


class Declare(unittest.TestCase):
    """`declare` copies a test file's `mod` line onto the declaring file of the merge base,
    and only where Rust resolves that line to the test file's path."""

    def laid(self, base: dict[str, str], head: dict[str, str], path: str, sources: list[str]):
        with tempfile.TemporaryDirectory() as d:
            tree_dir = Path(d)
            for at, text in base.items():
                (tree_dir / at).parent.mkdir(parents=True, exist_ok=True)
                (tree_dir / at).write_text(text)
            how = tree.declare(files_at_head(head), tree_dir, "head", path, sources)
            return how, {at: (tree_dir / at).read_text() for at in base}

    def test_a_features_module_and_its_tests_module_do_not_copy_into_each_other(self):
        # `x/mod.rs` declares `x/features.rs`; `x/tests/mod.rs` declares `x/tests/features.rs`.
        # Only the second declaration reaches the test file, so only it is copied.
        head = {"x/mod.rs": "mod features;\n", "x/tests/mod.rs": "mod features;\n"}
        base = {"x/mod.rs": "pub fn a() {}\n", "x/tests/mod.rs": "\n"}
        how, after = self.laid(base, head, "x/tests/features.rs",
                               ["x/features.rs", "x/mod.rs", "x/tests/mod.rs"])
        self.assertEqual(how, "declared")
        self.assertEqual(after["x/mod.rs"], "pub fn a() {}\n")
        self.assertIn("mod features;", after["x/tests/mod.rs"])

    def test_a_test_module_beside_its_source_is_copied(self):
        how, after = self.laid({"x/mod.rs": "pub mod budget;\n"}, {"x/mod.rs": "#[cfg(test)]\nmod budget_tests;\n"},
                               "x/budget_tests.rs", ["x/mod.rs"])
        self.assertEqual(how, "declared")
        self.assertIn("mod budget_tests;", after["x/mod.rs"])

    def test_a_tests_module_of_a_non_mod_file_is_copied_into_that_file(self):
        how, after = self.laid({"x/foo.rs": "pub fn f() {}\n"}, {"x/foo.rs": "#[cfg(test)]\nmod tests;\n"},
                               "x/foo/tests.rs", ["x/foo.rs"])
        self.assertEqual(how, "declared")
        self.assertIn("mod tests;", after["x/foo.rs"])

    def test_a_tests_module_of_a_mod_file_resolves_to_its_folder(self):
        how, after = self.laid({"x/mod.rs": "\n", "x/tests/mod.rs": "\n"},
                               {"x/mod.rs": "#[cfg(test)]\nmod tests;\n"}, "x/tests/mod.rs", ["x/mod.rs"])
        self.assertEqual(how, "declared")
        self.assertIn("mod tests;", after["x/mod.rs"])

    def test_a_path_attribute_is_matched_by_its_file(self):
        head = {"x/mod.rs": '#[cfg(test)]\n#[path = "foo_tests.rs"]\nmod tests;\n'}
        how, after = self.laid({"x/mod.rs": "\n"}, head, "x/foo_tests.rs", ["x/mod.rs"])
        self.assertEqual(how, "declared")
        self.assertIn('#[path = "foo_tests.rs"]', after["x/mod.rs"])


class Workspace(unittest.TestCase):
    def test_a_test_file_builds_in_the_nearest_manifest_declaring_a_workspace(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            for at, text in {"": "[workspace]\n", "crates/ai": "[package]\nversion.workspace = true\n",
                             "tools/lint": "[package]\n\n[workspace]\n"}.items():
                (root / at).mkdir(parents=True, exist_ok=True)
                (root / at / "Cargo.toml").write_text(text)
            self.assertEqual(runs.workspace_of(root, "crates/ai/src/budget_tests.rs"), "")
            self.assertEqual(runs.workspace_of(root, "tests/scene/load.rs"), "")
            self.assertEqual(runs.workspace_of(root, "tools/lint/src/size/listing_tests.rs"), "tools/lint")


class RustRun(unittest.TestCase):
    FILES = ["crates/ai/src/perception/budget_tests.rs"]

    def test_a_failing_test_is_read_by_name(self):
        o = runs.rust(runner((0, ""), (100, PASS + FAIL)), Path("."), ["adds", "caps"], self.FILES)
        self.assertEqual((o.failed, o.passed, o.error), (["perception::budget_tests::caps"],
                                                         ["perception::budget_tests::adds"], ""))

    def test_a_compile_error_in_a_test_file_is_unbuilt_and_elsewhere_is_no_verdict(self):
        err = "error[E0425]: cannot find function\n  --> crates/ai/src/perception/budget_tests.rs:4:5\n"
        self.assertTrue(runs.rust(runner((101, err)), Path("."), ["adds"], self.FILES).unbuilt)
        other = err.replace("budget_tests.rs", "budget.rs")
        self.assertTrue(runs.rust(runner((101, other)), Path("."), ["adds"], self.FILES).error)

    def test_no_test_matched_is_no_verdict(self):
        self.assertTrue(runs.rust(runner((0, ""), (4, "")), Path("."), ["adds"], self.FILES).error)

    def test_a_standalone_crate_builds_and_runs_where_it_lives(self):
        calls = []
        answers = [(101, "error[E0425]: x\n  --> src/size/listing_tests.rs:4:5\n")]

        def run(cmd, cwd):
            calls.append((cmd, cwd))
            return answers.pop(0)

        o = runs.rust(run, Path("t"), ["lists"], ["tools/lint/src/size/listing_tests.rs"], "tools/lint")
        self.assertEqual(calls[0], (["cargo", "nextest", "run", "--locked", "--no-run"], Path("t/tools/lint")))
        self.assertEqual(o.unbuilt, ["tools/lint/src/size/listing_tests.rs: does not compile without the fix"])

    def test_the_filter_anchors_each_name(self):
        self.assertEqual(runs.rust_filter(["a_b"]), "test(/(^|::)a_b$/)")


if __name__ == "__main__":
    unittest.main()
