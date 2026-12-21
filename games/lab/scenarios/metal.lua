-- A metal sphere and a rough metal panel under a bright reflection probe: both pick
-- up the probe, neither is black.

Harness.Step(2)
Camera.SetPosition(44.5, 1.6, -3.5)
Camera.SetYaw(math.deg(math.atan(2.0, 4.5)))
Camera.SetPitch(-5)
Camera.ResetHistory()
if not Harness.Render() then
    Harness.Log("skipped: no GPU adapter")
    return
end
Harness.Screenshot("cache/test/shots/metal_view.png")
local function luma(x, y, w, h)
    local r, g, b = Harness.Mean(x, y, w, h)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b
end
local sx, sy = Camera.WorldToScreen(49.0, 1.0, -1.5)
local sphere = luma(math.floor(sx) - 25, math.floor(720 - sy) - 25, 50, 50)
local px, py = Camera.WorldToScreen(49.0, 1.5, 3.0)
local panel = luma(math.floor(px) - 10, math.floor(720 - py) - 10, 20, 20)
Harness.Log(string.format("sphere %.1f, panel %.1f", sphere, panel))
Harness.Expect(sphere > 30, "the steel sphere reflects the probe")
Harness.Expect(panel > 30, "the brushed panel reflects the probe")
