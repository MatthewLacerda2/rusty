-- A bot hears the player's shot by the doorway to the next room and goes to it, then on to where
-- the shot was made, though the door shut and the player left; no shot comes by a shut door.

local Combat = require("combat")

Harness.Step(1) -- enter Play: the scripts start
local player = Scene.FindEntityByName("Player")
local bot = Scene.FindEntityByName("Bot_1")
local door = Scene.FindEntityByName("Door_AC")
for i = 2, 4 do Scene.SetActive(Scene.FindEntityByName("Bot_" .. i), false) end

-- The player in room A, the bot in C past the wall at z = 12; the doorway is at x = 6.
local function shoot()
    Transform.SetPosition(player, 10, 0, 9)
    NavMeshAgent.Warp(bot, 10, 0, 16)
    NavMeshAgent.ResetPath(bot)
    Harness.Step(1)
    AIPerception.Forget(bot)
    local gun = Combat.gun({ rate = 0, spread = 0, kick = 0, recover = 0 })
    Combat.fire(gun, player, 10, Combat.EYE, 9, 0, 0, -1)
    Harness.Step(1)
    return AIPerception.Get(bot, player)
end

AudioPortal.SetOpen(door, false)
local shut = shoot()
Harness.Expect(shut == nil or shut.via == nil or math.abs(shut.via.x - 6) > 2,
    "a shot is not heard by the shut door")

AudioPortal.SetOpen(door, true)
local known = shoot()
Harness.Expect(known ~= nil and known.via ~= nil, "the bot hears it by an opening")
local via = known.via
Harness.Log(string.format("heard by %.1f, %.1f, %.1f", via.x, via.y, via.z))
Harness.Expect(math.abs(via.x - 6) < 1.3 and math.abs(via.z - 12) < 0.5, "the doorway's")
Harness.Expect(math.abs(known.x - 10) < 0.1 and math.abs(known.z - 9) < 0.1, "made at the gun")

AudioPortal.SetOpen(door, false)
Transform.SetPosition(player, 22, 0, 2)
AIPerception.SetHearingMaxAge(bot, 20)
-- The nearest the bot comes to a place.
local function walk_to(at, ticks)
    local nearest = math.huge
    for _ = 1, ticks do
        Harness.Step(1)
        local x, _, z = Transform.GetPosition(bot)
        nearest = math.min(nearest, math.sqrt((x - at.x) ^ 2 + (z - at.z) ^ 2))
        if nearest < 0.9 then break end
    end
    Harness.Log(string.format("the bot came within %.2f m", nearest))
    return nearest
end
Harness.Expect(walk_to(via, 150) < 1, "the bot goes to the doorway it heard the shot by")
Harness.Expect(walk_to(known, 240) < 1, "then on to where the shot was made")
