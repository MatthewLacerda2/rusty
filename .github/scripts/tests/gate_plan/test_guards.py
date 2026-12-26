"""A root test's `//! guards:` line: what it picks and what it refuses (`gate_readers.py`)."""

from __future__ import annotations

import unittest

import gate_plan
import gate_readers
import gate_run

from .fixtures import CI
from .test_workspace import MEMBERS, SOURCES

GUARD = "//! guards: crates/components/src/, crates/scene/src/lib.rs\n#[test]\nfn t() {}\n"
SUITE = {"tests/main.rs": "mod shape;", "tests/shape.rs": GUARD}


def plan(path: str, uses=None) -> gate_plan.Plan:
    return gate_plan.plan([path], MEMBERS, CI, sources=SUITE, uses=uses)


class Picks(unittest.TestCase):
    def test_either_guarded_path_picks_the_test(self):
        for path in ("crates/components/src/a/b.rs", "crates/scene/src/lib.rs"):
            with self.subTest(path=path):
                self.assertIn("(package(=rusty) & test(/^shape(::|$)/))", gate_run.picked(plan(path)))

    def test_a_file_outside_them_or_no_rust_does_not(self):
        for path in ("crates/scene/src/other.rs", "crates/components/srcx/a.rs", "crates/components/src/a.md"):
            with self.subTest(path=path):
                self.assertEqual(plan(path).readers, [])

    def test_ci_plans_as_before(self):
        uses = {name: gate_plan.Uses() for name in MEMBERS.values()}
        self.assertEqual(plan("crates/components/src/a.rs", uses).readers, [])


class Refused(unittest.TestCase):
    def test_a_path_that_does_not_exist_names_the_test(self):
        said = gate_readers.unguarded(gate_plan.ROOT, {**SUITE, "tests/shape.rs": "//! guards: crates/gone/\n#[test]\nfn t() {}\n"})
        self.assertEqual(len(said), 1)
        self.assertIn("tests/shape.rs guards `crates/gone/`, which does not exist", said[0])

    def test_a_line_on_a_file_with_no_test_is_refused(self):
        said = gate_readers.unguarded(gate_plan.ROOT, {**SUITE, "tests/shape.rs": "//! guards: crates/\n"})
        self.assertIn("no test module", said[0])

    def test_this_repository_s_lines_hold(self):
        self.assertTrue(gate_readers.guard_lines(SOURCES))
        self.assertEqual(gate_readers.unguarded(gate_plan.ROOT, SOURCES), [])


class Today(unittest.TestCase):
    """On this repository's suite."""

    def test_a_component_file_runs_the_scene_format_test(self):
        p = gate_plan.plan(["crates/components/src/lib.rs"], MEMBERS, CI, sources=SOURCES)
        self.assertEqual(p.crates, ["rusty-components"])
        self.assertIn("(package(=rusty) & test(/^scene_format(::|$)/))", gate_run.picked(p))
