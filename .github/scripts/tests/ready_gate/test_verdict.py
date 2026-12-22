"""What the hook asks of the stamps, and what the gates write."""

from __future__ import annotations

import unittest

import gate_mirror
import gate_stamp
import round_gates
from ready_gate import command, missing, refusal, required

from ..round_gates.fixtures import RECIPES, plan

HEAD, OLD = "a" * 40, "b" * 40
PARTS = [f"test-{p}" for p in RECIPES.parts]
FULL = ["quick-gates", "clippy", "doc", *PARTS, "fuzz-check", "deny"]


def at_head(sha: str) -> bool:
    return sha == HEAD


def stamped(*gates: str, sha: str = HEAD, clean: bool = True) -> dict:
    return {g: (sha, clean) for g in gates}


class Required(unittest.TestCase):
    def test_a_fallback_asks_every_gate_make_gates_runs_by_its_parts(self):
        self.assertEqual(required(round_gates.Plan(fallback="Makefile"), RECIPES), FULL)
        self.assertEqual(required(plan("Makefile"), RECIPES), FULL)

    def test_markdown_no_code_reads_asks_quick_gates_alone(self):
        self.assertEqual(required(plan("README.md", ".claude/skills/x/SKILL.md"), RECIPES), ["quick-gates"])

    def test_a_crates_rust_asks_clippy_doc_and_the_test_parts(self):
        needed = required(plan("crates/time/src/lib.rs"), RECIPES)
        self.assertEqual(needed[:3 + len(PARTS)], ["quick-gates", "clippy", "doc", *PARTS])
        self.assertNotIn("deny", needed)


class Missing(unittest.TestCase):
    def test_no_stamps_names_every_gate(self):
        self.assertEqual([g for g, _ in missing(FULL, {}, at_head)], FULL)

    def test_a_stamp_at_an_older_commit_is_stale(self):
        gaps = missing(["clippy"], stamped("clippy", sha=OLD), at_head)
        self.assertEqual(gaps, [("clippy", f"stamped at {OLD[:10]}, not HEAD")])

    def test_a_stamp_from_a_dirty_tree_does_not_count(self):
        gaps = missing(["clippy"], stamped("clippy", clean=False), at_head)
        self.assertEqual(gaps, [("clippy", f"ran on a dirty tree at {HEAD[:10]}")])

    def test_the_round_plan_stamped_at_head_passes(self):
        needed = required(plan("crates/physics/src/lib.rs"), RECIPES)
        self.assertEqual(missing(needed, stamped(*needed), at_head), [])
        self.assertEqual([g for g, _ in missing(needed, stamped(*needed[:-1]), at_head)], [needed[-1]])

    def test_markdown_only_passes_on_quick_gates(self):
        self.assertEqual(missing(["quick-gates"], stamped("quick-gates"), at_head), [])

    def test_gates_or_round_gates_as_a_whole_pass_alone(self):
        self.assertEqual(missing(FULL, stamped("gates"), at_head), [])
        self.assertEqual(missing(FULL, stamped("round-gates"), at_head), [])
        self.assertTrue(missing(FULL, stamped("gates", sha=OLD), at_head))

    def test_the_refusal_names_each_gate_and_its_command(self):
        text = refusal(HEAD, [("test-dev2", "not stamped"), ("fuzz-check", "not stamped")])
        self.assertIn("`make test PART=dev2`", text)
        self.assertIn("`make fuzz-check FUZZ_CHECK=--if-changed`", text)
        self.assertEqual(command("quick-gates"), "make quick-gates")


class Stamps(unittest.TestCase):
    def test_a_stamp_is_a_sha_and_clean_or_dirty(self):
        self.assertEqual(gate_stamp.parse(f"{HEAD} clean\n"), (HEAD, True))
        self.assertEqual(gate_stamp.parse(f"{HEAD} dirty"), (HEAD, False))
        for bad in ("", HEAD, f"{HEAD} maybe", f"{HEAD} clean extra", None):
            self.assertIsNone(gate_stamp.parse(bad), bad)

    def test_a_test_part_is_stamped_only_when_none_of_its_runs_failed(self):
        parts = list(RECIPES.parts)
        self.assertEqual(gate_stamp.passed_parts("", parts), parts)
        self.assertEqual(gate_stamp.passed_parts(", dev2, doc (dev)", parts), [p for p in parts if p not in ("dev2", "doc")])
        self.assertEqual(gate_stamp.passed_parts(", doc (default)", ["doc"]), [])

    def test_every_makefile_failure_label_names_a_part(self):
        labels = [l.split('failed="$$failed, ')[1].split('"')[0]
                  for l in round_gates.ROOT.joinpath("Makefile").read_text().splitlines() if 'failed="$$failed, ' in l]
        self.assertTrue(labels)
        for label in labels:
            self.assertEqual(gate_stamp.passed_parts(", " + label, list(RECIPES.parts)).__len__(),
                             len(RECIPES.parts) - 1, label)

    def test_the_stamp_lines_are_not_gate_commands_ci_owes(self):
        self.assertTrue(gate_mirror.STAMP.match("python3 .github/scripts/gate_stamp.py end clippy"))
        self.assertFalse(gate_mirror.STAMP.match("python3 .github/scripts/fuzz_gate.py check"))
        gates = gate_mirror.makefile_gates(round_gates.ROOT.joinpath("Makefile").read_text())
        self.assertFalse([c for cmds in gates.values() for c in cmds if "gate_stamp" in c])


if __name__ == "__main__":
    unittest.main()
