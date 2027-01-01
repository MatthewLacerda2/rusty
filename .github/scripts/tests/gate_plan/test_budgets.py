"""A file doing work a still scene's budget counts runs that budget (#3370's review, #3372)."""

from __future__ import annotations

import unittest

import gate_modules

from .test_workspace import SOURCES, plan

#: Each source, the budget that counts its work, and the count that budget holds.
COUNTED = {
    "crates/app/src/systems/animate/mod.rs": ("gpu::stills::tick", "poses_sampled"),
    "crates/scene/src/skeleton/palette.rs": ("gpu::stills::tick", "skin_palettes_built"),
    "crates/render/src/passes/shadows/sweeps.rs": ("gpu::stills::scene", "texture_copies"),
    "crates/render/src/postfx/effects/surface_cache/run.rs": ("gpu::stills::rays", "surface_cache_rays"),
}
BUDGETS = "tests/gpu/stills/budgets.rs"


class Budgets(unittest.TestCase):
    def test_each_source_runs_the_budget_that_counts_it(self):
        for path, (module, count) in COUNTED.items():
            with self.subTest(path=path):
                self.assertIn(path, SOURCES)
                self.assertIn(module, plan(path).modules["rusty"])
                # A tick's budget is in its own file; a frame's in `budgets.rs`, nonzero.
                held = SOURCES["tests/gpu/stills/tick.rs" if module.endswith("tick") else BUDGETS]
                self.assertRegex(held, rf'"{count}", [1-9]|{count}: [1-9]')

    def test_the_smoke_set_holds_every_still_budget(self):
        smoke = {module for _, module, _ in gate_modules.SMOKE}
        self.assertLessEqual({"gpu::stills::scene", "gpu::stills::tick", "gpu::stills::rays"}, smoke)

    def test_a_source_that_counts_nothing_runs_none(self):
        modules = plan("crates/navigation/src/astar.rs").modules.get("rusty", [])
        self.assertFalse([m for m in modules if m.startswith("gpu::stills")])


if __name__ == "__main__":
    unittest.main()
