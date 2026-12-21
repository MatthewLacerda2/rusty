-- One sun reaches the open-roofed room: a pillar's shadow, near and far, is darker than
-- the floor beside it, and a point lamp's floor darkens when the lamp is off.

Harness.Step(2)
Scene.SetActive(Scene.FindEntityByName("MirrorView"), false)
Scene.SetActive(Scene.FindChild(Scene.FindEntityByName("Viewpoints"), "LampsView"), true)
Camera.SetPosition(92.0, 1.6, 0)
Camera.SetYaw(0)
Camera.SetPitch(-15)
Camera.ResetHistory()
if not Harness.Render() then
    Harness.Log("skipped: no GPU adapter")
    return
end
Harness.Screenshot("cache/test/shots/lamps_view.png")

local function floor_luma(x, z, half)
    local sx, sy = Camera.WorldToScreen(x, 0, z)
    local r, g, b = Harness.Mean(math.floor(sx) - half, math.floor(720 - sy) - half, 2 * half, 2 * half)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b
end
-- A pillar (3 m tall) at (px, 0) throws its shadow along the light's ground track.
local sun = Scene.FindEntityByName("Daylight")
local dx, dy, dz = Transform.TransformDirection(sun, 0, 0, 1)
local reach = 3 / dy -- the light travels along -(dx, dy, dz)
local function shadow_and_beside(px)
    local mx, mz = px - dx * reach / 2, -dz * reach / 2
    local len = math.sqrt(dx * dx + dz * dz)
    local a = floor_luma(mx + 1.2 * dz / len, mz - 1.2 * dx / len, 4)
    local b = floor_luma(mx - 1.2 * dz / len, mz + 1.2 * dx / len, 4)
    return floor_luma(mx, mz, 4), math.max(a, b)
end
local near_dark, near_lit = shadow_and_beside(96.0)
local far_dark, far_lit = shadow_and_beside(99.5)
Harness.Log(string.format("near shadow %.1f beside %.1f, far shadow %.1f beside %.1f", near_dark, near_lit, far_dark, far_lit))

local lamp = Scene.FindEntityByName("PointLamp2")
local with_lamp = floor_luma(98.0, 2.0, 5)
Scene.SetActive(lamp, false)
Harness.Step(1)
Harness.Render()
local without_lamp = floor_luma(98.0, 2.0, 5)
Harness.Log(string.format("floor under the point lamp %.1f, lamp off %.1f", with_lamp, without_lamp))

-- lavapipe: shadows 80.3 and 118.0 against 138.2 and 149.8; lamp floor 129.3, 40.0 off.
Harness.Expect(near_dark < 0.75 * near_lit, "the near pillar's shadow is darker than the floor beside it")
Harness.Expect(far_dark < 0.9 * far_lit, "the far pillar's shadow is darker than the floor beside it")
Harness.Expect(with_lamp > 1.5 * without_lamp, "a point lamp lights its floor: darker with it off")
