"""What the session's warm-up builds is what the gates build (warm_target.py)."""

from __future__ import annotations

import shlex
import unittest

import gate_mirror
import warm_target

MAKEFILE = (warm_target.ROOT / "Makefile").read_text()

FIXTURE = """\
TEST := cargo nextest run --locked
QUICK_GATES := size
HEAVY_GATES := clippy test fuzz-check
GATES := $(QUICK_GATES) $(HEAVY_GATES)

clippy: ## [gate] clippy
\t@python3 stamp.py begin clippy
\tcargo clippy --all-targets -- -D warnings
\tcargo clippy --all-targets --features extra -- -D warnings
\tcargo clippy --manifest-path tools/lint/Cargo.toml --all-targets --locked -- -D warnings

test: ## [gate] test
\t$(TEST) -E 'not group(gpu*)'

fuzz-check: ## [gate] fuzz
\t@python3 stamp.py begin fuzz-check
\tpython3 .github/scripts/fuzz_gate.py check $(FUZZ_CHECK)
"""


class Builds(unittest.TestCase):
    def test_every_workspace_clippy_line_both_test_builds_and_the_fuzz_build_in_gate_order(self):
        self.assertEqual([shlex.join(c) for c in warm_target.builds(FIXTURE)], [
            "cargo clippy --all-targets -- -D warnings",
            "cargo clippy --all-targets --features extra -- -D warnings",
            "cargo nextest run --locked --no-run",
            "cargo nextest run --locked --features dev --no-run",
            "python3 .github/scripts/fuzz_gate.py check",
        ])

    def test_the_real_clippy_lines_are_warmed_word_for_word(self):
        gated = gate_mirror.makefile_gates(MAKEFILE)["clippy"]
        clippy = [shlex.join(c) for c in warm_target.builds(MAKEFILE) if c[:2] == ["cargo", "clippy"]]
        self.assertTrue(clippy)
        for cmd in clippy:
            self.assertIn(cmd, gated)

    def test_the_test_builds_are_the_test_recipes_runs_without_running(self):
        runs = gate_mirror.makefile_gates(MAKEFILE)["test"]
        for cmd in warm_target.builds(MAKEFILE):
            if cmd[:2] != ["cargo", "nextest"]:
                continue
            stem = shlex.join(c for c in cmd if c != "--no-run")
            self.assertTrue(any(run.startswith(stem) for run in runs), f"no `make test` run builds as {stem}")


if __name__ == "__main__":
    unittest.main()
