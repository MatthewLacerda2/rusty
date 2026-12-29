"""Which files name a changed one (`gate_names.py`)."""

from __future__ import annotations

import unittest

import gate_names

MEMBERS = {"": "rusty", "crates/a": "a", "crates/b": "b", "crates/script": "rusty-script"}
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
        for changed in ("src/bin/session_mcp.rs", "src/bin/session_mcp/tools.rs"):
            for text, found in (('fn t() { engine_bin!("session-mcp"); }', {"tests/mcp.rs"}), ('fn t() { engine_bin!("play"); }', set())):
                with self.subTest(changed=changed, text=text):
                    self.assertEqual(namers(text, "tests/mcp.rs", changed, "fn main() {}"), found)


if __name__ == "__main__":
    unittest.main()
