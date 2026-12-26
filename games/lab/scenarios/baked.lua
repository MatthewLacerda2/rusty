-- Only the area lamps light the room: baked in edit mode, the floor under them is brighter
-- than the floor far from them in Play, and stays so with the lamps turned off.

Scene.SetActive(Scene.FindEntityByName("MirrorView"), false)
Scene.SetActive(Scene.FindChild(Scene.FindEntityByName("Viewpoints"), "LampsView"), true)
for _, name in ipairs({ "Daylight", "PointLamp1", "PointLamp2" }) do
    Scene.SetActive(Scene.FindEntityByName(name), false)
end
-- Bake a copy: a bake writes beside its scene, and the other scenarios load the original.
Scene.Save("assets/scenes/lab_baked.scene")
Lighting.SetSettings({ texelsPerUnit = 1, samples = 8, bounces = 1,
    maxLightmapSize = 64, denoiser = "None", prioritizeView = false })
-- The lightmaps alone: the checks read nothing else, and occlusion is most of a full bake.
Lighting.BakeLightmaps()
Harness.Step(2)
Camera.SetPosition(92.0, 1.6, 0)
Camera.SetYaw(0)
Camera.SetPitch(-15)
Camera.ResetHistory()
if not Harness.Screenshot("cache/test/shots/baked_view.png") then
    Harness.Log("skipped: no GPU adapter")
    return
end
local function floor_luma(x, z)
    local sx, sy = Camera.WorldToScreen(x, 0, z)
    local r, g, b = Harness.Mean(math.floor(sx) - 6, math.floor(720 - sy) - 6, 12, 12)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b
end
local near, far = floor_luma(94.5, -1.5), floor_luma(98.5, -1.5)
for i = 1, 3 do Scene.SetActive(Scene.FindEntityByName("AreaLamp" .. i), false) end
Harness.Step(1)
Harness.Render()
local off = floor_luma(94.5, -1.5)
-- lavapipe: 219.0 near, 92.6 far (1 texel per m, 8 samples).
Harness.Log(string.format("floor near the area lamps %.1f, far %.1f, lamps off %.1f", near, far, off))
Harness.Expect(near > 1.5 * far, "the area lamps light the floor beneath them once baked")
Harness.Expect(math.abs(off - near) < 2, "the light stays with the lamps off: it is baked")
