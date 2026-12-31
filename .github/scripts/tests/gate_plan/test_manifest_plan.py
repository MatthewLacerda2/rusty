"""What a narrowed manifest plans, and that the coder, CI and the desktop read it from their base."""

from __future__ import annotations

import subprocess
import tempfile
import unittest
from pathlib import Path

import gate_manifest
import gate_plan
import gate_run
from merging.verdict import planned

from .fixtures import CI, MEMBERS, RECIPES, SOURCES

MANIFEST = "crates/time/Cargo.toml"
CRATE = '[package]\nname = "rusty-time"\n'


def plan(manifests: dict[str, set[str]], *paths: str) -> gate_plan.Plan:
    return gate_plan.plan([MANIFEST, *paths], MEMBERS, CI, sources=SOURCES, manifests=manifests)


def names(p: gate_plan.Plan) -> list[str]:
    return [n for n, _ in gate_run.steps(p, RECIPES)]


class Planned(unittest.TestCase):
    def test_the_crates_it_reaches_run_whole_with_clippy_and_doc(self):
        p = plan({MANIFEST: {"rusty-time", "rusty-physics"}})
        self.assertEqual((p.fallback, p.crates), (None, ["rusty-physics", "rusty-time"]))
        self.assertLessEqual({"clippy", "doc", "test-default1", "test-dev1", "test-doc"}, set(names(p)))
        self.assertIn(MANIFEST, gate_run.summary(p, "abc"))

    def test_a_comment_plans_the_quick_gates(self):
        p = plan({MANIFEST: set()})
        # `ci.yml`'s `fuzz` filter names every manifest, whatever changed in it.
        self.assertEqual(names(p), ["quick-gates", "fuzz-check"])
        self.assertIn(MANIFEST, gate_run.shown(p, RECIPES))
        jobs = [{"name": planned.GATE, "steps": [{"name": planned.line([MANIFEST], False)}]}]
        self.assertIsNone(planned.refusal(jobs, [MANIFEST]))

    def test_a_members_speed_runs_its_tests_and_no_others(self):
        speed = "[profile.dev.package.rusty-time]\nopt-level = 2\ndebug = false\n"
        ran = gate_manifest.runs("Cargo.toml", "", speed, MEMBERS, {"rusty-core": ({"rusty-time"}, set())})
        p = gate_plan.plan(["Cargo.toml"], MEMBERS, CI, sources=SOURCES, manifests={"Cargo.toml": ran})
        self.assertEqual((p.fallback, p.crates, p.readers, p.smoke), (None, ["rusty-time"], [], None))
        self.assertIn("quick-gates", names(p))  # `test_dev_profile.py` is in it

    def test_one_that_cannot_be_narrowed_runs_everything(self):
        self.assertIn("a manifest", plan({}).fallback)


class Checkout(unittest.TestCase):
    def test_the_old_side_is_the_bases_and_the_new_the_checkouts(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)

            def git(*args: str) -> str:
                who = ["-c", "user.name=t", "-c", "user.email=t@t"]
                return subprocess.run(["git", *who, *args], cwd=root, check=True, capture_output=True, text=True).stdout.strip()

            for directory, name in MEMBERS.items():
                (root / directory).mkdir(parents=True, exist_ok=True)
                (root / directory / "Cargo.toml").write_text(f'[package]\nname = "{name}"\n')
            git("init", "-q")
            git("add", "-A")
            git("commit", "-qm", "workspace")
            (root / MANIFEST).write_text(CRATE + "[features]\ndev = []\n")
            packages = [{"name": n, "manifest_path": str(root / d / "Cargo.toml")} for d, n in MEMBERS.items()]
            (root / ".github/workflows").mkdir(parents=True)
            (root / gate_plan.CI).write_text(CI)
            self.assertEqual(gate_manifest.changes([MANIFEST], MEMBERS, "HEAD", root), {MANIFEST: {"rusty-time"}})
            p = gate_plan.of([MANIFEST], packages, root=root, against="HEAD")
            self.assertEqual((p.fallback, p.crates), (None, ["rusty-time"]))
            self.assertIsNotNone(gate_plan.of([MANIFEST], packages, root=root, against="0" * 40).fallback)


if __name__ == "__main__":
    unittest.main()
