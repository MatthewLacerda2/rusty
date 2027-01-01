"""`gate_config`: a line added to nextest's printed list runs nothing; any other change to it, everything."""

# reads: .config/nextest.toml
from __future__ import annotations

import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import ci_plan
import fuzz_gate
import gate_config
import gate_plan
import gate_run
from bench import gpu_plan

from .fixtures import CI, MEMBERS, RECIPES, SOURCES

OLD = (gate_plan.ROOT / gate_config.NEXTEST).read_text()
END = '\n"""\nsuccess-output = "final"'
LINE = "\n| test(/(^|::)new::gpu_tolerance$/)"
ADDED = OLD.replace(END, LINE + END)
RUST = "crates/time/src/clock.rs"


def plan(new: str | None, *paths: str, old: str | None = OLD) -> gate_plan.Plan:
    return gate_plan.plan([gate_config.NEXTEST, *paths], MEMBERS, CI, sources=SOURCES,
                          printed_only=gate_config.printed_only(old, new))


class Printed(unittest.TestCase):
    def test_a_line_added_to_the_printed_list_plans_what_the_rest_plans(self):
        self.assertNotEqual(ADDED, OLD)
        p = plan(ADDED, RUST)
        rest = gate_plan.plan([RUST], MEMBERS, CI, sources=SOURCES)
        self.assertEqual(gate_run.steps(p, RECIPES), gate_run.steps(rest, RECIPES))
        self.assertEqual([n for n, _ in gate_run.steps(plan(ADDED), RECIPES)], ["quick-gates", "scripts"])
        for said in (gate_run.summary(p, "abc"), gate_run.shown(p, RECIPES)):
            self.assertIn(gate_config.NEXTEST, said)

    def test_any_other_change_runs_everything(self):
        retries = "\n[[profile.default.overrides]]\nfilter = 'test(a)'\nretries = 2\n"
        printed = "\n[[profile.default.overrides]]\nfilter = 'test(a)'\nsuccess-output = 'final'\n"
        gpu = "test(/(^|::)gpu_[^:]*$/)'\ntest-group = \"gpu\""
        for name, new in {
            "a timeout beside the line": ADDED.replace('period = "60s"', 'period = "90s"'),
            "a new override with retries": OLD + retries,
            "a new printing override": OLD + printed,
            "another override's filter": OLD.replace(gpu, gpu.replace("gpu_", "gpx_")),
            "another key on the printing one": ADDED.replace('success-output = "final"', 'success-output = "final"\nretries = 1'),
            "what it prints": OLD.replace('success-output = "final"', 'success-output = "never"'),
            "no filter": OLD[:OLD.index('filter = """')] + OLD[OLD.index('success-output = "final"'):],
            "not TOML": ADDED + "[",
            "not a config's shape": "profile = 3\n",
            "gone": None,
        }.items():
            with self.subTest(name):
                self.assertNotEqual(new, OLD)
                self.assertIn("nextest's config", plan(new, RUST).fallback)
        self.assertIsNotNone(plan(ADDED, old=None).fallback)

    def test_a_moved_override_is_a_change(self):
        a = "[[profile.default.overrides]]\nfilter = 'a'\nsuccess-output = 'final'\n"
        b = "[[profile.default.overrides]]\nfilter = 'b'\ntest-group = 'gpu'\n"
        self.assertFalse(gate_config.printed_only(a + b, b + a))

    def test_another_file_of_config_runs_everything(self):
        p = gate_plan.plan([".config/other.toml"], MEMBERS, CI, sources=SOURCES, printed_only=True)
        self.assertIsNotNone(p.fallback)


class Checkout(unittest.TestCase):
    def test_both_sides_are_read_from_the_checkout_and_its_base(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)

            def git(*args: str) -> str:
                who = ["-c", "user.name=t", "-c", "user.email=t@t"]
                return subprocess.run(["git", *who, *args], cwd=root, check=True, capture_output=True, text=True).stdout.strip()

            def asked(base: str) -> bool:
                return gate_config.printed_change([gate_config.NEXTEST], base, root=root)

            git("init", "-q")
            git("commit", "-qm", "bare", "--allow-empty")
            bare = git("rev-parse", "HEAD")
            (root / ".config").mkdir()
            (root / gate_config.NEXTEST).write_text(OLD)
            git("add", "-A")
            git("commit", "-qm", "config")
            base = git("rev-parse", "HEAD")
            (root / gate_config.NEXTEST).write_text(ADDED)
            self.assertTrue(asked(base))
            self.assertFalse(asked(bare), "a new file")
            self.assertFalse(asked("0" * 40), "a base that is missing")
            self.assertFalse(gate_config.printed_change([RUST], base, root=root))
            (root / gate_config.NEXTEST).unlink()
            self.assertFalse(asked(base), "a renamed or removed file")

class Callers(unittest.TestCase):
    """The coder, CI and the desktop each ask what the config's change moves."""

    def test_each_caller_hands_the_answer_to_the_plan(self):
        paths = [gate_config.NEXTEST]
        with mock.patch.object(gate_config, "printed_change", return_value=True), \
                mock.patch.object(gate_plan, "metadata", return_value=[]), \
                mock.patch.object(fuzz_gate, "changed_paths", return_value=paths):
            coder = gate_plan.here()
            ci = ci_plan.decide(paths, "base")
            desktop = gpu_plan.plan(gate_plan.ROOT, "main", lambda argv: "\0".join(paths))
        self.assertEqual((coder.fallback, desktop.fallback), (None, None))
        self.assertEqual(ci["engine"], "false")
        self.assertIn(gate_config.NEXTEST, ci["report"])


if __name__ == "__main__":
    unittest.main()
