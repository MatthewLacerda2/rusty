"""CI's plan (#3007): the changed crates' tests and those of every crate that depends on one."""

from __future__ import annotations

import re
import unittest

import gate_plan
import gate_readers
import gate_run

from .fixtures import CI, RECIPES

PACKAGES = gate_plan.metadata()
MEMBERS, USES = gate_plan.members_of(PACKAGES), gate_plan.uses_of(PACKAGES)
SOURCES = gate_readers.load(gate_plan.ROOT, MEMBERS)


def plan(*paths: str, dependents: bool = True) -> gate_plan.Plan:
    return gate_plan.plan(list(paths), MEMBERS, CI, sources=SOURCES, uses=USES if dependents else None)


class Edges(unittest.TestCase):
    """`a` ← `b` ← `c`, and `t`, whose tests alone use `b`, ← `d`."""

    USES = {"a": gate_plan.Uses(), "b": gate_plan.Uses(frozenset("a")), "c": gate_plan.Uses(frozenset("b")),
            "t": gate_plan.Uses(tests=frozenset("b")), "d": gate_plan.Uses(frozenset("t"))}

    def test_a_dependency_is_followed_and_a_test_only_one_once(self):
        self.assertEqual(gate_plan.dependents({"a"}, self.USES), {"a", "b", "c", "t"})

    def test_a_crate_nothing_uses_is_alone(self):
        self.assertEqual(gate_plan.dependents({"c"}, self.USES), {"c"})

    def test_a_dev_dependency_is_told_from_a_build_one(self):
        packages = [{"name": "a", "dependencies": [{"name": "b", "kind": "dev"}, {"name": "c", "kind": None},
                                                   {"name": "serde", "kind": None}]},
                    {"name": "b", "dependencies": []}, {"name": "c", "dependencies": []}]
        self.assertEqual(gate_plan.uses_of(packages)["a"], gate_plan.Uses(frozenset("c"), frozenset("b")))


class Dependents(unittest.TestCase):
    def test_an_editor_change_runs_no_render_test_and_no_gpu_test_of_the_root(self):
        p = plan("crates/editor/src/lib.rs")
        self.assertIsNone(p.fallback)
        self.assertEqual((p.changed, p.crates), (["rusty-editor"], ["rusty", "rusty-editor", "rusty-shell"]))
        self.assertTrue(p.root_skips_gpu)
        self.assertIn("(package(=rusty) & not group(gpu*))", gate_run.picked(p))
        self.assertNotIn("rusty-render", gate_run.picked(p))

    def test_a_physics_change_runs_its_dependents_and_the_gpu_tests(self):
        p = plan("crates/physics/src/world.rs")
        self.assertLessEqual({"rusty", "rusty-navigation", "rusty-physics", "rusty-render", "rusty-script"}, set(p.crates))
        self.assertFalse(set(p.crates) & {"rusty-asset", "rusty-audio", "rusty-scene", "rusty-zimmer"})
        self.assertFalse(p.root_skips_gpu)

    def test_the_union_of_two_diffs_runs_both(self):
        both, one, other = (set(plan(*paths).crates) for paths in (
            ("crates/logging/src/lib.rs", "crates/render/src/lib.rs"), ("crates/logging/src/lib.rs",), ("crates/render/src/lib.rs",)))
        self.assertTrue(one - other and other - one, "two crates neither of which holds the other's dependents")
        self.assertEqual(both, one | other)

    def test_a_coder_runs_the_changed_crate_alone(self):
        self.assertEqual(plan("crates/physics/src/world.rs", dependents=False).crates, ["rusty-physics"])

    def test_a_root_gpu_test_that_changed_runs_beside_a_crate_render_never_uses(self):
        self.assertFalse(plan("crates/editor/src/lib.rs", "tests/gpu/taa_quality.rs").root_skips_gpu)
        self.assertTrue(plan("crates/editor/src/lib.rs", "tests/tweens.rs").root_skips_gpu)

    def test_the_binaries_the_gpu_tests_start_run_them(self):
        self.assertFalse(plan("src/bin/play.rs").root_skips_gpu)

    def test_a_gpu_reader_runs_by_name_when_the_roots_gpu_tests_do_not(self):
        reader = gate_readers.Reader("tests/gpu/x.rs", "rusty", "gpu::x")
        p = gate_plan.Plan(crates=["rusty"], root_skips_gpu=True, readers=[reader])
        self.assertIn("test(/^gpu::x::/)", gate_run.picked(p))
        p.root_skips_gpu = False
        self.assertEqual(gate_run.picked(p), "package(=rusty)")

    def test_what_a_coder_cannot_place_ci_cannot_either(self):
        for path in ("Cargo.lock", "crates/editor/Cargo.toml", "engine/shaders/ui.wgsl", "games/city/game.lua",
                     ".github/workflows/ci.yml", "tests/fixtures/a.gltf", "surprise.bin"):
            with self.subTest(path=path):
                self.assertIsNotNone(plan(path).fallback)
                self.assertEqual(plan(path).fallback, plan(path, dependents=False).fallback)


class Tooling(unittest.TestCase):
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
        for name in ("ci_plan.py", "gate_plan.py", "gate_readers.py", "gate_run.py", "fuzz_gate.py"):
            self.assertIn("decides what runs", plan(f".github/scripts/{name}").fallback)


if __name__ == "__main__":
    unittest.main()
