"""The plan on today's repository: the diffs it is judged by, and every reader covered."""

from __future__ import annotations

import re
import unittest

import gate_plan
import gate_readers
import gate_run

from .fixtures import CI, RECIPES

ROOT = gate_plan.ROOT
MEMBERS = {"": "rusty", **{m.parent.relative_to(ROOT).as_posix(): re.search(
    r'^name = "([^"]+)"', m.read_text(), re.M)[1] for m in ROOT.glob("crates/*/Cargo.toml")}}
SOURCES = gate_readers.load(ROOT, MEMBERS)
DOCS = [p.relative_to(ROOT).as_posix() for p in (ROOT / "docs/api").glob("*.md")]
DOCS += ["docs/game-agent.md", "crates/core/src/project/game_claude.md"]


def plan(*paths: str) -> gate_plan.Plan:
    return gate_plan.plan(list(paths), MEMBERS, CI, sources=SOURCES)


def covered(p: gate_plan.Plan, file: str) -> bool:
    if p.fallback:
        return True
    directory = max((d for d in MEMBERS if not d or file.startswith(d + "/")), key=len)
    module = gate_readers.module_of(file, directory, SOURCES)
    return MEMBERS[directory] in p.crates or any(
        r.module and r.crate == MEMBERS[directory] and f"{module}::".startswith(f"{r.module}::") for r in p.readers)


class Diffs(unittest.TestCase):
    """A leaf crate, a crate `render` uses, the docs, a manifest and Markdown alone."""

    def test_a_crate_change_runs_that_crate_and_no_render_test(self):
        for path, crate, guards in (("crates/navigation/src/lib.rs", "rusty-navigation", []),
                                    ("crates/scene/src/lib.rs", "rusty-scene", ["scene_format"])):
            with self.subTest(path=path):
                p = plan(path)
                self.assertEqual((p.fallback, p.crates, [r.module for r in p.readers]), (None, [crate], guards))
                self.assertNotIn("render", gate_run.picked(p))

    def test_an_api_page_runs_its_readers_and_no_render_test(self):
        p = plan("docs/api/Streaming.md")
        self.assertIsNone(p.fallback)
        self.assertIn("test(/^api_doc_drift(::|$)/)", gate_run.picked(p))
        self.assertNotIn("rusty-render", gate_run.picked(p))

    def test_the_graphics_page_runs_the_root_test_that_reads_it_through_the_renderer(self):
        self.assertIn("test(/^post_effect_layers(::|$)/)", gate_run.picked(plan("docs/api/Graphics.md")))

    def test_a_round_on_a_namespace_and_its_docs_runs_no_gpu_test_of_the_root(self):
        p = plan("crates/core/src/project/game_claude.md", "crates/script/src/api/ai_perception.rs",
                 "docs/api/AIPerception.md", "tests/perception/mod.rs", "tests/perception/radial.rs")
        self.assertIsNone(p.fallback)
        self.assertEqual(p.crates, ["rusty-core", "rusty-script"])
        self.assertIn("perception", {r.module for r in p.readers})
        self.assertFalse([r for r in p.readers if (r.module or "").startswith("gpu")])

    def test_a_manifest_runs_everything_and_prose_runs_the_quick_gates(self):
        self.assertIn("manifest", plan("crates/navigation/Cargo.toml").fallback)
        self.assertEqual([n for n, _ in gate_run.steps(plan("docs/testing.md", "README.md"), RECIPES)],
                         ["quick-gates"])


class Covered(unittest.TestCase):
    def test_every_file_reading_a_code_read_page_is_in_that_pages_plan(self):
        for doc in DOCS:
            # Found independently of `gate_readers`: any line of code holding the path, or
            # (for a single file) its name.
            name = doc if doc.startswith("docs/api/") else doc.rsplit("/", 1)[1]
            reads = [f for f, text in SOURCES.items()
                     if name in text and any(name in line and '"' in line and not line.lstrip().startswith("//")
                            for line in text.splitlines())]
            p = plan(doc)
            for file in reads:
                with self.subTest(doc=doc, file=file):
                    self.assertTrue(covered(p, file))
            self.assertTrue(p.fallback or p.readers, doc)


if __name__ == "__main__":
    unittest.main()
