#!/usr/bin/env python3
"""#964: every `make gates` gate runs in CI with the same command.

Today's Makefile and workflows must pass; a gate dropped from the YAML, a gate
with no command, and a stray clippy flag must each be flagged.
"""

from __future__ import annotations

import re
import unittest

import gate_mirror

MAKEFILE = """\
LINT := cargo run --quiet --manifest-path tools/lint/Cargo.toml
QUICK_GATES := size
HEAVY_GATES := clippy doc deny
GATES := $(QUICK_GATES) $(HEAVY_GATES)

size: ## [gate] size
\t$(LINT)

clippy: ## [gate] clippy
\tcargo clippy --all-targets --features dev -- -D warnings

doc: ## [gate] doc
\tRUSTDOCFLAGS="-D warnings" cargo doc --no-deps --locked

deny: ## [gate] deny
\t@command -v cargo-deny >/dev/null 2>&1 || { \\
\t\techo "not installed"; exit 1; }
\tcargo deny check bans
"""

WORKFLOW = """\
jobs:
  lint:
    steps:
      - uses: actions/checkout@v7
      - name: Size
        run: cargo run --manifest-path tools/lint/Cargo.toml --verbose
      - name: Clippy
        run: |
          cargo clippy --features dev --all-targets -- -D warnings
      - name: Rustdoc
        env:
          RUSTDOCFLAGS: -D warnings
        run: cargo doc --locked --no-deps
      - uses: EmbarkStudios/cargo-deny-action@v2
        with:
          command: check bans
"""


def gaps(makefile: str = MAKEFILE, workflow: str = WORKFLOW) -> list[tuple[str, str]]:
    return gate_mirror.missing(
        gate_mirror.makefile_gates(makefile), gate_mirror.workflow_commands(workflow))


class Today(unittest.TestCase):
    def test_every_gate_command_runs_in_ci(self):
        gates, ci = gate_mirror.load()
        self.assertIn("deny", gates)
        self.assertEqual(gate_mirror.missing(gates, ci), [])

    def test_gates_are_exactly_quick_and_heavy_joined(self):
        text = (gate_mirror.ROOT / "Makefile").read_text()
        self.assertTrue(gate_mirror.gates_are_the_two_lists(text))
        self.assertFalse(gate_mirror.gates_are_the_two_lists(
            text.replace("GATES := $(QUICK_GATES) $(HEAVY_GATES)", "GATES := fmt $(HEAVY_GATES)")))

    def test_the_brief_names_every_heavy_gate(self):
        text = (gate_mirror.ROOT / "Makefile").read_text()
        brief = (gate_mirror.ROOT / ".claude/skills/issue-batch/cloud-brief.md").read_text()
        self.assertEqual(gate_mirror.brief_misses_heavy(text, brief), [])
        self.assertEqual(gate_mirror.brief_misses_heavy(text, brief.replace("`make doc`, ", "")), ["doc"])

    def test_the_default_suites_filter_is_in_both_or_flagged(self):
        makefile = (
            "TEST := cargo nextest run --locked\nDEFAULT_SUITE := -E 'not group(gpu)'\n"
            "GATES := test\n\n"
            "test: ## [gate] test\n\t$(TEST) $(DEFAULT_SUITE)\n")
        step = "jobs:\n  t:\n    steps:\n      - name: Test\n        run: {}\n"
        same = "cargo nextest run --profile ci --locked -E 'not group(gpu)'"
        self.assertEqual(gaps(makefile, step.format(same)), [])
        self.assertEqual(gaps(makefile, step.format("cargo nextest run --profile ci --locked")),
                         [("test", "cargo nextest run --locked -E 'not group(gpu)'")])
        self.assertEqual(gaps(makefile.replace(" $(DEFAULT_SUITE)", ""), step.format(same)),
                         [("test", "cargo nextest run --locked")])

    def test_every_test_the_default_suite_names_exists(self):
        """nextest passes a `test(=…)` that matches nothing, so a rename would drop it silently."""
        suite = re.search(r"^DEFAULT_SUITE := (.*)$", (gate_mirror.ROOT / "Makefile").read_text(), re.M)[1]
        # reads: crates/render/src/gpu/pipelines/tests/lazy_tests.rs
        source = (gate_mirror.ROOT / "crates/render/src/gpu/pipelines/tests/lazy_tests.rs").read_text()
        for name in re.findall(r"test\(=([\w:]+)\)", suite):
            self.assertIn(f"fn {name.rsplit('::', 1)[-1]}()", source, f"DEFAULT_SUITE (Makefile, ci.yml) names {name}")

    def test_clippy_adds_only_deny_warnings(self):
        gates, ci = gate_mirror.load()
        local = [c for cmds in gates.values() for c in cmds]
        self.assertEqual(gate_mirror.clippy_extras(local + ci), [])


