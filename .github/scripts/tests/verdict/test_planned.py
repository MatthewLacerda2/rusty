"""A green `ci` run answers for the diff it planned, and no other (#3007)."""

from __future__ import annotations

import unittest

import ghrest
from merging.verdict import planned
from tests.verdict.fixtures import READY, both, built, gate, verdict

EDITOR = ["crates/editor/src/lib.rs"]


def line(paths=EDITOR, crates=("rusty-editor",), tests=(), gpu=False) -> str:
    return planned.line(list(paths), list(crates), list(tests), gpu)


def judged(plan: str | None, paths=EDITOR):
    jobs = [j for j in built("ci") if j["name"] != "ci-gate"] + [gate(plan or "Set up job")]
    pull = {**READY, "files": [{"path": p} for p in paths]}
    return verdict(*both(), jobs={1: jobs, 2: built("lint")}, files=paths, pull=pull)


class Line(unittest.TestCase):
    def test_a_plan_reads_back_as_it_was_written(self):
        got = planned.parse(line(tests=("rusty::api_doc_drift",), gpu=True))
        self.assertEqual(got, planned.Record("some", planned.digest(EDITOR), True, frozenset({"rusty-editor"}),
                                             frozenset({"rusty::api_doc_drift"})))
        self.assertEqual(planned.parse(line(crates=())).kind, planned.NONE)
        self.assertEqual(planned.parse("Plan whole: a workflow.").kind, planned.WHOLE)

    def test_a_line_cut_short_is_no_plan(self):
        for text in (line()[:-1], line()[:40], "Plan whole", "", "Plan  some."):
            self.assertIsNone(planned.parse(text), text)

    def test_a_long_or_odd_list_is_not_spelled_out(self):
        for crates in ([f"rusty-{n:020}" for n in range(20)], ["a b"]):
            text = line(crates=crates)
            self.assertLess(len(text), 100)
            self.assertEqual(planned.parse(text).crates, {planned.MANY})


class Judged(unittest.TestCase):
    def test_the_heads_own_plan_and_a_whole_run_pass(self):
        for plan in (line(), "Plan whole: a manifest."):
            self.assertTrue(judged(plan)[0], plan)

    def test_a_run_planned_for_another_diff_is_refused(self):
        ok, lines = judged(line(["crates/zimmer/src/lib.rs"]))
        self.assertFalse(ok)
        self.assertIn("another diff", lines[0])

    def test_a_run_that_printed_no_plan_is_refused(self):
        ok, lines = judged(None)
        self.assertFalse(ok)
        self.assertIn("printed no plan", lines[0])

    def test_an_empty_plan_is_refused_when_a_crate_changed(self):
        ok, lines = judged(line(crates=()))
        self.assertFalse(ok)
        self.assertIn("ran no test, though crates/editor/src/lib.rs changed", lines[0])
        tooling = [".github/scripts/coder.py", "crates/render/src/CLAUDE.md"]
        self.assertTrue(judged(line(tooling, crates=()), tooling)[0])

    def test_a_moved_file_counts_at_both_its_paths(self):
        files = [{"filename": "crates/b/x.rs", "previous_filename": "crates/a/x.rs", "status": "renamed"},
                 {"filename": "crates/c/y.rs", "previous_filename": "crates/a/y.rs", "status": "copied"}]
        self.assertEqual(planned.changed(ghrest.pull({}, files)), ["crates/b/x.rs", "crates/a/x.rs", "crates/c/y.rs"])

    def test_a_trains_tip_is_held_to_its_own_diff(self):
        self.assertEqual(planned.changed({"files": [{"path": "a"}], "diff": ["b"]}), ["b"])


class Covers(unittest.TestCase):
    def covers(self, ran: str, needed: str) -> bool:
        return planned.covers(planned.parse(ran), planned.parse(needed))

    def test_a_plan_of_more_crates_covers_one_of_them(self):
        train = line(["a", "b"], ("rusty-editor", "rusty-physics"), gpu=True)
        self.assertTrue(self.covers(train, line()))
        self.assertFalse(self.covers(line(), train))

    def test_a_crate_that_ran_whole_covers_its_modules_and_no_others(self):
        needed = line(["z"], (), ("rusty::a",))
        self.assertTrue(self.covers(line(tests=("rusty",)), needed))
        self.assertTrue(self.covers(line(crates=("rusty",)), needed))
        self.assertFalse(self.covers(line(tests=("rusty::b", "rusty-core")), needed))
        self.assertFalse(self.covers(line(tests=("rusty::a",)), line(["z"], (), ("rusty",))))

    def test_the_same_diff_covers_itself_however_long(self):
        self.assertTrue(self.covers(line(crates=["a b"]), line(crates=["a b"])))
        self.assertFalse(self.covers(line(["z"], ["a b"]), line(crates=["a b"])))

    def test_what_was_not_run_is_not_covered(self):
        self.assertFalse(self.covers(line(["z"]), line(gpu=True)))
        self.assertFalse(self.covers(line(["z"]), line(tests=("rusty::a",))))
        self.assertFalse(self.covers(line(), "Plan whole: x."))
        self.assertFalse(self.covers(line(["z"], crates=()), line()))
        self.assertFalse(planned.covers(None, planned.parse(line(crates=()))))
        self.assertTrue(self.covers("Plan whole: x.", line()))


if __name__ == "__main__":
    unittest.main()
