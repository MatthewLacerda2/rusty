"""`gate_manifest`: a comment adds nothing, a member's dependencies run it and its dependents."""

from __future__ import annotations

import unittest

import gate_manifest

from .test_workspace import MEMBERS, ROOT

GRAPH = gate_manifest.workspace(MEMBERS, ROOT)
RENDER = "crates/render/Cargo.toml"
#: Manifests of the test's own, so an edit to the real ones never breaks it.
TEXT = """\
[package]
name = "rusty-render"

[features]
dev = ["dep:ash", "rusty-asset/dev", "rusty-core/dev", "rusty-physics/dev"]
editor = ["rusty-asset/editor", "rusty-core/editor", "rusty-physics/editor"]

[lints]
workspace = true

[dependencies]
rusty-asset = { workspace = true }
rusty-core = { workspace = true }
ash = { workspace = true, optional = true }
block_compression = { workspace = true, features = ["wgpu"] }

[dev-dependencies]
ktx2 = { workspace = true }
"""
TEXTS = {RENDER: TEXT, "Cargo.toml": """\
[package]
name = "rusty"

[features]
default = ["editor"]
editor = []

# Every external crate is named once, here.
[workspace.dependencies]
ash = { version = "0.38", default-features = false }

[profile.dev]
opt-level = 2
"""}


def runs(path: str, old: str | None, new: str | None) -> set[str] | None:
    return gate_manifest.runs(path, old, new, MEMBERS, GRAPH)


def edited(a: str, b: str, path: str = RENDER) -> set[str] | None:
    """What replacing `a` with `b` in the manifest at `path` runs."""
    text = TEXTS[path]
    assert a in text, a
    return runs(path, text, text.replace(a, b, 1))


class Narrowed(unittest.TestCase):
    def test_a_comment_or_a_reordering_adds_nothing(self):
        self.assertEqual(edited("[features]", "# why\n[features]"), set())
        self.assertEqual(edited('["rusty-asset/editor", "rusty-core/editor",',
                                '["rusty-core/editor", "rusty-asset/editor",'), set())
        self.assertEqual(edited("# Every external", "# Each external", "Cargo.toml"), set())

    def test_a_dependency_no_longer_optional_runs_its_crate_and_its_dependents(self):
        ran = edited("ash = { workspace = true, optional = true }", "ash = { workspace = true }")
        self.assertLessEqual({"rusty-render", "rusty-shell", "rusty"}, ran)
        self.assertFalse({"rusty-core", "rusty-physics", "rusty-zimmer"} & ran)
        self.assertEqual(edited('"dep:ash", ', ""), ran)

    def test_a_dev_dependency_runs_no_more_than_its_dependents(self):
        self.assertEqual(edited("ktx2 = { workspace = true }\n", ""), edited('"dep:ash", ', ""))

    def test_a_siblings_feature_runs_the_siblings_dependents(self):
        ran = edited('"rusty-core/dev", ', "")
        self.assertLessEqual({"rusty-core", "rusty-physics", "rusty-render"}, ran)

    def test_dependents_follow_links_and_one_step_of_tests(self):
        graph = {"a": (set(), set()), "b": ({"a"}, set()), "c": ({"b"}, set()),
                 "d": (set(), {"c"}), "e": ({"d"}, set())}
        self.assertEqual(gate_manifest.dependents({"a"}, graph), {"a", "b", "c", "d"})


class Everything(unittest.TestCase):
    def test_what_reaches_past_the_crates_dependents_runs_everything(self):
        for name, ran in {
            "an outside crate's features": edited('features = ["wgpu"]', 'features = []'),
            "an outside crate's feature from [features]": edited('"dep:ash", ', '"dep:ash", "wgpu/x", '),
            "a version of its own": edited("ash = { workspace = true, optional = true }", 'ash = "0.37"'),
            "another source": edited("ash = { workspace = true, optional = true }", 'ash = { path = "x" }'),
            "another table": edited("[lints]", "[lib]\ntest = false\n\n[lints]"),
            "a profile": edited("opt-level = 2", "opt-level = 1", "Cargo.toml"),
            "a workspace dependency's version": edited('version = "0.38"', 'version = "0.39"', "Cargo.toml"),
            "the root's features": edited('default = ["editor"]', "default = []", "Cargo.toml"),
            "a member added": runs(RENDER, None, TEXT),
            "a member removed": runs(RENDER, TEXT, None),
            "not TOML": runs(RENDER, TEXT, TEXT + "["),
            "not a manifest's shape": edited("editor = [", "editor = 3 #["),
            "a new dependency of its own source": edited("[dependencies]\n", '[dependencies]\nx = { path = "x" }\n'),
            "no member's": runs("tools/lint/Cargo.toml", "", ""),
        }.items():
            with self.subTest(name):
                self.assertIsNone(ran)

    def test_a_changed_lock_narrows_no_manifest(self):
        self.assertEqual(gate_manifest.changes([RENDER, "Cargo.lock"], MEMBERS, "HEAD"), {})


if __name__ == "__main__":
    unittest.main()
