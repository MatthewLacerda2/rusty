-- Each room rings by its size and openness, with no AudioReverbZone placed: most under the
-- upper floor, which has a ceiling, and least on top of it, under the sky.

Harness.Step(1) -- enter Play: the scripts start
Scene.GetScript(Scene.FindEntityByName("Match"), "match").over = true
local player = Scene.FindEntityByName("Player")

local function ring(name, x, y, z)
    Transform.SetPosition(player, x, y, z)
    Harness.Step(3) -- the camera follows
    local r = Audio.GetReverbState()
    Harness.Log(string.format("%s: decay %.2f s, wet %.2f, room %.2f", name, r.decay_time, r.wet, r.room))
    Harness.Expect(r.room == 1 and r.zones == 0, name .. " rings by itself")
    return r
end

local room = ring("the open room", 4, 0, 20)
local under = ring("under the upper floor", 21, 0, 8)
local upper = ring("on the upper floor", 21, 3, 8)
Harness.Expect(under.wet > room.wet and room.wet > upper.wet, "the more sky, the drier")
Harness.Expect(under.decay_time > 2 * upper.decay_time, "the ceiling holds the sound")

local last, step = ring("west of the door", 9, 0, 18).wet, 0
for k = 1, 60 do
    Transform.SetPosition(player, 9 + k * 0.1, 0, 18)
    Harness.Step(1)
    local wet = Audio.GetReverbState().wet
    step, last = math.max(step, math.abs(wet - last)), wet
end
Harness.Log(string.format("the largest step through the door: %.3f", step))
Harness.Expect(step < 0.05, "a doorway glides")

Audio.SetRoomReverb(false)
Harness.Step(1)
Harness.Expect(Audio.GetReverbState().wet == 0, "the setting turns it off")
