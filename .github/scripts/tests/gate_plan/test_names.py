"""Which files name a changed one (`gate_names.py`)."""

from __future__ import annotations

import unittest

import gate_names

from .test_workspace import plan as today

MEMBERS = {"": "rusty", "crates/a": "rusty-a", "crates/b": "rusty-b", "crates/script": "rusty-script"}
CHANGED = "crates/a/src/live/wake.rs"
SOURCE = "pub struct WakeState;\npub fn wake_all() {}\npub fn ready() {}\npub(crate) const LIMIT: u32 = 1;\nfn hidden_one() {}"


def namers(text: str, user: str = "crates/b/src/user.rs", changed: str = CHANGED, source: str = SOURCE, **more: str) -> set[str]:
    sources = {changed: source, user: text, **more}
    return gate_names.Names(MEMBERS, sources).namers(changed)[0] - set(more)


class Said(unittest.TestCase):
    USER = {"crates/b/src/user.rs"}

    def test_a_type_a_constant_and_a_called_or_imported_function_are_uses(self):
        for text in ("fn f(w: WakeState) {}", "const M: u32 = LIMIT;", "fn f() { wake_all(); }", "fn f(x: X) { x.ready(); }",
                     "use a::live::{other, wake_all};", "use a::wake_all as w;"):
            with self.subTest(text=text):
                self.assertEqual(namers(text), self.USER)

    def test_a_field_a_private_item_a_comment_and_a_string_are_not(self):
        for text in ("struct S { ready: bool }", "fn f() { let s = S { a, ready }; }", "fn f() { hidden_one(); }",
                     "// WakeState\nfn f() {}", 'const S: &str = "WakeState";', "fn f(w: WakeStates) {}"):
            with self.subTest(text=text):
                self.assertEqual(namers(text), set())

    def test_a_name_two_files_define_counts_only_through_the_module(self):
        other = {"crates/b/src/other.rs": "pub struct WakeState;"}
        source = "pub struct WakeState;"
        self.assertEqual(namers("fn f(w: WakeState) {}", source=source, **other), set())
        near = "crates/a/src/live/near.rs"
        self.assertEqual(namers("use super::wake::WakeState;", near, source=source, **other), {near})

    def test_a_name_most_files_say_is_wide_and_its_users_are_left_out(self):
        users = {f"crates/b/src/u{n}.rs": "fn f(w: WakeState) {}" for n in range(gate_names.WIDEST + 1)}
        found, wide = gate_names.Names(MEMBERS, {CHANGED: SOURCE, "tests/x.rs": "fn f() { wake_all(); }", **users}).namers(CHANGED)
        self.assertEqual((found, wide), ({"tests/x.rs"}, ["WakeState"]))


class Across(unittest.TestCase):
    """A name another file defines too, used from another crate."""

    OTHER = {"crates/b/src/other.rs": "pub fn wake_all() {}"}
    SOURCE = "pub fn wake_all() {}"

    def found(self, text: str, changed: str = CHANGED, source: str = SOURCE) -> bool:
        return bool(namers(text, changed=changed, source=source, **self.OTHER))

    def test_a_path_through_the_crate_or_the_engines_name_for_it_is_a_use(self):
        for text in ("use rusty_a::live::wake::wake_all;", "fn f() { rusty::a::live::wake::wake_all(); }", "use rusty::a::live::wake;",
                     "use rusty::a;\nfn f() { a::live::wake::wake_all(); }", "use rusty::a::live as l;\nfn f() { l::wake::wake_all(); }",
                     "use rusty_a::{x, live::{wake_all, y}};", "use rusty_a::wake_all;", "use rusty_a::live::*;\nfn f() { wake_all(); }"):
            with self.subTest(text=text):
                self.assertTrue(self.found(text))

    def test_a_module_imported_as_self_is_followed(self):
        folder = "crates/a/src/live/mod.rs"
        for text in ("use rusty::a::live::{self, Other};\nfn f() { live::wake_all(); }", "use rusty_a::{live::{self}};\nfn f() { live::wake_all(); }",
                     "use rusty::a::live::{self as l};\nfn f() { l::wake_all(); }"):
            with self.subTest(text=text):
                self.assertTrue(self.found(text, folder))
        self.assertFalse(self.found("use rusty::a::live::{self, Other};\nfn f() { live::hush(); }", folder))

    def test_todays_recorder_and_ranking_run_the_tests_that_import_their_module_so(self):
        self.assertIn("demo_replay", today("crates/dev/src/demo/mod.rs").modules["rusty"])
        self.assertIn("api::environment_query", today("crates/ai/src/query/rank.rs").modules["rusty-script"])

    def test_another_path_to_the_name_is_not(self):
        for text in ("use rusty_b::live::wake::wake_all;", "use rusty_a::sleep::wake_all;", "use rusty_a::live::other;",
                     "use rusty::a::live;", "use rusty_a::live::*;", "fn f() { wake_all(); }"):
            with self.subTest(text=text):
                self.assertFalse(self.found(text))

    def test_a_folders_own_file_is_reached_by_its_items_alone(self):
        folder = "crates/a/src/live/mod.rs"
        self.assertTrue(self.found("use rusty_a::live::wake_all;", folder))
        self.assertFalse(self.found("use rusty_a::live::wake::other;", folder))

    def test_a_name_only_it_defines_needs_no_path(self):
        self.assertEqual(namers("use rusty_a::live::wake::later;", source="pub fn hush_now() {}"), set())

    def test_todays_widely_used_capture_runs_the_smoke_set(self):
        for path in ("crates/dev/src/screenshot.rs", "crates/test-support/src/temp.rs"):
            self.assertIn("from other crates", today(path).smoke)


