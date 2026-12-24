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

local ABOVE = "assets/scenes/city_above.scene"
local PITCH, AWAY = 65, 1.5 -- degrees down, and the camera's distance in city sides

local function boot_scene(path, speed, camera)
    Scene.New()
    local streamer = Scene.CreateEntity("Streamer")
    Scene.AddScript(streamer, "assets/scripts/streamer.lua", { above = path == ABOVE })
    Scene.AddScript(streamer, WALK, { speed = speed })
    camera(streamer)
    Scene.Save(path)
end

-- The base and pieces beside `scene`, their stand-ins, then the scenes that open them:
-- `boot`, and `city_above`, which stands the walker still and draws the whole map.
function Cut.cut(scene, boot, p, city)
    local manifest = Editor.SplitScene(scene, p.pieces)
    if p.stand_ins then Editor.BakeStandIns(manifest) end
    boot_scene(ABOVE, 0, function(id)
        Scene.AddComponent(id, "Camera")
        Camera.SetClipPlanes(id, 1, 4 * city.side)
        local far, down = AWAY * city.side, math.rad(PITCH)
        city.aim(id, city.x, far * math.sin(down), city.z - far * math.cos(down), city.x, 0, city.z)
    end)
    boot_scene(boot, p.walk, function(id)
        -- `scenarios/streamed.lua` reads it: an uncut city's stand-ins are none.
        if not p.stand_ins then Scene.SetParent(Scene.CreateEntity("NoStandIns"), id) end
    end)
end

return Cut
