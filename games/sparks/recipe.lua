-- Particle stations (`docs/testing.md`, *Test games*): one per effect, to look at and to time.
-- `load` is the `load` and `collide` stations' live particles: small as CI draws it, 100000 on a
-- desktop.
-- `dissolve` and `sand` stand on committed models (`assets/models/`); the rest is primitives.
-- `lights` is how many particle lights the `embers` station carries, `chips` the chips the
-- `chips` station's panel breaks into.

local p = { seed = 1, load = 2000, lights = 8, chips = 3000 }
for key, value in pairs(... or {}) do
    if p[key] == nil then error("sparks: unknown parameter '" .. key .. "'") end
    p[key] = value
end

if math.type(p.load) ~= "integer" or p.load < 1 then
    error("sparks: load is a whole number of particles, 1 or more, not '" .. tostring(p.load) .. "'")
end

if math.type(p.lights) ~= "integer" or p.lights < 0 then
    error("sparks: lights is a whole number, 0 or more, not '" .. tostring(p.lights) .. "'")
end

if math.type(p.chips) ~= "integer" or p.chips < 1 then
    error("sparks: chips is a whole number, 1 or more, not '" .. tostring(p.chips) .. "'")
end

local SCENE = "assets/scenes/sparks.scene"

Scene.New()
Lighting.SetAmbientMode("Color")
Lighting.SetAmbientIntensity(0.55)
Lighting.SetAmbientColor(0.04, 0.04, 0.05)

-- Two stations at one x would be built on top of each other, so every x is checked before any
-- is built: the error names both stations and the x they share.
local loaded, at = {}, {}
for _, name in ipairs(dofile("assets/scripts/stations.lua")) do
    local path = "assets/scripts/stations/" .. name .. ".lua"
    local station = dofile(path)
    if at[station.x] then
        error("sparks: stations '" .. at[station.x] .. "' and '" .. name .. "' both stand at x = "
            .. tostring(station.x) .. "; each station needs an x of its own")
    end
    at[station.x] = name
    loaded[#loaded + 1] = { name = name, path = path, station = station }
end

local kit = dofile("assets/scripts/kit.lua")(p)
local views = Scene.CreateEntity("Viewpoints")
for _, s in ipairs(loaded) do
    kit.stage(s.name, s.station.x)
    s.station.build(kit)
    kit.view(views, s.name, s.station.x)
    Scene.AddScript(Scene.CreateEntity(s.name .. " station"), s.path)
end
Scene.AddScript(views, "assets/scripts/viewpoints.lua")

local sun = Scene.CreateEntity("Sun", "DirectionalLight")
Light.SetMode(sun, "Realtime")
Light.SetIntensity(sun, 0.5)
Transform.SetRotation(sun, -45, 30, 0)

Scene.Save(SCENE)
Application.SetStartupScene(SCENE)
