"""`gate_manifest` on the root's `[profile.*]`: a member's speed runs that member alone (#3361)."""

from __future__ import annotations

import unittest

import gate_manifest

#: A member with no `rusty-` prefix, and an outside crate with one: only the manifests say which is which.
MEMBERS = {"": "rusty", "crates/audio": "rusty-audio", "crates/zimmer": "zimmer", "crates/shell": "rusty-shell"}
GRAPH = {"rusty": ({"rusty-shell"}, set()), "rusty-shell": ({"rusty-audio", "zimmer"}, set()),
         "rusty-audio": (set(), set()), "zimmer": (set(), set())}
TEXT = """\
[package]
name = "rusty"

[profile.dev]
debug = "line-tables-only"

[profile.dev.package."*"]
opt-level = 2
debug = false

[profile.dev.package.zimmer]
opt-level = 2
debug = false

[profile.dev.package.rusty-outside]
opt-level = 0
"""
AUDIO = "[profile.dev.package.rusty-audio]\nopt-level = 2\ndebug = false\n"
ZIMMER = "[profile.dev.package.zimmer]\nopt-level = 2\ndebug = false\n"


def runs(old: str, new: str) -> set[str] | None:
    return gate_manifest.runs("Cargo.toml", old, new, MEMBERS, GRAPH)


def edited(a: str, b: str) -> set[str] | None:
    assert TEXT.count(a) == 1, a
    return runs(TEXT, TEXT.replace(a, b))


class Speed(unittest.TestCase):
    def test_a_members_table_added_or_removed_runs_it_and_not_its_dependents(self):
        self.assertEqual(runs(TEXT, TEXT + AUDIO), {"rusty-audio"})
        self.assertEqual(runs(TEXT + AUDIO, TEXT), {"rusty-audio"})

    def test_either_key_changed_in_a_members_table_runs_it(self):
        self.assertEqual(edited(ZIMMER, ZIMMER.replace("= 2", "= 3")), {"zimmer"})
        self.assertEqual(edited(ZIMMER, ZIMMER.replace("debug = false\n", "")), {"zimmer"})

    def test_two_members_in_one_edit_run_both(self):
        self.assertEqual(edited(ZIMMER, AUDIO), {"rusty-audio", "zimmer"})

    def test_a_profile_with_no_table_before_counts_the_same(self):
        self.assertEqual(runs(TEXT, TEXT + AUDIO.replace("dev", "release")), {"rusty-audio"})

    def test_a_key_that_stays_does_not_hide_the_speed_beside_it(self):
        kept = TEXT + AUDIO + "overflow-checks = false\n"
        self.assertEqual(runs(kept, kept.replace(AUDIO, AUDIO.replace("= 2", "= 1"))), {"rusty-audio"})


class Everything(unittest.TestCase):
    def test_any_other_change_to_a_profile_runs_everything(self):
        star = '[profile.dev.package."*"]\nopt-level = 2'
        for name, ran in {
            "every outside crate's": edited(star, star.replace("= 2", "= 1")),
            "an outside crate's": edited("opt-level = 0", "opt-level = 1"),
            "an outside crate's, added": runs(TEXT, TEXT + "[profile.dev.package.serde]\nopt-level = 0\n"),
            "the profile's own": edited('debug = "line-tables-only"', "debug = false"),
            "a member with its version": runs(TEXT, TEXT + AUDIO.replace("rusty-audio", '"rusty-audio@0.1.0"')),
            "the build scripts'": runs(TEXT, TEXT + "[profile.dev.build-override]\nopt-level = 2\n"),
            "not a profile's shape": runs(TEXT, TEXT + "[profile.dev.package]\nrusty-audio = 3\n"),
        }.items():
            with self.subTest(name):
                self.assertIsNone(ran)

    def test_any_other_key_of_a_members_table_runs_everything(self):
        for line in ("debug-assertions = false", "overflow-checks = false", 'strip = "symbols"', "codegen-units = 1"):
            with self.subTest(line):
                self.assertIsNone(runs(TEXT, TEXT + AUDIO + line + "\n"))

    def test_a_members_speed_beside_another_change_runs_everything(self):
        self.assertIsNone(runs(TEXT, TEXT.replace('name = "rusty"', 'name = "x"') + AUDIO))
        self.assertIsNone(runs(TEXT, TEXT.replace("opt-level = 0", "opt-level = 1") + AUDIO))


if __name__ == "__main__":
    unittest.main()
