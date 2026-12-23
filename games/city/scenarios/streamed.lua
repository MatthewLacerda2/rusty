-- The streamed city (`pieces`): the boot scene opens the world, the base loads, the walker
-- gets its collider, and the streamer loads the pieces near it. A city made without
-- `pieces` has no streamer, so this scenario has nothing to check there and says so.

Harness.Step(2) -- enter Play: the boot scene's streamer starts
local streamer = Scene.FindEntityByName("Streamer")
if not streamer then
    Harness.Log("the city is not streamed (no pieces): nothing to check")
    return
end
Harness.Expect(Scene.Of(streamer) == "DontDestroyOnLoad", "the streamer survives the base's load")

-- The base loads at the end of the first step; the driver's next Update finds the walker.
Harness.Step(3)
local walker = Scene.FindEntityByName("Walker")
Harness.Expect(walker ~= nil, "the base has loaded: its walker is in the World")
local _, _, wz = Transform.GetPosition(walker)
Harness.Log(string.format("walker at z %.1f, pieces loaded: %d", wz, #Streaming.GetLoaded()))
Harness.Expect(#Streaming.GetLoaded() > 0, "the pieces near the walker are loaded")

-- Walk the avenue: the walker moves on, and the pieces it passes are still listed as it goes.
Harness.Step(600)
local _, _, wz2 = Transform.GetPosition(walker)
Harness.Log(string.format("after 600 ticks the walker is at z %.1f, pieces loaded: %d", wz2, #Streaming.GetLoaded()))
Harness.Expect(wz2 > wz, "the walker walks along the avenue")

local warnings = Harness.Warnings()
Harness.Expect(#warnings == 0, "the streamed city logs no warnings: "
    .. (warnings[1] and warnings[1].text or "none"))
