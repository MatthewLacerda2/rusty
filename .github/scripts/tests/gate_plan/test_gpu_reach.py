"""Which crates the root's GPU tests reach (`gate_gpu.py`), and that CI's plan runs them for those."""

from __future__ import annotations

import unittest

import gate_gpu
import gate_plan
from gate_plan import Uses

from .fixtures import CI
from .test_dependents import MEMBERS, SOURCES, USES, plan

LIB = """pub use rusty_draw as draw;
pub use rusty_game as game;
pub use rusty_log as log;
pub use rusty_nav as nav;
pub use rusty_tool as tool;
pub fn init() { log::init(); }"""
#: `game` is built from `nav`; nothing under `tests/gpu/` reaches `tool` or `log` until a test names it.
CRATES = {"rusty": Uses(frozenset({"rusty-draw", "rusty-game", "rusty-log", "rusty-nav", "rusty-tool"})),
          "rusty-draw": Uses(), "rusty-log": Uses(), "rusty-nav": Uses(), "rusty-tool": Uses(),
          "rusty-game": Uses(frozenset({"rusty-nav"}), frozenset({"rusty-tool"}))}
DRAW = {"rusty-draw"}


def reached(gpu: str, **more: str) -> set[str] | None:
    sources = {"src/lib.rs": LIB, "tests/main.rs": "mod gpu;", "tests/gpu/mod.rs": f"use rusty::draw::Frame;\n{gpu}",
               **{k.replace("__", "/") + ".rs": v for k, v in more.items()}}
    return gate_gpu.reached(sources, CRATES)


class Reached(unittest.TestCase):
    def test_a_named_crate_and_what_it_is_built_from(self):
        self.assertEqual(reached(""), DRAW)
        self.assertEqual(reached("use rusty::game::run;"), DRAW | {"rusty-game", "rusty-nav"})

    def test_every_way_of_naming_one(self):
        for text in ("fn f() { rusty::log::x() }", "use rusty_log::x;", "use rusty::{draw::{a, b}, log};",
                     "use rusty::{\n    log::{c, d},\n};", "fn f() { rusty::init() }"):
            with self.subTest(text=text):
                self.assertEqual(reached(text), DRAW | {"rusty-log"})

    def test_a_comment_and_a_string_name_nothing(self):
        self.assertEqual(reached('// rusty::log::x\nconst A: &str = "rusty_log rusty::tool::x";'), DRAW)

    def test_a_helper_is_followed_and_an_unused_one_is_not(self):
        helpers = {"tests__play": "use crate::deep::x;", "tests__deep__mod": "use rusty::log::x;",
                   "tests__other": "use rusty::tool::x;"}
        self.assertEqual(reached("use crate::{play, gpu::a};", **helpers), DRAW | {"rusty-log"})

    def test_a_binary_it_starts_is_followed(self):
        for start in ('engine_bin!("a-game")', 'Command::new(env!("CARGO_BIN_EXE_a-game"))'):
            with self.subTest(start=start):
                self.assertEqual(reached(start, src__bin__a_game="use rusty::game::run;"),
                                 DRAW | {"rusty-game", "rusty-nav"})

    def test_a_gpu_test_outside_the_folder_counts(self):
        self.assertEqual(reached("", tests__export="use rusty::log::x;\nfn gpu_a() {}"), DRAW | {"rusty-log"})

    def test_what_cannot_be_followed_is_unknown(self):
        for text in ("use rusty::*;", "use rusty as engine;", "use rusty::unheard::x;", "use crate::gone::x;",
                     'engine_bin!("gone")', "engine_bin!(name)"):
            with self.subTest(text=text):
                self.assertIsNone(reached(text))
        self.assertIsNone(gate_gpu.reached({"src/lib.rs": LIB, "tests/a.rs": "use rusty::draw::x;"}, CRATES))


class Planned(unittest.TestCase):
    def skips(self, crate: str, gpu: str = "") -> bool:
        members = {"": "rusty", **{f"crates/{n.removeprefix('rusty-')}": n for n in CRATES if n != "rusty"}}
        sources = {"src/lib.rs": LIB, "tests/gpu/mod.rs": f"use rusty::draw::Frame;\n{gpu}"}
        return gate_plan.plan([f"crates/{crate}/src/lib.rs"], members, CI, sources=sources, uses=CRATES).root_skips_gpu

    def test_a_crate_nothing_there_reaches_does_not_run_them(self):
        self.assertTrue(self.skips("tool"))
        self.assertFalse(self.skips("draw"))
        self.assertFalse(self.skips("tool", "use rusty::tool::x;"))

    def test_what_is_unknown_runs_them(self):
        self.assertFalse(self.skips("tool", "use rusty::*;"))


class Workspace(unittest.TestCase):
    def test_the_harness_the_scripts_and_what_the_test_games_run_run_them(self):
        for crate in ("dev", "script", "edit", "app", "ai", "navigation", "preview", "render", "physics"):
            with self.subTest(crate=crate):
                p = plan(f"crates/{crate}/src/lib.rs")
                self.assertIsNone(p.fallback)
                self.assertFalse(p.root_skips_gpu)

    def test_every_name_is_followed(self):
        named = gate_gpu.names(SOURCES, set(MEMBERS.values()))
        self.assertLessEqual({"rusty-dev", "rusty-edit", "rusty-editor", "rusty-render", "rusty-script"}, named or set())
        self.assertNotIn("rusty-zimmer", named)  # reached through the games' scripts, not named
        self.assertIn("rusty-zimmer", gate_gpu.reached(SOURCES, USES))


if __name__ == "__main__":
    unittest.main()
