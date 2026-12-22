"""#2824: rule 3 (Opus by named risk), the refused models and efforts, and the `Launch:` line."""

from __future__ import annotations

import json
import subprocess
import unittest

from dispatch import model, routine, sensitive, shepherd
from tests import SCRIPTS
from tests.dispatch.test_model import MAIN, pick, tree
from tests.dispatch.test_routine import BRIEF_URL, NOW


class Rule3Risk(unittest.TestCase):
    def test_the_architecture_label_is_opus(self):
        self.assertEqual(pick("architecture"), model.Choice(model.MODEL, "labelled `architecture`"))

    def test_a_sensitive_path_is_opus_and_the_reason_names_it(self):
        cases = {"Change `crates/render/src/draw/mod.rs`.": "names `crates/render/src/draw/mod.rs`, under renderer",
                 "see engine/shaders/forward/x.wgsl": "names `engine/shaders/forward/x.wgsl`, under renderer",
                 "`crates/physics/src/**`": "names `crates/physics/src/`, under physics",
                 "`.github/scripts/merging/queue/land.py`": "names `.github/scripts/merging/queue/land.py`, "
                                                            "under merge path"}
        for body, why in cases.items():
            with self.subTest(body):
                self.assertEqual(pick("bug", body=body), model.Choice(model.MODEL, why))

    def test_the_navigation_bake_is_opus_and_its_queries_are_not(self):
        for path in ("bake/", "polymesh/", "poly/"):
            body = f"Change `crates/navigation/src/{path}`."
            with self.subTest(path):
                self.assertEqual(pick("bug", body=body).model, model.MODEL)
                self.assertIn("under navigation", pick("bug", body=body).why)
        self.assertEqual(sensitive.reasons_for("crates/navigation/src/agents/mod.rs"), [])
        self.assertEqual(pick("bug", body="Touches `crates/navigation/src/agents/`.").model, model.SONNET)

    def test_a_sentences_full_stop_is_not_part_of_the_path(self):
        self.assertEqual(pick("bug", body="Seed it in crates/core/src/random.rs.").why,
                         "names `crates/core/src/random.rs`, under determinism")
        self.assertIn("whose directory `crates/foliage/`", pick(body="Add crates/foliage.").why)

    def test_a_sensitive_directory_named_without_its_slash_is_opus(self):
        for body, named in (("Work in `crates/physics`.", "crates/physics"),
                            ("in `crates/physics/src` now", "crates/physics/src"),
                            ("tools/lint/src/determinism", "tools/lint/src/determinism")):
            with self.subTest(body):
                self.assertEqual(pick("bug", body=body).model, model.MODEL)
                self.assertIn(f"names `{named}`, under", pick(body=body).why)
        self.assertEqual(pick(body="`crates/scene/src/io`").why,
                         "names `crates/scene/src/io`, under stored format (the scene file)")
        self.assertEqual(sensitive.reasons_for("crates/physics-extra/src/a.rs"), [])

    def test_a_stored_format_marker_covers_its_module(self):
        picked = pick("bug", body="Touch `crates/scene/src/io/save.rs`.")
        self.assertEqual(picked.why, "names `crates/scene/src/io/save.rs`, under stored format (the scene file)")

    def test_a_directory_main_lacks_is_a_new_module_and_opus(self):
        for body, folder in (("`crates/vegetation/src/lib.rs`", "crates/vegetation/src"),
                             ("in crates/ui/src/grass/ beside text", "crates/ui/src/grass"),
                             ("`crates/foliage`", "crates/foliage")):
            with self.subTest(body):
                self.assertEqual(pick("feature", body=body).model, model.MODEL)
                self.assertIn(f"whose directory `{folder}/` main does not have", pick(body=body).why)

    def test_an_existing_directory_a_relative_path_or_a_url_is_not_a_risk(self):
        body = ("Add `crates/ui/src/text/wrap.rs` and `docs/api/UI.md`; `dispatch/model.py` picks; "
                "https://github.com/o/r/issues/1 and `physics::shape::build`; games/<name>/.")
        self.assertEqual(pick("feature", body=body), model.Choice(model.SONNET, "the default"))

    def test_main_is_read_only_when_the_body_names_a_path(self):
        read = []
        model.choose({"body": "no path here", "labels": []}, tree=lambda: read.append(1) or MAIN)
        self.assertEqual(read, [])

    def test_the_picker_and_review_level_read_one_table(self):
        self.assertIs(model.sensitive.TABLE, sensitive.TABLE)
        for why, entries in sensitive.TABLE.items():
            with self.subTest(why):
                self.assertEqual(model.choose({"body": f"`{entries[0]}`", "labels": []}, tree=tree).model,
                                 model.MODEL)

    def test_mains_real_tree_holds_the_renderer_and_not_a_new_crate(self):
        real = model.main_tree("HEAD")
        self.assertIsNone(model.new_directory("crates/render/src/lib.rs", real.dirs))
        self.assertEqual(model.new_directory("crates/nowhere-yet/src/lib.rs", real.dirs), "crates/nowhere-yet/src")
        self.assertTrue(real.markers)

    def test_no_readable_tree_reads_nothing_as_new(self):
        self.assertIsNone(model.new_directory("crates/x/y.rs", frozenset()))


