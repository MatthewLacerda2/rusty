-- A metal sphere and a rough metal panel under a bright reflection probe, in a room whose
-- walls are saturated green (no sky or lamp in the lab is): with SSR off for this room the
-- probe is all the metals reflect, so they must show its green, and a missing probe shows
-- grey or black.

Harness.Step(2)
Scene.SetActive(Scene.FindEntityByName("MirrorView"), false)
Scene.SetActive(Scene.FindChild(Scene.FindEntityByName("Viewpoints"), "MetalView"), true)
Camera.SetPosition(44.5, 1.6, -3.5)
Camera.SetYaw(math.deg(math.atan(2.0, 4.5)))
Camera.SetPitch(-5)
Camera.ResetHistory()
if not Harness.Render() then
    Harness.Log("skipped: no GPU adapter")
    return
end
Harness.Screenshot("cache/test/shots/metal_view.png")
local function patch(x, y, z, half)
    local sx, sy = Camera.WorldToScreen(x, y, z)
    return Harness.Mean(math.floor(sx) - half, math.floor(720 - sy) - half, 2 * half, 2 * half)
end
local sr, sg, sb = patch(49.0, 1.0, -1.5, 25)
local pr, pg, pb = patch(49.0, 1.5, 3.0, 10)
local function green(r, g, b) return g > 1.3 * r and g > 1.3 * b end
Harness.Log(string.format("sphere rgb %.0f/%.0f/%.0f, panel rgb %.0f/%.0f/%.0f", sr, sg, sb, pr, pg, pb))
-- lavapipe: sphere 112/235/124, panel 148/233/152.
Harness.Expect(green(sr, sg, sb) and sg > 30, "the steel sphere shows the probe's green")
Harness.Expect(green(pr, pg, pb) and pg > 30, "the brushed panel shows the probe's green")
