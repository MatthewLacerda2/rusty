-- A flat mirror (SSR Mixed) shows what is off screen: a metal window frame and
-- rafters behind the camera. A ray that hits them must shade like the frame seen
-- directly, not black: a hit with no specular term leaves a metal black.

Harness.Step(2) -- enter Play

local W, H = 1280, 720 -- the harness's default Game view
local function patch(x, y, z, r)
    local sx, sy = Camera.WorldToScreen(x, y, z)
    local px, py = math.floor(sx), math.floor(H - sy)
    local r8, g8, b8 = Harness.Mean(px - r, py - r, 2 * r, 2 * r)
    return 0.2126 * r8 + 0.7152 * g8 + 0.0722 * b8
end
local function look(yaw)
    Camera.SetPosition(-0.5, 1.6, 0)
    Camera.SetYaw(yaw)
    Camera.SetPitch(0)
    Camera.ResetHistory()
    return Harness.Render()
end

if not look(180) then
    Harness.Log("skipped: no GPU adapter")
    return
end
-- The mirror plane is x = -4.97, so the frame at x = 4.95 shows at x = -14.89 and a
-- rafter at x = 2.5 shows at x = -12.44.
local side = patch(-14.89, 2.0, -1.5, 6)
local bottom = patch(-14.89, 1.0, 0.5, 4)
local rafter = patch(-12.44, 3.8, 0, 4)
Harness.Screenshot("cache/test/shots/mirror_view.png")

look(0)
local direct_side = patch(4.95, 2.0, -1.5, 6)
local direct_bottom = patch(4.95, 1.0, 0.5, 4)
Harness.Log(string.format("frame side %.1f (direct %.1f), bottom %.1f (direct %.1f), rafter %.1f",
    side, direct_side, bottom, direct_bottom, rafter))

Harness.Expect(direct_side > 100, "the frame seen directly is lit")
Harness.Expect(side > 0.5 * direct_side, "the frame's side bar in the mirror is as bright as seen directly")
Harness.Expect(bottom > 0.5 * direct_bottom, "the frame's bottom bar in the mirror is as bright as seen directly")
Harness.Expect(rafter > 100, "the rafter in the mirror is not black")

-- The static scene's tree is built once; nothing static moves after, so no frame
-- rebuilds it.
look(180)
Harness.Step(1)
Harness.Render()
local s = Debug.Stats{ window = 1 }
Harness.Expect(s.ray_tree_rebuilds.last == 0, "a frame after the first rebuilds no ray tree")
Harness.Expect(s.ray_tree_bytes.last > 0, "the mirror traces a ray tree")
