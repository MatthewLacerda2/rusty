-- Particle stations (`docs/testing.md`, *Test games*): one per effect, to look at and to time.
-- `load` is the `load` and `collide` stations' live particles: small as CI draws it, 100000 on a
-- desktop.
-- `lights` is how many particle lights the `embers` station carries.

local p = { seed = 1, load = 2000, lights = 8 }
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

local SCENE = "assets/scenes/sparks.scene"

Scene.New()
Lighting.SetAmbientColor(0.04, 0.04, 0.05)

local kit = dofile("assets/scripts/kit.lua")(p)
local views = Scene.CreateEntity("Viewpoints")
for _, name in ipairs(dofile("assets/scripts/stations.lua")) do
    local path = "assets/scripts/stations/" .. name .. ".lua"
    local station = dofile(path)
    kit.stage(name, station.x)
    station.build(kit)
    kit.view(views, name, station.x)
    Scene.AddScript(Scene.CreateEntity(name .. " station"), path)
end
Scene.AddScript(views, "assets/scripts/viewpoints.lua")

local sun = Scene.CreateEntity("Sun", "DirectionalLight")
Light.SetMode(sun, "Realtime")
Light.SetIntensity(sun, 0.5)
Transform.SetRotation(sun, -45, 30, 0)

Scene.Save(SCENE)
Application.SetStartupScene(SCENE)
