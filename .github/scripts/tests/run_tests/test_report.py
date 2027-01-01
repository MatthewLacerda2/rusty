"""The runner never reads fewer tests, or a file the plan does not know of, as green."""

from __future__ import annotations

import queue
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import gate_scripts
import run_tests

TESTS = {"t/test_a.py": "# reads: Cargo.toml\n"}


def ran(module: str = "tests.test_a", **fields: object) -> dict:
    return {"module": module, "ran": 2, "ok": True, "said": "", "seconds": 1, "read": []} | fields


def report(*results: dict) -> tuple[str, bool]:
    lines, green = run_tests.report(list(results), TESTS)
    return "\n".join(lines), green


class Report(unittest.TestCase):
    def test_every_module_green_is_green(self):
        said, green = report({"module": "tests.test_a", "expected": True}, ran(read=["Cargo.toml", "Makefile"]))
        self.assertTrue(green)
        self.assertIn("2 tests of 1 modules, all green", said)

    def test_a_failure_is_shown_whole(self):
        said, green = report(ran(ok=False, said="FAIL: it broke\n"))
        self.assertFalse(green)
        self.assertIn("FAIL: it broke", said)

    def test_a_module_that_never_ran_and_no_test_at_all_are_red(self):
        said, green = report(ran(), {"module": "tests.test_b", "expected": True})
        self.assertFalse(green)
        self.assertIn("tests.test_b: never ran", said)
        self.assertFalse(report()[1])

    def test_a_file_the_plan_does_not_place_is_red_and_says_what_to_write(self):
        said, green = report(ran(read=["crates/a/src/lib.rs"]))
        self.assertFalse(green)
        self.assertIn("tests.test_a opens crates/a/src/lib.rs", said)
        self.assertIn("# reads: <path>", said)


class Workers(unittest.TestCase):
    """Real workers over a throwaway suite."""

    def drive(self, text: str) -> list[dict]:
        with tempfile.TemporaryDirectory() as root:
            suite = Path(root, "suite")
            (suite / "tests").mkdir(parents=True)
            (suite / "tests/__init__.py").write_text("")
            (suite / "tests/test_it.py").write_text(text)
            todo: queue.SimpleQueue = queue.SimpleQueue()
            todo.put(["tests.test_it"])
            results: list[dict] = []
            run_tests.drive(str(suite), todo, results)
            return results

    def test_a_worker_says_what_ran_and_what_it_opened(self):
        [got] = self.drive("import unittest, pathlib\nclass T(unittest.TestCase):\n    def test_x(self):\n        print('noise')\n"
                           f"        pathlib.Path({str(gate_scripts.ROOT / 'rustfmt.toml')!r}).read_text()\n")
        self.assertEqual((got["ran"], got["ok"]), (1, True))
        self.assertIn("rustfmt.toml", got["read"])

    def test_a_dead_worker_and_an_import_error_are_failures(self):
        [dead] = self.drive("import os\nos._exit(0)\n")
        self.assertFalse(dead["ok"])
        self.assertIn("died", dead["said"])
        self.assertFalse(self.drive("import no_such_module\n")[0]["ok"])


class Dealt(unittest.TestCase):
    def test_every_module_is_in_one_lot_and_the_plans_share_theirs(self):
        names = run_tests.modules(gate_scripts.SUITES[0])
        lots = run_tests.lots(names)
        self.assertEqual(sorted(n for lot in lots for n in lot), sorted(names))
        self.assertTrue(all(n.startswith(run_tests.TOGETHER[0]) for n in lots[0]) and len(lots[0]) > 5)
        self.assertEqual(run_tests.repo_path(run_tests.ROOT / "Makefile"), "Makefile")
        self.assertIsNone(run_tests.repo_path(run_tests.ROOT / "target/x"))
        self.assertIsNone(run_tests.repo_path(run_tests.ROOT / ".git"))
        self.assertIsNone(run_tests.repo_path("/tmp/x"))

    def test_a_suite_with_no_test_is_red_beside_green_ones(self):
        empty = gate_scripts.SUITES[1]
        with mock.patch.object(run_tests, "modules", lambda suite: [] if suite == empty else ["tests.test_a"]), \
                mock.patch.object(run_tests, "drive", lambda suite, todo, results: results.append(ran())):
            said, green = run_tests.report(run_tests.run([]), TESTS)
        self.assertFalse(green)
        self.assertIn(f"{empty}: no test found", "\n".join(said))


if __name__ == "__main__":
    sys.exit(unittest.main())
