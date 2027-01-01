"""Shapes of the Lua API the chain has to read (`gate_lua.py`): where a name or a type hides."""

from __future__ import annotations

import unittest

import gate_lua

from .test_lua import API, APPLY, reached

CALL = "apply_sky(&decode(sky)?)"


class Forms(unittest.TestCase):
    def test_a_private_serde_form_is_followed_through_the_type_that_holds_it(self):
        held = 'struct Sky;\n#[derive(Deserialize)]\n#[serde(from = "Sky")]\npub struct Range { a: f32 }'
        api = APPLY.replace(CALL, "decode::<Range>(sky)")
        self.assertEqual(reached(api, crates__a__src__sky=held), {"sky"})

    def test_a_function_set_on_a_table_is_no_namespace(self):
        api = {API: 'fn r() { table.set("ApplySky", f); }\n', f"{gate_lua.API}mod.rs": ""}
        api[API] += 'fn q() { lua.globals().set("Lighting", table); }'
        self.assertEqual(gate_lua.namespaces(API, api), {"Lighting"})

    def test_names_registered_from_a_constant_list_are_read(self):
        api = APPLY.replace('put(table, "ApplySky",', "create_function(")
        api = 'const HALVES: [&str; 1] = ["ApplySky"];\n' + api
        self.assertEqual(reached(api), {"sky"})

    def test_an_op_called_through_a_re_export_is_followed(self):
        api = APPLY.replace(CALL, "sky_ops::delete_sky()")
        files = {"crates__edit__src__authoring__skies__library": "pub fn delete_sky() -> Sky { todo!() }"}
        self.assertEqual(reached("use rusty_edit::authoring::skies as sky_ops;\n" + api, **files), {"sky"})


if __name__ == "__main__":
    unittest.main()
