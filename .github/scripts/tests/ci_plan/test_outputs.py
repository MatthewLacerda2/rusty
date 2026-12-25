"""What `ci_plan.py` answers for a diff: the shards' filters, the plan's line and the report."""

from __future__ import annotations

import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import ci_plan
from merging.verdict import planned


def decided(*paths: str) -> dict[str, str]:
    return ci_plan.decide(list(paths), "")


class Outputs(unittest.TestCase):
    def test_an_editor_change_narrows_both_suites_and_says_what_it_skips(self):
        got = decided("crates/editor/src/lib.rs")
        for suite in ("default", "dev"):
            self.assertIn("package(=rusty-shell)", got[suite])
            self.assertNotIn("rusty-render", got[suite])
        self.assertIn("not group(gpu*) | test(=", got["default"])
        self.assertEqual((got["engine"], got["doctests"]), ("true", "true"))
        self.assertEqual(planned.parse(got["line"]).crates, {"rusty-editor"})
        report = got["report"].splitlines()
        self.assertIn("runs rusty-editor: the diff changes it, or a page it reads", report)
        self.assertTrue(any(l.startswith("skips rusty-render: ") for l in report))
        self.assertFalse(any(l.startswith("skips rusty's GPU tests") for l in report))
        self.assertTrue(planned.parse(got["line"]).gpu)

    def test_a_root_test_alone_runs_by_name_and_says_so(self):
        got = decided("tests/tweens.rs")
        self.assertNotIn("package(=rusty) |", got["dev"])
        self.assertIn("runs rusty's tweens tests: tests/tweens.rs changed", got["report"])
        self.assertEqual(planned.parse(got["line"]).tests, {"rusty::layout", "rusty::tweens"})

    def test_a_crate_no_gpu_test_reaches_skips_them_and_says_so(self):
        with mock.patch.object(ci_plan.gate_plan.gate_gpu, "reached", return_value={"rusty-render"}):
            got = decided("crates/editor/src/lib.rs")
        self.assertIn("(package(=rusty) & not group(gpu*))", got["dev"])
        self.assertIn("skips rusty's GPU tests", got["report"])
        self.assertFalse(planned.parse(got["line"]).gpu)

    def test_a_shader_runs_what_draws_it_and_skips_the_crates_that_cannot_see_it(self):
        got = decided("engine/shaders/forward/bindings.wgsl")
        record = planned.parse(got["line"])
        self.assertEqual((record.crates, record.gpu), ({"rusty-render", "rusty-shadergen"}, True))
        self.assertIn("package(=rusty-dev)", got["dev"])
        self.assertIn("skips rusty-physics: ", got["report"])

    def test_every_crate_is_run_or_skipped_by_name(self):
        names = {p["name"] for p in ci_plan.gate_plan.metadata()}
        report = decided("crates/physics/src/world.rs")["report"].splitlines()
        self.assertEqual({l.split()[1].rstrip(":") for l in report}, names)

    def test_tooling_and_prose_run_no_engine_test(self):
        got = decided(".github/scripts/coder.py", "README.md")
        self.assertEqual((got["engine"], got["default"], got["dev"]), ("false", "", ""))
        self.assertEqual(planned.parse(got["line"]).kind, planned.NONE)

    def test_an_api_page_runs_the_crate_that_embeds_it_and_no_render_test(self):
        got = decided("docs/api/Streaming.md")
        self.assertIn("runs rusty-script: the diff changes it, or a page it reads", got["report"])
        self.assertIn("package(=rusty) ", got["dev"])
        self.assertNotIn("rusty-render", got["dev"])

    def test_a_file_read_by_tests_alone_runs_them_and_no_doctest(self):
        reader = ci_plan.gate_plan.gate_readers.Reader("tests/a.rs", "rusty", "a")
        p = ci_plan.Plan(readers=[reader], why={"tests/a.rs": "docs/x.md"})
        got = ci_plan.outputs(["docs/x.md"], p, ["rusty"], ci_plan.gate_run.current())
        self.assertEqual((got["engine"], got["dev"], got["doctests"]), ("true", "(package(=rusty) & test(/^a(::|$)/))", "false"))

    def test_what_is_unknown_or_unplaceable_runs_everything(self):
        with mock.patch.object(ci_plan.gate_plan, "metadata", return_value="cargo metadata failed: x\ny"):
            broken = decided("crates/editor/src/lib.rs")
        for got in (broken, decided("Cargo.lock"), decided(), ci_plan.decide(None, "")):
            self.assertEqual((got["engine"], got["default"], got["dev"], got["doctests"]), ("true", "", "", "true"))
            self.assertEqual(planned.parse(got["line"]).kind, planned.WHOLE, got["line"])


class Paths(unittest.TestCase):
    def test_a_pull_requests_files_are_the_verdicts(self):
        files = [{"filename": "b", "previous_filename": "a", "status": "renamed"}]
        self.assertEqual(ci_plan.pull_paths("o/r", "7", lambda path: files), ["b", "a"])

    def test_a_listing_that_failed_or_is_cut_is_unread(self):
        self.assertIsNone(ci_plan.pull_paths("o/r", "7", lambda path: None))
        full = [{"filename": str(n)} for n in range(100)]
        self.assertIsNone(ci_plan.pull_paths("o/r", "7", lambda path: full if int(path.rsplit("=", 1)[1]) <= 30 else []))

    def test_a_dispatchs_diff_holds_both_sides_of_a_move(self):
        with tempfile.TemporaryDirectory() as tmp:
            def git(*args: str) -> str:
                return subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *args], cwd=tmp, check=True,
                                      capture_output=True, text=True).stdout.strip()
            git("init", "-q")
            (Path(tmp) / "a é").write_text("text\n" * 20)
            git("add", ".")
            git("commit", "-qm", "a")
            base = git("rev-parse", "HEAD")
            git("mv", "a é", "b")
            git("commit", "-qm", "b")
            with mock.patch.object(ci_plan, "ROOT", Path(tmp)):
                quiet = lambda argv, **kw: subprocess.run(argv, **{**kw, "stderr": subprocess.DEVNULL} if "capture_output" not in kw else kw)
                self.assertEqual(sorted(ci_plan.diff_paths(base, quiet)), ["a é", "b"])
                self.assertIsNone(ci_plan.diff_paths("0" * 39 + "1", quiet))


if __name__ == "__main__":
    unittest.main()
