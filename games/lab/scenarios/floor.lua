-- A glossy floor with a roughness map, seen directly and in a mirror panel, at a
-- fixed exposure: the floor in the mirror is the floor, not a darker or lighter one.

Harness.Step(2)
local W, H = 1280, 720 -- the harness's default Game view
local function patch(x, y, z, r)
    local sx, sy = Camera.WorldToScreen(x, y, z)
    local px, py = math.floor(sx), math.floor(H - sy)
    local r8, g8, b8 = Harness.Mean(px - r, py - r, 2 * r, 2 * r)
    return 0.2126 * r8 + 0.7152 * g8 + 0.0722 * b8
end
Camera.SetPosition(27.5, 1.2, 0)
Camera.SetYaw(180)
Camera.SetPitch(-15)
Camera.ResetHistory()
if not Harness.Render() then
    Harness.Log("skipped: no GPU adapter")
    return
end
Harness.Expect(Graphics.GetExposureMode() == "Fixed", "the exposure is fixed")
Harness.Screenshot("cache/test/shots/floor_view.png")

local function luma(x, y, w, h)
    local r, g, b = Harness.Mean(x, y, w, h)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b
end
-- The panel's foot reflects the floor in front of it (the band over row 300); the same
-- floor is seen directly below the panel (the band over row 440).
local reflected = luma(560, 290, 160, 40)
local direct = luma(560, 420, 160, 40)
Harness.Log(string.format("floor in the mirror %.1f, seen directly %.1f", reflected, direct))
Harness.Expect(direct > 60, "the floor seen directly is lit")
Harness.Expect(math.abs(reflected / direct - 1) < 0.15,
    string.format("the floor in the mirror (%.1f) matches the floor seen directly (%.1f) within 15%%", reflected, direct))