class Aliased(unittest.TestCase):
    """A module a second crate names again as its own (`pub use rusty_a::live::wake`)."""

    SOURCE = "pub fn take() {}"

    def found(self, again: str, user: str, at: str = "crates/b/src/kit/mod.rs") -> bool:
        other = {"crates/b/src/other.rs": "pub fn take() {}", at: again}
        return "crates/b/src/user.rs" in gate_names.Names(
            MEMBERS, {CHANGED: self.SOURCE, "crates/b/src/user.rs": user, **other}).namers(CHANGED)[0]

    def test_a_path_through_the_second_name_is_a_use(self):
        for again, user in (("pub(crate) use rusty_a::live::wake;", "fn f() { crate::kit::wake::take(); }"),
                            ("pub use rusty_a::{x, live::{wake, y}};", "use crate::kit::wake::take;"),
                            ("pub(crate) use rusty_a::live::*;", "use crate::kit::wake;"),
                            ("pub(crate) use rusty_a::live;", "use crate::kit::live::wake::take;"),
                            ("pub use rusty_a::live::wake as up;", "use crate::kit::up::take;")):
            with self.subTest(again=again):
                self.assertTrue(self.found(again, user))

    def test_another_path_or_a_private_use_is_not(self):
        for again, user in (("use rusty_a::live::wake;", "use crate::kit::wake::take;"),
                            ("pub use rusty_a::live::wake;", "use crate::other::take;"),
                            ("pub use rusty_a::live::sleep;", "use crate::kit::wake::take;")):
            with self.subTest(again=again):
                self.assertFalse(self.found(again, user))

    def test_todays_gpu_base_runs_the_renderers_tests_that_go_through_it(self):
        plan = today("crates/gpu/src/kept.rs")
        self.assertIn("rusty-gpu", plan.crates)
        self.assertIn("passes::hiz::pyramid", plan.modules["rusty-render"])  # `crate::gpu::kept::Kept`
        self.assertIn("effects::tests", plan.modules["rusty-uidraw"])


