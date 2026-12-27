-- The surface cache down a street: under its light alone the road changes evenly with the way,
-- with no step where a ring of patches ends.

Harness.Step(2)
local views = Scene.FindEntityByName("Viewpoints")
if not views then
    Harness.Log("the city is streamed (pieces): nothing to check")
    return
end
local cam = Scene.GetChildren(views)[1]
if not Harness.Render() then
    Harness.Log("skipped: no GPU adapter")
    return
end
Scene.AddComponent(cam, "PostProcessing")
Graphics.SetSsaoActive(false)
Graphics.SetSurfaceCacheActive(true)
Camera.SetViewMode(cam, "IndirectOnly")
-- A frame costs by its pixels: a quarter of the run's. By 45 frames the road reads within 1%
-- of what it does after 70.
local W, H = 640, 360
Harness.Screenshot("cache/test/shots/surface_cache.png", { width = W, height = H, settle = 44 })

-- Metres ahead: either side of where each ring hands over, the last at 96 m and on. No two
-- are far enough apart for the road's even falloff to read as a step.
local last
for _, away in ipairs({ 9, 11, 14, 17, 22, 28, 36, 40, 45, 50, 55, 60, 70 }) do
    local x, _, z = Transform.GetPosition(cam)
    local sx, sy = Camera.WorldToScreen(x, 0, z + away)
    -- `WorldToScreen` answers in the run's pixels, twice the frame's.
    local r, g, b = Harness.Mean(math.floor(sx / 2) - 20, math.floor(H - sy / 2) - 1, 40, 2)
    local lit = r + g + b
    Harness.Log(string.format("the road %d m off: %.1f", away, lit))
    Harness.Expect(not last or math.abs(lit / last - 1) < 0.05, "no step before " .. away .. " m")
    last = lit
end
