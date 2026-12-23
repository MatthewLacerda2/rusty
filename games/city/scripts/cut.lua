-- What the recipe does for a walked or streamed city, beside the city itself.
local WALK = "assets/scripts/walk.lua"
local Cut = {}

-- One scene carries a speed only when asked for one, so the default city's bytes hold.
function Cut.walk(city, p)
    if type(p.walk) ~= "number" or not (p.walk > 0 and p.walk < math.huge) then
        error("city: walk is m/s above 0, not " .. tostring(p.walk))
    end
    if p.walk ~= 6 and not p.pieces then Scene.AddScript(city, WALK, { speed = p.walk }) end
end

-- The base and pieces beside `scene`, then the boot scene that opens them.
function Cut.cut(scene, boot, p)
    Editor.SplitScene(scene, p.pieces)
    Scene.New()
    local streamer = Scene.CreateEntity("Streamer")
    Scene.AddScript(streamer, "assets/scripts/streamer.lua")
    Scene.AddScript(streamer, WALK, { speed = p.walk })
    Scene.Save(boot)
end

return Cut
