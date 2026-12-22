-- The streamed city's driver (`pieces`). It sits in the boot scene, which the base replaces on
-- load, so it survives via `Scene.DontDestroyOnLoad`. The walker is in the base with no collider
-- (a collider would send it to a piece); it gets one once the base has loaded, then `SetSource`.

local MANIFEST = "assets/scenes/city.world.json"
local LOAD, UNLOAD = 40, 60   -- m: a piece loads within LOAD of the walker, unloads past UNLOAD
local STEP = 0.05             -- m a tick, along +Z
local WALK = 300              -- m, then back to the start

local Streamer = { walker = nil, x = 0, y = 0, z = 0, walked = 0 }

function Streamer.Start(id)
    Scene.DontDestroyOnLoad(id)
    Streaming.Open(MANIFEST)
end

function Streamer.Update(id)
    local s = Streamer
    if not s.walker then
        local walker = Scene.FindEntityByName("Walker")
        if not walker then return end -- the base has not loaded yet
        Scene.AddComponent(walker, "Collider")
        Physics.SetColliderShape(walker, { kind = "Capsule", radius = 0.4, height = 1.8, axis = "Y" })
        Streaming.SetSource(walker)
        Streaming.SetRange(LOAD, UNLOAD)
        s.walker = walker
        s.x, s.y, s.z = Transform.GetPosition(walker)
    end
    s.walked = s.walked + STEP
    if s.walked > WALK then s.walked = 0 end
    Transform.SetPosition(s.walker, s.x, s.y, s.z + s.walked)
end

return Streamer