class Left(unittest.TestCase):
    """The tests a module left behind in the crate that names it again."""

    AT = "crates/b/src/kit/mod.rs"

    def folders(self, again: str, *more: str, at: str = AT, changed: str = CHANGED) -> list[str]:
        return gate_names.Names(MEMBERS, {changed: "pub fn take() {}", at: again, **dict.fromkeys(more, "")}).folders(changed)

    def test_the_folder_that_names_the_module_again_is_its_place_or_a_nearer_one_it_kept(self):
        glob = "pub(crate) use rusty_a::live::*;"
        self.assertEqual(self.folders(glob), ["crates/b/src/kit/"])
        self.assertEqual(self.folders("pub use rusty_a::live;"), ["crates/b/src/kit/"])
        self.assertEqual(self.folders("pub use rusty_a::*;", "crates/b/src/kit/live/left_tests.rs"), ["crates/b/src/kit/live/"])
        self.assertEqual(self.folders(glob, changed="crates/a/src/live/mod.rs"), ["crates/b/src/kit/"])

    def test_a_private_use_another_module_and_a_crates_root_are_no_place(self):
        for again, at in (("use rusty_a::live::*;", self.AT), ("pub use rusty_a::sleep::*;", self.AT),
                          ("pub use rusty_a::live;", "crates/b/src/lib.rs"), ("pub use rusty_a as a;", "src/lib.rs")):
            with self.subTest(again=again, at=at):
                self.assertEqual(self.folders(again, at=at), [])

    def test_todays_gpu_base_runs_the_tests_it_left_in_the_renderer(self):
        textures = {"gpu::textures::mips_gpu_tests", "gpu::textures::hdr_gpu_tests", "gpu::textures::compressed_gpu_tests"}
        for path, runs in (("crates/gpu/src/textures/mips/blit.rs", textures), ("crates/gpu/src/textures/kind_watch.rs", textures),
                           ("crates/gpu/src/textures/sampler.rs", textures), ("crates/gpu/src/staging.rs", textures),
                           ("engine/shaders/mips.wgsl", textures), ("crates/gpu/src/timing/readback.rs", {"timing"})):
            with self.subTest(path=path):
                self.assertLessEqual(runs, set(today(path).modules["rusty-render"]))
        self.assertIn("textures::mips", today("engine/shaders/mips.wgsl").modules["rusty-gpu"])

    def test_todays_ui_drawing_runs_the_tests_it_left_in_the_renderer(self):
        for path in ("crates/uidraw/src/text/atlas.rs", "crates/uidraw/src/custom/uniforms.rs", "crates/uidraw/src/kept/meshes.rs"):
            with self.subTest(path=path):
                self.assertIn("ui", today(path).modules["rusty-render"])

    def test_todays_rays_run_the_tests_they_left_in_the_renderer(self):
        for path in ("crates/rays/src/hardware/worn.rs", "crates/rays/src/tree/moving.rs", "crates/rays/src/gpu/place.rs", "engine/shaders/rt/probe.wgsl"):
            with self.subTest(path=path):
                self.assertTrue([m for m in today(path).modules["rusty-render"] if m.startswith("rays")])

    def test_todays_image_based_lighting_runs_the_tests_it_left_in_the_renderer(self):
        for path, runs in (("crates/ibl/src/realtime/refresh.rs", "ibl::realtime"), ("crates/ibl/src/sky_cube/gpu.rs", "ibl::sky_cube"),
                           ("crates/ibl/src/upload.rs", "ibl::rebaked_gpu_tests"), ("engine/shaders/ibl/probe_capture.wgsl", "ibl::realtime")):
            with self.subTest(path=path):
                self.assertIn(runs, today(path).modules["rusty-render"])

    def test_todays_post_chain_runs_the_tests_it_left_in_the_renderer(self):
        for path, runs in (("depth_of_field/mod.rs", "depth_of_field"), ("motion_blur/effect.rs", "motion_blur"), ("list.rs", "")):
            with self.subTest(path=path):
                self.assertTrue([m for m in today(f"crates/postfx/src/effects/{path}").modules["rusty-render"] if m.startswith(f"postfx::effects::{runs}")])


class Reached(unittest.TestCase):
    def test_a_script_calling_a_function_the_api_registers_is_a_user(self):
        api, user = "crates/script/src/api/graphics/shadows.rs", "tests/graphics.rs"
        source = 'fn r() { method("SetShadowDistance", 1); }'
        for text, found in (('fn t() { run("Graphics.SetShadowDistance(60)"); }', {user}),
                            ('fn t() { run("Graphics.SetShadowDistances(60)"); }', set()),
                            ("fn t() {} // Graphics.SetShadowDistance(60)", set())):
            with self.subTest(text=text):
                self.assertEqual(namers(text, user, api, source), found)

    def test_a_test_that_starts_a_binary_is_a_user_of_its_files(self):
        for binary, runs in (("rusty", {"tests/help.rs"}), ("play", set())):
            self.assertEqual(namers(f'fn t() {{ engine_bin!("{binary}"); }}', "tests/help.rs", "src/main.rs", "fn main() {}"), runs)
        for changed in ("src/bin/session_mcp.rs", "src/bin/session_mcp/tools.rs"):
            for text, found in (('fn t() { engine_bin!("session-mcp"); }', {"tests/mcp.rs"}), ('fn t() { engine_bin!("play"); }', set())):
                with self.subTest(changed=changed, text=text):
                    self.assertEqual(namers(text, "tests/mcp.rs", changed, "fn main() {}"), found)


if __name__ == "__main__":
    unittest.main()
