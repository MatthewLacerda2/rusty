"""The chain from a changed type to the tests that reach it through Lua (`gate_lua.py`)."""

from __future__ import annotations

import unittest
from unittest import mock

import gate_config
import gate_lua
import gate_names

MEMBERS = {"": "rusty", "crates/a": "rusty-a", "crates/b": "rusty-b", "crates/edit": "rusty-edit",
           "crates/script": "rusty-script"}
HOME = "crates/a/src/sky.rs"
API = "crates/script/src/api/lighting.rs"
OP = "crates/edit/src/authoring/sky.rs"
SKY = "#[derive(Deserialize)]\npub struct Sky { pub gain: f32 }"
APPLY = '''fn register_apply(lua: &Lua, table: &Table) -> Reg {
    put(table, "ApplySky", lua.create_function(|_, sky: Value| Ok(apply_sky(&decode(sky)?))))
}
pub fn register(lua: &Lua) -> Reg { register_apply(lua, &table)?; lua.globals().set("Lighting", table) }'''
TEST = '#[test]\nfn t() { run("Lighting.ApplySky(SKY)"); }'


def reached(api: str = APPLY, test: str = TEST, **more: str) -> set[str] | None:
    sources = {HOME: SKY, API: api, OP: "pub fn apply_sky(sky: &Sky) {}", "tests/main.rs": "mod sky;",
               "tests/sky.rs": test, **{k.replace("__", "/") + ".rs": v for k, v in more.items()}}
    found = gate_lua.tests(HOME, {"Sky"}, gate_names.Names(MEMBERS, sources))
    return None if found is None else {r.module for r in found}


class Chain(unittest.TestCase):
    def test_a_test_that_calls_what_reaches_the_type_through_an_op_runs(self):
        self.assertEqual(reached(), {"sky"})

    def test_another_name_namespace_or_no_test_code_does_not(self):
        for test in ('#[test]\nfn t() { run("Lighting.GetSky()"); }', '#[test]\nfn t() { run("Audio.ApplySky(x)"); }',
                     "#[test]\nfn t() {} // Lighting.ApplySky(SKY)", 'const E: &str = "Lighting.ApplySky: bad";'):
            with self.subTest(test=test):
                self.assertEqual(reached(test=test), set())

    def test_a_string_of_a_production_file_is_no_call(self):
        message = 'const E: &str = "Lighting.ApplySky(x)";\n#[test]\nfn t() {}'
        self.assertEqual(reached(test="", crates__a__src__warn=message.replace("\n#[test]", "\n#[cfg(test)]\nmod tests {}\n#[test]")), set())

    def test_a_built_name_runs_its_namespaces_callers(self):
        for put in ('put(table, &format!("SetSky{name}Color"), f)', "put(table, name, f)",
                    'register_named!(lua, table, "Kind")'):
            api = APPLY.replace('put(table, "ApplySky",', put + "; let _: Sky; (")
            macro = "macro_rules! register_named { () => {} }"
            with self.subTest(put=put):
                self.assertEqual(reached(api, '#[test]\nfn t() { run("Lighting.Other()"); }',
                                         crates__script__src__api__named=macro), {"sky"})

    def test_a_function_that_registers_nothing_is_followed_to_its_caller(self):
        api = APPLY.replace("apply_sky(&decode(sky)?)", "read_sky(sky)") + "\nfn read_sky(v: Value) -> Sky { v }"
        self.assertEqual(reached(api), {"sky"})

    def test_a_folders_file_takes_the_namespace_its_folder_or_caller_sets(self):
        child = "crates__script__src__api__sky__apply"
        for parent in ("crates__script__src__api__sky__mod", "crates__script__src__api__scene"):
            files = {child: APPLY.split("\npub fn")[0],
                     parent: 'fn r() { apply::register_apply(); lua.globals().set("Lighting", t) }'}
            with self.subTest(parent=parent):
                self.assertEqual(reached("", **files), {"sky"})
                self.assertEqual(reached("", '#[test]\nfn t() { run("Audio.ApplySky(x)"); }', **files), set())


class Types(unittest.TestCase):
    def test_a_changed_declaration_is_a_changed_type_and_a_body_or_a_comment_is_not(self):
        old = "/// A sky.\npub struct Sky { pub gain: f32 }\nfn helper() -> f32 { 1.0 }"
        for new, found in ((old.replace("gain: f32", "gain: f32, pub moon: f32"), {"Sky"}),
                           (old.replace("pub struct", '#[serde(rename_all = "snake_case")]\npub struct'), {"Sky"}),
                           (old.replace("1.0", "2.0").replace("A sky", "The sky"), set())):
            with self.subTest(new=new):
                self.assertEqual(gate_lua.changed(old, new), found)
        self.assertEqual(gate_lua.changed(None, old), {"Sky"})  # a new file, a type moved into it
        self.assertEqual(gate_lua.changed(old, None), set())

    def test_each_changed_source_is_read_on_both_sides(self):
        with mock.patch.object(gate_config, "sides", return_value=("struct A;", "struct A(u8);")):
            self.assertEqual(gate_lua.changes(["a/src/x.rs", "a/src/x_tests.rs", "README.md"]), {"a/src/x.rs": {"A"}})

    def test_a_serde_type_holding_it_is_changed_with_it(self):
        outer = "#[derive(Serialize)]\npub struct Bake { sky: Sky }"
        api = APPLY.replace("apply_sky(&decode(sky)?)", "decode::<Bake>(sky)")
        self.assertEqual(reached(api, crates__a__src__bake=outer), {"sky"})
        self.assertEqual(reached(api, crates__a__src__bake=outer.replace("Serialize", "Debug")), set())

    def test_a_private_type_or_another_of_the_same_name_is_not_followed(self):
        other = "pub struct Sky;"
        self.assertEqual(reached(crates__b__src__sky=other), set())
        api = "use rusty_a::sky::Sky;\n" + APPLY.replace("apply_sky(&decode(sky)?)", "decode::<Sky>(sky)")
        self.assertEqual(reached(api, crates__b__src__sky=other), {"sky"})
        self.assertFalse(gate_lua.seen_outside(HOME, "Sky", "struct Sky;"))
        self.assertTrue(gate_lua.seen_outside(API, "Sky", "struct Sky;"))

    def test_a_type_most_of_the_api_reaches_is_not_followed(self):
        many = {f"crates__script__src__api__n{n}": "fn f(s: Sky) {}" for n in range(gate_lua.WIDEST + 1)}
        self.assertEqual(reached(**many), set())


if __name__ == "__main__":
    unittest.main()
