-- The mirror shows a red metal frame and rafters behind the camera: a miss or a black
-- hit shows no red, so the check is the hue as well as the brightness.

Harness.Step(2) -- enter Play

local W, H = 1280, 720 -- the harness's default Game view
local function patch(x, y, z, r)
    local sx, sy = Camera.WorldToScreen(x, y, z)
    local px, py = math.floor(sx), math.floor(H - sy)
    return Harness.Mean(px - r, py - r, 2 * r, 2 * r)
end
local function luma(r, g, b) return 0.2126 * r + 0.7152 * g + 0.0722 * b end
local function red(r, g, b) return r > 1.4 * g and r > 1.4 * b end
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
-- The mirror plane is x = -4.97: the frame (x = 4.95) shows at -14.89, a rafter (2.5) at -12.44.
local sr, sg, sb = patch(-14.89, 2.0, -1.5, 6)
local br, bg, bb = patch(-14.89, 1.0, 0.5, 4)
local rr, rg, rb = patch(-12.44, 3.8, -3.5, 3)
Harness.Screenshot("cache/test/shots/mirror_view.png")

look(0)
local dr, dg, db = patch(4.95, 2.0, -1.5, 6)
local direct_side = luma(dr, dg, db)
local direct_bottom = luma(patch(4.95, 1.0, 0.5, 4))
local side, bottom, rafter = luma(sr, sg, sb), luma(br, bg, bb), luma(rr, rg, rb)
Harness.Log(string.format("frame side %.1f rgb %.0f/%.0f/%.0f (direct %.1f), bottom %.1f (direct %.1f), rafter %.1f rgb %.0f/%.0f/%.0f",
    side, sr, sg, sb, direct_side, bottom, direct_bottom, rafter, rr, rg, rb))

-- lavapipe: side 91.9 and bottom 73.1 against 72.4 and 67.0 direct, red 1.6 to 6.
Harness.Expect(red(dr, dg, db) and direct_side > 40, "the frame seen directly is lit and red")
Harness.Expect(red(sr, sg, sb), "the frame's side bar in the mirror is red")
Harness.Expect(red(br, bg, bb), "the frame's bottom bar in the mirror is red")
Harness.Expect(red(rr, rg, rb), "the rafter in the mirror is red")
Harness.Expect(side > 0.5 * direct_side, "the frame's side bar in the mirror is as bright as seen directly")
Harness.Expect(bottom > 0.5 * direct_bottom, "the frame's bottom bar in the mirror is as bright as seen directly")
Harness.Expect(rafter > 15, "the rafter in the mirror is not black")

-- Nothing static moves: no frame after the first rebuilds the ray tree.
look(180)
Harness.Step(1)
Harness.Render()
local s = Debug.Stats{ window = 1 }
Harness.Expect(s.ray_tree_rebuilds.last == 0, "a frame after the first rebuilds no ray tree")
Harness.Expect(s.ray_tree_bytes.last > 0, "the mirror traces a ray tree")
Harness.Expect(s.ssr_ray_texels.last > 0, "the room's volume traces SSR rays")

-- The one sun, over the open-roofed rooms, leaves this closed room as it was.
look(0)
local with_sun = luma(Harness.Mean(400, 650, 200, 60))
Scene.SetActive(Scene.FindEntityByName("Daylight"), false)
Harness.Step(1)
Harness.Render()
local without_sun = luma(Harness.Mean(400, 650, 200, 60))
Harness.Log(string.format("closed room %.2f with the sun, %.2f without", with_sun, without_sun))
Harness.Expect(math.abs(with_sun - without_sun) < 1, "no sun leaks into the closed room")
