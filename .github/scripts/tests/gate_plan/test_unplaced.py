"""What no plan places, for a coder, CI and the desktop alike."""

from __future__ import annotations

import re
import unittest

import gate_plan
import gate_readers

from .test_workspace import SOURCES, plan


class Unplaced(unittest.TestCase):
    def test_a_path_no_rule_names_runs_everything(self):
        for path in ("Cargo.lock", "crates/editor/Cargo.toml", "engine/fonts/a.ttf", "games/notes.txt",
                     ".github/workflows/ci.yml", "tests/fixtures/a.gltf", "surprise.bin"):
            with self.subTest(path=path):
                self.assertIsNotNone(plan(path).fallback)

    def test_a_tooling_file_a_rust_test_reads_runs_every_test(self):
        read = re.compile(r'["/](\.github/|fuzz/|tools/|\.claude/|\.githooks/|rustfmt\.toml|clippy\.toml)[^"\s]*')
        found = {m[0][1:] for text in SOURCES.values() for _, literal in gate_readers.literals(gate_readers.code(text))
                 for m in read.finditer(literal) if (gate_plan.ROOT / m[0][1:]).exists()}
        self.assertIn(".github/scripts/taa-quality.py", found)
        for path in found:
            path = f"{path}/x" if (gate_plan.ROOT / path).is_dir() else path
            with self.subTest(path=path):
                self.assertIsNotNone(plan(path).fallback)

    def test_the_plans_own_code_runs_every_test(self):
        for name in ("ci_plan.py", "gate_modules.py", "gate_names.py", "gate_plan.py", "gate_run.py", "fuzz_gate.py"):
            self.assertIn("decides what runs", plan(f".github/scripts/{name}").fallback)

    def test_the_union_of_two_diffs_runs_both(self):
        a, b = "crates/render/src/ibl/realtime/refresh.rs", "crates/navigation/src/astar.rs"
        both, one, other = plan(a, b), plan(a), plan(b)
        self.assertEqual(set(both.crates), {*one.crates, *other.crates})
        self.assertEqual({r.module for r in both.readers}, {r.module for r in one.readers + other.readers})


if __name__ == "__main__":
    unittest.main()
