"""#1569: `make review-level` lists the table's paths and says nothing for the rest."""

from __future__ import annotations

import contextlib
import io
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from dispatch import review_level, sensitive
from tests import SCRIPTS, load

ROOT = SCRIPTS.parent.parent
cli = load("review-level.py")


class Level(unittest.TestCase):
    def test_each_responsibility_is_listed(self):
        cases = {
            "stored format": "tests/scene_format/scene.fingerprint",
            "determinism": "clippy.toml",
            "scripting sandbox": "src/script/scripting/sandbox/files.rs",
            "merge path": ".github/workflows/ci.yml",
            "renderer": "crates/render/src/draw/mod.rs",
            "physics": "crates/physics/src/shape/mod.rs",
            "ecs": "crates/ecs/src/access.rs",
            "navigation": "crates/navigation/src/bake/tiles.rs",
        }
        cases_by_path = {
            "engine/shaders/common.wgsl": "renderer",
            ".github/actions/install-tool/action.yml": "merge path",  # #1973
            ".github/scripts/blockers.py": "merge path",  # #2489: it writes what the queue reads
            ".github/scripts/deps/prose.py": "merge path",
        }
        for path, why in cases_by_path.items():
            with self.subTest(path):
                self.assertEqual(review_level.focus([path]), [(why, path)])
        for why, path in cases.items():
            with self.subTest(why):
                self.assertEqual(review_level.focus(["README.md", path]), [(why, path)])

    def test_a_row_holds_its_module_in_either_place(self):
        for path in ("crates/core/src/random.rs", "src/core/random.rs", "crates/script/src/scripting/sandbox/a.rs"):
            with self.subTest(path):
                self.assertTrue(review_level.focus([path]))

    def test_everything_else_is_unlisted(self):
        paths = ["src/ui/post/bloom.rs", "docs/api/Scene.md", ".github/scripts/board.py",
                 "src/scene/io_helpers.rs", "src/script/scripting/sandboxing.rs",
                 "tests/scene_format/trace.rs"]
        self.assertEqual(review_level.focus(paths), [])

    def test_the_bindings_are_a_stored_format_and_the_renderer(self):
        path = "engine/shaders/forward/bindings.wgsl"
        self.assertEqual(sensitive.reasons_for(path), ["stored format", "renderer"])

    def test_a_file_entry_matches_only_itself(self):
        self.assertEqual(sensitive.reasons_for("clippy.toml"), ["determinism"])
        self.assertEqual(sensitive.reasons_for("clippy.toml.bak"), [])

    def test_a_rename_counts_its_old_name(self):
        files = [{"filename": "src/scene/moved.rs", "previous_filename": "src/scene/serialize.rs"},
                 {"filename": "README.md"}]
        self.assertEqual(review_level.changed_paths(files),
                         ["src/scene/moved.rs", "src/scene/serialize.rs", "README.md"])

    def test_every_entry_of_the_table_exists(self):
        """A path that moved leaves its row matching nothing: the table would go quiet."""
        for why, entries in sensitive.TABLE.items():
            for entry in entries:
                with self.subTest(entry):
                    target = ROOT / entry.rstrip("/")
                    self.assertTrue(target.is_dir() if entry.endswith("/") else target.is_file(),
                                    f"{why}: {entry} no longer exists; update the table")


class CommandLine(unittest.TestCase):
    def run_cli(self, files: list[dict] | None) -> tuple[int, str]:
        out = io.StringIO()
        pull = {"number": 12, "body": "", "head": {"sha": "a" * 40}}
        gh = lambda path: (files if "page=1" in path else []) if "/files" in path else pull  # noqa: E731
        with mock.patch.object(cli.ghrest, "slug", return_value="o/r"), \
                contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
            code = cli.main(["12"], gh=gh if files is not None else (lambda path: None), markers=dict,
                            stale=lambda: None)
        return code, out.getvalue()

    def test_prints_a_heading_then_why(self):
        code, out = self.run_cli([{"filename": ".github/scripts/merging/queue/land.py"}])
        self.assertEqual(code, 0)
        self.assertEqual(out.splitlines()[1:], ["where a miss costs most:", "  merge path: .github/scripts/merging/queue/land.py"])

    def test_the_first_line_names_the_reviewer_to_dispatch_whatever_model_wrote_the_code(self):
        _, out = self.run_cli([{"filename": "src/ui/x.rs"}])
        self.assertEqual(out.splitlines()[0], "subagent_type: reviewer (every review runs on Opus)")

    def test_no_match_prints_no_heading(self):
        code, out = self.run_cli([{"filename": "src/ui/x.rs"}])
        self.assertEqual((code, len(out.splitlines())), (0, 1))

    def test_an_unreadable_pr_exits_2(self):
        self.assertEqual(self.run_cli(None)[0], 2)

    def test_a_stale_copy_warns_on_stderr_and_keeps_stdout(self):
        out, err = io.StringIO(), io.StringIO()
        files = [{"filename": ".github/workflows/ci.yml"}]
        with mock.patch.object(cli.ghrest, "slug", return_value="o/r"), \
                contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            cli.main(["12"], gh=lambda p: (files if "page=1" in p else []) if "/files" in p else {"number": 12},
                     markers=dict, stale=lambda: "review-level: stale")
        self.assertEqual(out.getvalue().splitlines()[1], "where a miss costs most:")
        self.assertIn("review-level: stale", err.getvalue())


class StaleCopy(unittest.TestCase):
    """The package compared with a ref: a real repository, since `git diff` is the check."""

    def setUp(self):
        self.repo = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.repo)
        self.pkg = self.repo / "dispatch"
        self.pkg.mkdir()
        (self.pkg / "review_level.py").write_text("TABLE = {}\n")
        (self.repo / "modules.py").write_text("CRATES = 'crates'\n")
        git = lambda *a: subprocess.run(["git", *a], cwd=self.repo, check=True, capture_output=True)  # noqa: E731
        git("init", "-q")
        git("add", ".")
        git("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "base")

    def test_a_copy_that_differs_warns(self):
        (self.pkg / "review_level.py").write_text("TABLE = {'old': []}\n")
        self.assertIn("differ from HEAD", review_level.stale_copy("HEAD", self.pkg))

    def test_a_stale_module_path_mapping_warns_too(self):
        (self.repo / "modules.py").write_text("CRATES = 'src'\n")
        self.assertIn("differ from HEAD", review_level.stale_copy("HEAD", self.pkg))

    def test_a_checkout_without_the_ref_cannot_compare(self):
        self.assertIn("cannot compare", review_level.stale_copy("origin/main", self.pkg))

    def test_an_up_to_date_copy_is_quiet(self):
        self.assertIsNone(review_level.stale_copy("HEAD", self.pkg))


if __name__ == "__main__":
    unittest.main()
