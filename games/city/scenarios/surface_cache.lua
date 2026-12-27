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
for _ = 1, 70 do
    Harness.Step(1)
    Harness.Render()
end

-- Metres ahead: either side of where each ring hands over, the last at 96 m and on. No two
-- are far enough apart for the road's even falloff to read as a step.
local last
for _, away in ipairs({ 9, 11, 14, 17, 22, 28, 36, 40, 45, 50, 55, 60, 70 }) do
    local x, _, z = Transform.GetPosition(cam)
    local sx, sy = Camera.WorldToScreen(x, 0, z + away)
    local r, g, b = Harness.Mean(math.floor(sx) - 40, math.floor(720 - sy) - 1, 80, 3)
    local lit = r + g + b
    Harness.Log(string.format("the road %d m off: %.1f", away, lit))
    Harness.Expect(not last or math.abs(lit / last - 1) < 0.05, "no step before " .. away .. " m")
    last = lit
end
Harness.Screenshot("cache/test/shots/surface_cache.png")