class Refused(unittest.TestCase):
    def test_only_the_three_models_launch(self):
        for asked in ("claude-fable-5-2", "fable", "claude-opus-4-8", None):
            with self.subTest(asked), self.assertRaises(ValueError) as raised:
                routine.body(42, "t", BRIEF_URL, "e", "o/r", NOW, model=asked)
            self.assertIn(repr(asked), str(raised.exception))

    def test_an_effort_past_high_is_refused_naming_it(self):
        for effort in ("xhigh", "max"):
            with self.subTest(effort), self.assertRaises(ValueError) as raised:
                model.launchable({"model": model.SONNET, "effort": effort})
            self.assertIn(repr(effort), str(raised.exception))
        for effort in model.EFFORTS:
            model.launchable({"model": model.HAIKU, "effort": effort})

    def test_a_routine_names_no_effort_the_settings_file_sets_it(self):
        for name in model.MODELS:
            with self.subTest(name):
                made = routine.body(42, "t", BRIEF_URL, "e", "o/r", NOW, model=model.MODELS[name])
                self.assertNotIn("effort", made["job_config"]["ccr"]["session_context"])

    def test_the_shepherd_runs_on_opus_and_names_no_effort(self):
        made = shepherd.body(42, "t", "e", "o/r", NOW)
        context = made["job_config"]["ccr"]["session_context"]
        self.assertEqual(context["model"], model.MODEL)
        self.assertNotIn("effort", context)

    def test_the_effort_each_model_runs_at_is_its_settings_entry(self):
        for name, wanted in (("opus", "low"), ("sonnet", "medium"), ("haiku", "medium")):
            with self.subTest(name):
                self.assertEqual(model.effort_of(model.MODELS[name]), wanted)

    def test_every_model_the_picker_launches_has_a_settings_entry(self):
        settings = json.loads(model.SETTINGS.read_text(encoding="utf-8"))
        for name, model_id in model.MODELS.items():
            with self.subTest(name):
                self.assertIn(settings["modelSettings"][model_id]["effortLevel"], model.EFFORTS)

    def test_an_unknown_model_falls_back_to_the_settings_default(self):
        self.assertEqual(model.effort_of("claude-fable-5-2"), model.EFFORT)


class LaunchLine(unittest.TestCase):
    def test_it_reads_back_what_it_wrote(self):
        picked = model.Choice(model.MODEL, "names `x`, under stored format (the scene file)")
        line = model.launch_line(picked)
        self.assertEqual(line, f"Launch: {model.MODEL} at low ({picked.why})")
        self.assertEqual(model.parse_launch(line), picked)
        self.assertIsNone(model.parse_launch("Launched it"))

    def test_a_record_written_before_the_effort_was_named_still_reads_back(self):
        old = f"Launch: {model.MODEL} (the default)"
        self.assertEqual(model.parse_launch(old), model.Choice(model.MODEL, "the default"))

    def test_the_repository_root_is_found(self):
        self.assertEqual(model.ROOT, SCRIPTS.parent.parent)
        self.assertEqual(subprocess.run(["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True,
                                        cwd=model.ROOT, check=False).returncode, 0)


if __name__ == "__main__":
    unittest.main()


class BriefPaths(unittest.TestCase):
    """#2863: rule 3 reads the brief's `Touches:` line, and no other line of it."""

    def test_a_sensitive_path_on_touches_is_opus_and_the_reason_names_it(self):
        picked = model.choose({"body": "an SSR bug", "labels": []}, tree=tree,
                              brief="Brief\n\nTouches: `crates/render/src/draw/mod.rs`.\nBranch: x")
        self.assertEqual(picked, model.Choice(model.MODEL, "touches `crates/render/src/draw/mod.rs`, "
                                                           "under renderer"))

    def test_a_path_only_on_the_siblings_or_builds_on_line_is_not_the_coders(self):
        brief = ("Brief\n\nTouches: `docs/api/UI.md`.\nBuilds on: crates/render/src/a.rs.\n"
                 "Siblings in flight: #1 -> crates/physics/src/, crates/foliage/src/.\nBranch: x")
        self.assertEqual(model.choose({"body": "", "labels": []}, tree=tree, brief=brief).why, "the default")

    def test_a_new_directory_on_touches_is_opus(self):
        picked = model.choose({"body": "", "labels": []}, tree=tree, brief="Brief\nTouches: crates/foliage/src/")
        self.assertIn("touches `crates/foliage/src/`, whose directory `crates/foliage/src/` main does not have",
                      picked.why)

    def test_the_body_is_read_before_the_brief(self):
        picked = model.choose({"body": "`crates/physics/src/a.rs`", "labels": []}, tree=tree,
                              brief="Touches: crates/render/src/a.rs")
        self.assertEqual(picked.why, "names `crates/physics/src/a.rs`, under physics")