class Mirror(unittest.TestCase):
    def test_flag_order_env_steps_and_output_flags_pass(self):
        self.assertEqual(gaps(), [])

    def test_a_failure_hint_is_not_part_of_the_command(self):
        makefile = MAKEFILE.replace("\tcargo deny check bans", "\tcargo deny check bans || { echo hint; exit 1; }")
        self.assertEqual(gate_mirror.makefile_gates(makefile)["deny"], ["cargo deny check bans"])
        self.assertEqual(gaps(makefile=makefile), [])

    def test_a_command_after_an_or_on_the_same_line_is_still_held(self):
        makefile = MAKEFILE.replace("\tcargo deny check bans", "\tcargo deny check bans || rc=1; cargo deny check licenses || rc=1")
        self.assertEqual(len(gaps(makefile=makefile)), 1)

    def test_a_recipe_that_runs_on_after_a_failure_is_its_commands(self):
        recipe = "\t@rc=0; \\\n\tcargo deny check bans || rc=1; \\\n\tcargo deny check licenses || rc=1; \\\n\texit $$rc"
        makefile = MAKEFILE.replace("\tcargo deny check bans", recipe)
        self.assertEqual(gate_mirror.makefile_gates(makefile)["deny"],
                         ["cargo deny check bans", "cargo deny check licenses"])
        self.assertEqual(gaps(makefile=makefile), [("deny", "cargo deny check licenses")])

    def test_a_labelled_run_on_recipe_is_its_commands(self):
        recipe = ('\t@failed=; \\\n\techo "== bans"; \\\n'
                  '\tcargo deny check bans || failed="$$failed, bans"; \\\n'
                  '\tcargo deny check licenses || failed="$$failed, licenses"; \\\n'
                  '\tif [ -n "$$failed" ]; then echo "failed: $${failed#, }"; exit 1; fi')
        makefile = MAKEFILE.replace("\tcargo deny check bans", recipe)
        self.assertEqual(gate_mirror.makefile_gates(makefile)["deny"],
                         ["cargo deny check bans", "cargo deny check licenses"])
        self.assertEqual(gaps(makefile=makefile), [("deny", "cargo deny check licenses")])

    def test_a_ci_step_running_make_gate_covers_its_recipe(self):
        workflow = WORKFLOW.replace("run: cargo run --manifest-path tools/lint/Cargo.toml --verbose", "run: make size")
        self.assertEqual(gaps(workflow=workflow), [])
        self.assertEqual(gaps(workflow=workflow.replace("run: make size", "run: make sizes")), [
            ("size", "cargo run --quiet --manifest-path tools/lint/Cargo.toml")])

    def test_the_tool_presence_check_is_not_a_command(self):
        self.assertEqual(gate_mirror.makefile_gates(MAKEFILE)["deny"], ["cargo deny check bans"])

    def test_flags_a_gate_dropped_from_the_yaml(self):
        workflow = WORKFLOW.replace("cargo doc --locked --no-deps", "echo skipped")
        self.assertEqual([g for g, _ in gaps(workflow=workflow)], ["doc"])

    def test_flags_rustdocflags_missing_from_the_step(self):
        workflow = WORKFLOW.replace("        env:\n          RUSTDOCFLAGS: -D warnings\n", "")
        self.assertEqual([g for g, _ in gaps(workflow=workflow)], ["doc"])

    def test_flags_a_changed_flag(self):
        workflow = WORKFLOW.replace("--features dev --all-targets", "--all-targets")
        self.assertEqual([g for g, _ in gaps(workflow=workflow)], ["clippy"])

    def test_flags_a_gate_with_no_recipe(self):
        makefile = MAKEFILE.replace("QUICK_GATES := size", "QUICK_GATES := ghost size")
        self.assertEqual(gaps(makefile=makefile), [("ghost", "<no command>")])


class Clippy(unittest.TestCase):
    def test_flags_a_stray_lint_flag(self):
        stray = "cargo clippy --all-targets -- -D warnings -W clippy::pedantic"
        self.assertEqual(gate_mirror.clippy_extras([stray]), [stray])

    def test_flags_clippy_without_deny_warnings(self):
        self.assertEqual(gate_mirror.clippy_extras(["cargo clippy"]), ["cargo clippy"])

    def test_passes_deny_warnings_alone(self):
        self.assertEqual(gate_mirror.clippy_extras(["cargo clippy -- -D warnings"]), [])


if __name__ == "__main__":
    unittest.main()
