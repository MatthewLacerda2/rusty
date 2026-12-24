-- The streamed city's driver (`pieces`), in the boot scene, which the base replaces: hence
-- `Scene.DontDestroyOnLoad`. The walker is saved with no collider (one would send it to a
-- piece) and gets it once the base loads, then `SetSource`. `walk.lua`, here too, moves it.

local MANIFEST = "assets/scenes/city.world.json"
local LOAD, UNLOAD = 40, 60   -- m: a piece loads within LOAD of the walker, unloads past UNLOAD
local Streamer = {
    walker = nil,
    fields = {
        above = { type = "boolean", default = false, tooltip = "This entity is the view: the street camera goes off" },
    },
}

function Streamer.Start(id)
    Scene.DontDestroyOnLoad(id)
    Streaming.Open(MANIFEST)
end

-- `city_above`: this entity is the camera, so the street one goes off.
local function hold_view()
    if not Streamer.above then return end
    local views = Scene.FindEntityByName("Viewpoints")
    if views then Scene.SetActive(Scene.GetChildren(views)[1], false) end
end

function Streamer.Update(id)
    hold_view()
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
