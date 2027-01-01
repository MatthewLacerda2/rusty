"""`gate_code`: a plan script whose code is what it was runs the quick gates; any other, everything."""

from __future__ import annotations

import subprocess
import tempfile
import unittest
from pathlib import Path

import gate_code
import gate_plan
import gate_run

from .fixtures import CI, MEMBERS, RECIPES, SOURCES

SCRIPT = ".github/scripts/gate_content.py"
RUST = "crates/time/src/clock.rs"
OLD = '''"""The module."""

#: A comment.
NAMES = ["a", "b"]
LIMIT = 3


class Held:
    """A class."""

    def of(self, x):
        """A function."""
        return x + LIMIT
'''


def edited(old: str, new: str) -> str:
    assert old in OLD
    return OLD.replace(old, new)


#: The same code.
WORDS = {
    "a comment": edited("#: A comment.", "#: Another path: `tests/other.rs`."),
    "a module's docstring": edited("The module.", "Another."),
    "a class's docstring": edited('"""A class."""', '"""Another."""'),
    "a function's docstring": edited("A function.", "Another."),
    "a docstring taken out": edited('        """A function."""\n', ""),
    "a reformatting": edited('NAMES = ["a", "b"]', "NAMES = [\n    'a',\n    'b',\n]"),
}
#: Not the same code.
CODE = {
    "a changed constant": edited("LIMIT = 3", "LIMIT = 4"),
    "a list entry": edited('"a", "b"', '"a", "b", "c"'),
    "a string that is no docstring": edited('NAMES = ["a", "b"]', 'NAMES = ["a", "b"]\n"""Loose."""'),
    "a string after the docstring": edited('"""A function."""', '"""A function."""\n        "more"'),
    "one that does not parse": edited("LIMIT = 3", "LIMIT = ("),
    "a null byte": OLD + "\0",
}


class Checkout(unittest.TestCase):
    """A repository whose base holds `OLD` as `SCRIPT`."""

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        for directory, name in MEMBERS.items():
            self.write(f"{directory}/Cargo.toml".lstrip("/"), f'[package]\nname = "{name}"\n')
        self.write(gate_plan.CI, CI)
        self.write(SCRIPT, OLD)
        self.git("init", "-q")
        self.commit()

    def commit(self):
        self.git("add", "-A")
        self.git("commit", "-qm", "base", "--allow-empty")

    def git(self, *args: str):
        subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *args],
                       cwd=self.root, check=True, capture_output=True)

    def write(self, path: str, text: str):
        (self.root / path).parent.mkdir(parents=True, exist_ok=True)
        (self.root / path).write_text(text)

    def plan(self, *paths: str) -> gate_plan.Plan:
        packages = [{"name": n, "manifest_path": str(self.root / d / "Cargo.toml")} for d, n in MEMBERS.items()]
        return gate_plan.of(list(paths), packages, root=self.root, against="HEAD")


class Planned(Checkout):
    def test_words_run_the_quick_gates_and_the_scripts_own_tests(self):
        for what, new in WORDS.items():
            with self.subTest(what):
                self.write(SCRIPT, new)
                p = self.plan(SCRIPT)
                self.assertIsNone(p.fallback)
                self.assertEqual([n for n, _ in gate_run.steps(p, RECIPES)], ["quick-gates", "scripts"])
                self.assertIn(SCRIPT, p.let_through)

    def test_code_runs_everything(self):
        for what, new in CODE.items():
            with self.subTest(what):
                self.write(SCRIPT, new)
                self.assertIn(SCRIPT, self.plan(SCRIPT).fallback)

    def test_a_new_script_and_a_deleted_one_run_everything(self):
        new = ".github/scripts/gate_new.py"
        self.write(new, "# Nothing but a comment.\n")
        self.assertIn(new, self.plan(new).fallback)
        (self.root / SCRIPT).unlink()
        self.assertIn(SCRIPT, self.plan(SCRIPT).fallback)

    def test_a_comment_beside_a_crates_edit_runs_what_that_edit_runs(self):
        self.write(SCRIPT, WORDS["a comment"])
        self.write(RUST, "pub fn tick() {}\n")
        both, alone = self.plan(SCRIPT, RUST), self.plan(RUST)
        self.assertIsNone(both.fallback)
        self.assertEqual([s for s in gate_run.steps(both, RECIPES) if s[0] != "scripts"], gate_run.steps(alone, RECIPES))


class OldSide(Checkout):
    def test_the_old_side_is_read_for_the_plans_own_scripts_alone(self):
        plans = [".github/scripts/ci_plan.py", ".github/scripts/fuzz_gate.py", SCRIPT]
        paths = [*plans, ".github/scripts/board.py"]
        for path in paths:
            self.write(path, OLD)
        self.commit()
        self.assertEqual(gate_code.changes(paths, "HEAD", self.root), set(plans))


class Scripts(unittest.TestCase):
    def test_the_plan_given_no_word_runs_everything(self):
        p = gate_plan.plan([SCRIPT], MEMBERS, CI, sources=SOURCES)
        self.assertIn("it decides what runs", p.fallback)


if __name__ == "__main__":
    unittest.main()
