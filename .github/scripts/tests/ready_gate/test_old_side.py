"""An old side of a changed type that cannot be read, or that `main` moved, runs more (#3323)."""

from __future__ import annotations

import unittest
from unittest import mock

import ci_plan
import gate_lua
import gate_plan
import gate_run

from .repo import Branch

SKY = "crates/a/src/sky.rs"


class OldSide(Branch):
    def test_a_base_the_checkout_does_not_hold_changes_every_type_and_says_so(self):
        self.commit(SKY, "struct A;")
        self.assertEqual(gate_lua.changes([SKY], "0" * 40, self.root), {SKY: {"A"}})
        self.assertIn("cannot be read", gate_lua.unread([SKY], "0" * 40, self.root))
        self.assertIsNone(gate_lua.unread([SKY], "HEAD", self.root))
        self.assertIsNone(gate_lua.unread(["README.md"], "0" * 40, self.root))

    def test_with_main_merged_the_types_are_read_against_the_merged_tree(self):
        self.commit(SKY, "struct A;\nstruct B;")
        sha = self.git("rev-parse", "HEAD")
        self.git("merge", "-q", "--no-edit", "main")
        self.commit(SKY, "struct A(u8);\nstruct B;")
        paths, merged = gate_run.own_paths(sha, root=self.root)
        self.assertEqual(gate_lua.changes(paths, merged, self.root), {SKY: {"A"}})
        with mock.patch.object(gate_plan.gate_lua, "changes", return_value={SKY: {"A"}}) as read, \
                mock.patch.object(gate_plan, "plan") as planned:
            gate_run.plan_since(paths, sha, merged)
        read.assert_called_once_with(paths, merged)
        self.assertEqual(planned.call_args.kwargs["types"], {SKY: {"A"}})


class Fetch(unittest.TestCase):
    def test_a_pull_request_of_sources_alone_fetches_its_base(self):
        with mock.patch.object(ci_plan, "pull_paths", return_value=[SKY]), \
                mock.patch.object(ci_plan.subprocess, "run") as run, \
                mock.patch.object(ci_plan, "decide", return_value={"line": "", "report": ""}), \
                mock.patch.dict(ci_plan.os.environ, {"GITHUB_OUTPUT": ""}), \
                mock.patch("sys.argv", ["ci_plan.py", "--pr", "1", "--base", "abc"]), mock.patch("builtins.print"):
            ci_plan.main()
        self.assertIn("abc", run.call_args.args[0])


class Said(unittest.TestCase):
    def test_the_plan_says_the_old_side_was_not_read(self):
        with mock.patch.object(gate_plan.gate_lua, "changes", return_value={}), \
                mock.patch.object(gate_plan, "plan", return_value=gate_plan.Plan()):
            p = gate_plan.of([SKY], gate_plan.metadata(), against="0" * 40)
        self.assertIn("cannot be read", p.let_through)


if __name__ == "__main__":
    unittest.main()
