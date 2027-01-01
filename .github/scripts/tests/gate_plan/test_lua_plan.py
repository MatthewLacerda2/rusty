"""The Lua chain on today's repository: the change it was written for (#3323)."""

from __future__ import annotations

import unittest

import gate_lua
import gate_plan

from .test_workspace import CI, MEMBERS, SOURCES

SKY = "crates/snyder/src/sky/panorama/lights.rs"


def plan(new: str) -> gate_plan.Plan:
    """The plan of an edit that left `SKY` as `new`, today's text being the old side."""
    types = {SKY: gate_lua.changed(SOURCES[SKY], new)}
    return gate_plan.plan([SKY], MEMBERS, CI, sources=SOURCES, types={p: t for p, t in types.items() if t})


class Sky(unittest.TestCase):
    def test_a_field_added_to_sky_runs_the_test_that_applies_one_from_lua(self):
        p = plan(SOURCES[SKY].replace("    pub horizon: Vec3,", "    pub horizon: Vec3,\n    pub added: f32,"))
        self.assertIn("parity_authoring_ops::sky", p.modules["rusty"])

    def test_a_changed_private_helper_of_the_same_file_picks_no_more(self):
        new = SOURCES[SKY].replace("fn true_to_scale() -> f32 {\n    1.0", "fn true_to_scale() -> f32 {\n    2.0")
        self.assertNotEqual(new, SOURCES[SKY])
        self.assertEqual(plan(new), gate_plan.plan([SKY], MEMBERS, CI, sources=SOURCES))


if __name__ == "__main__":
    unittest.main()
