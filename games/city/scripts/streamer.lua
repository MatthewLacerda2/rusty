-- The streamed city's driver (`pieces`). It sits in the boot scene, which the base replaces on
-- load, so it survives via `Scene.DontDestroyOnLoad`. The walker is in the base with no collider
-- (a collider would send it to a piece); it gets one once the base has loaded, then `SetSource`.
-- `walk.lua`, on the same entity, moves it.

local MANIFEST = "assets/scenes/city.world.json"
local LOAD, UNLOAD = 40, 60   -- m: a piece loads within LOAD of the walker, unloads past UNLOAD
local Streamer = { walker = nil }

function Streamer.Start(id)
    Scene.DontDestroyOnLoad(id)
    Streaming.Open(MANIFEST)
end

function Streamer.Update(id)
    if not Streamer.walker then
        local walker = Scene.FindEntityByName("Walker")
        if not walker then return end -- the base has not loaded yet
        Scene.AddComponent(walker, "Collider")
        Physics.SetColliderShape(walker, { kind = "Capsule", radius = 0.4, height = 1.8, axis = "Y" })
        Streaming.SetSource(walker)
        Streaming.SetRange(LOAD, UNLOAD)
        Streamer.walker = walker
    end
end

return Streamer
