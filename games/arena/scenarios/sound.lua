-- A shot in the next room is heard from the doorway, and mostly through the wall once the door
-- shuts.

Harness.Step(1) -- enter Play: the scripts start
Scene.GetScript(Scene.FindEntityByName("Match"), "match").over = true
Scene.SetActive(Scene.FindEntityByName("Player"), false)
local camera = Scene.FindEntityByName("Camera")
-- In room A looking at the wall to C, the doorway to the right; the gun is straight ahead in C.
Transform.SetPosition(camera, 10, 1.6, 8.5)
Transform.SetRotation(camera, 0, 180, 0)
local gun = Scene.CreateEntity("Gun")
Transform.SetPosition(gun, 10, 1.6, 15.5)
Scene.AddComponent(gun, "AudioSource")
Component.Set(gun, "AudioSource", { clip = "assets/sounds/shot.wav", spatial_blend = 1, final_distance = 80 })

local function shot(what)
    Audio.Play(gun)
    Harness.Step(20)
    local gain, pan, _, occlusion, metres, share = Audio.GetSpatial(gun)
    Harness.Log(string.format("%s: gain %.2f pan %.2f occlusion %.2f, route %.1f m, %.0f%% of it",
        what, gain, pan, occlusion, metres, share * 100))
    return pan, occlusion, metres, share
end

local open, occlusion, metres, share = shot("open")
Harness.Expect(occlusion == 1, "the wall hides the gun")
Harness.Expect(open > 0.25 and share > 0.5, "the shot comes from the doorway")
Harness.Expect(metres > 9.5 and metres < 11.5, "by the way through it")

local door = Scene.FindEntityByName("Door_AC")
AudioPortal.SetOpen(door, false)
local shut, _, round, left = shot("shut")
-- The arena has no roof, so some of it still comes over the wall, a little to the right, and the
-- 40 cm of concrete ahead lets little through.
Harness.Expect(shut < open * 0.6 and left < 0.45, "with the door shut, mostly from the wall ahead")
Harness.Expect(round > 2 * metres, "and no longer by the doorway")

AudioPortal.SetOpen(door, true)
Harness.Expect(math.abs(shot("open again") - open) < 0.01, "and from the doorway again")
