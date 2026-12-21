-- The mirror shows floor the camera cannot see (tilted up, the near floor is below the
-- frame), so only a ray hit draws it; it is compared with the same spot seen directly
-- from the reflected ray's own line, panel removed.

Harness.Step(2)
Scene.SetActive(Scene.FindEntityByName("MirrorView"), false)
Scene.SetActive(Scene.FindChild(Scene.FindEntityByName("Viewpoints"), "FloorView"), true)
local W, H = 1280, 720 -- the harness's default Game view
local PANEL_X = 23.02 -- the panel's face
local CAM = { 27.5, 1.2 }
local SPOT = { 25.5, 0.0, 0.0 }

local function mean_luma(x, y, w, h)
    local r, g, b = Harness.Mean(x, y, w, h)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b
end
local function patch(x, y, z, r)
    local sx, sy = Camera.WorldToScreen(x, y, z)
    return mean_luma(math.floor(sx) - r, math.floor(H - sy) - r, 2 * r, 2 * r)
end

Camera.SetPosition(CAM[1], CAM[2], 0)
Camera.SetYaw(180)
Camera.SetPitch(10)
Camera.ResetHistory()
if not Harness.Render() then
    Harness.Log("skipped: no GPU adapter")
    return
end
Harness.Expect(Graphics.GetExposureMode() == "Fixed", "the exposure is fixed")
Harness.Screenshot("cache/test/shots/floor_view.png")
Harness.Expect(Debug.Stats{ window = 1 }.ssr_ray_texels.last > 0, "the room's volume traces SSR rays")

-- The spot shows in the panel at its mirror image.
local image_x = 2 * PANEL_X - SPOT[1]
local _, _, _, direct_on_screen = Camera.WorldToScreen(SPOT[1], SPOT[2], SPOT[3])
Harness.Expect(not direct_on_screen, "the floor spot is below the frame: the camera does not see it directly")
local _, _, _, image_on_screen = Camera.WorldToScreen(image_x, 0, SPOT[3])
Harness.Expect(image_on_screen, "the spot's reflection is in the frame")
local reflected = patch(image_x, 0, SPOT[3], 4)

local panel = Scene.FindEntityByName("Panel")
Scene.SetActive(panel, false)
local image_cam = { 2 * PANEL_X - CAM[1], CAM[2] }
local k = 0.8
local px, py = SPOT[1] + k * (image_cam[1] - SPOT[1]), k * image_cam[2]
Camera.SetPosition(px, py, 0)
Camera.SetYaw(0)
Camera.SetPitch(math.deg(math.atan(-py, SPOT[1] - px)))
Camera.ResetHistory()
Harness.Render()
Harness.Screenshot("cache/test/shots/floor_direct.png")
local direct = patch(SPOT[1], SPOT[2], SPOT[3], 4)
Harness.Log(string.format("floor spot in the mirror %.1f, seen directly %.1f", reflected, direct))

-- lavapipe: 153.0 against 181.4 direct.
Harness.Expect(direct > 20, "the floor seen directly is lit")
Harness.Expect(math.abs(reflected / direct - 1) < 0.25,
    string.format("the floor in the mirror (%.1f) matches the floor seen directly (%.1f) within 25%%", reflected, direct))
