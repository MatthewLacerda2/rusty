-- The renderer's hard cases in seven rooms (`docs/testing.md`, *Test games*).

local p = { seed = 1, bake = false }
for key, value in pairs(... or {}) do
    if p[key] == nil then error("lab: unknown parameter '" .. key .. "'") end
    p[key] = value
end

local SCENE = "assets/scenes/lab.scene"
local W, D, H = 5, 5, 4 -- half width (X), half depth (Z), height, m
local STEP = 24 -- m between room centres along X
local ROOMS = { mirror = 0, floor = 1, metal = 2, movers = 3, lamps = 4, doorway = 5, walls = 6 }

Scene.New()
Lighting.SetAmbientMode("Color")
Lighting.SetAmbientIntensity(0.55)
Lighting.SetAmbientColor(0.05, 0.05, 0.06)

local function block(name, material, x, y, z, sx, sy, sz, parent)
    local id = Scene.CreateEntity(name, "Box")
    Transform.SetPosition(id, x, y, z)
    Transform.SetLocalScale(id, sx, sy, sz)
    Material.Set(id, material)
    Scene.SetStatic(id, true)
    return id
end

local function noise(name, slot, scale, stops)
    return Texture.Bake({
        resolution = 64, seed = p.seed,
        nodes = {
            { id = "n", op = "noise", kind = "fbm", scale = scale, octaves = 4 },
            { id = "c", op = "color_ramp", inputs = { "n" }, stops = stops },
        },
    }, "assets/textures/" .. name .. ".png", slot)
end

local rough = noise("floor_mr", "metallic_roughness", 3.0, {
    { pos = 0.0, color = { 0, 0.1, 0, 1 } }, { pos = 1.0, color = { 0, 0.5, 0, 1 } } })
local tiles = noise("floor_base_color", "base_color", 4.0, {
    { pos = 0.0, color = { 0.04, 0.04, 0.035, 1 } }, { pos = 1.0, color = { 0.1, 0.09, 0.085, 1 } } })
Material.DefineAsset("wall", { base_color = { 0.7, 0.68, 0.64 }, roughness = 0.9 })
Material.DefineAsset("redwall", { base_color = { 0.8, 0.1, 0.06 }, roughness = 0.9 })
Material.DefineAsset("mirror", { base_color = { 0.95, 0.95, 0.95 }, metallic = 1.0, roughness = 0.0 })
Material.DefineAsset("frame", { base_color = { 0.9, 0.08, 0.05 }, metallic = 1.0, roughness = 0.35 })
Material.DefineAsset("greenwall", { base_color = { 0.1, 0.8, 0.12 }, roughness = 0.9, emissive = { 0.05, 0.9, 0.1 } })
Material.DefineAsset("gloss", { base_color_map = tiles, roughness_map = rough,
    uv_mapping = "Planar", world_size = 2.0 })
Material.DefineAsset("steel", { base_color = { 0.95, 0.95, 0.95 }, metallic = 1.0, roughness = 0.05 })
Material.DefineAsset("brushed", { base_color = { 0.9, 0.9, 0.9 }, metallic = 1.0, roughness = 0.6 })
Material.DefineAsset("red", { base_color = { 0.9, 0.1, 0.05 }, roughness = 0.5, emissive = { 3.0, 0.4, 0.2 } })
Material.DefineAsset("blue", { base_color = { 0.1, 0.2, 0.9 }, roughness = 0.5, emissive = { 0.2, 0.5, 3.0 } })
Material.DefineAsset("dimglow", { base_color = { 1, 1, 1 }, emissive = { 1.0, 1.0, 0.9 } })
Material.DefineAsset("glow", { base_color = { 1, 1, 1 }, emissive = { 6.0, 6.0, 5.5 } })

-- `opts.open` leaves the roof off, so the one sun reaches the room.
local function room(name, cx, floor_material, opts)
    opts = opts or {}
    local wall = opts.wall or "wall"
    block(name .. "Floor", floor_material or "wall", cx, -0.1, 0, 2 * W + 0.4, 0.2, 2 * D + 0.4)
    if not opts.open then block(name .. "Ceiling", "wall", cx, H + 0.1, 0, 2 * W + 0.4, 0.2, 2 * D + 0.4) end
    block(name .. "WallW", wall, cx - W - 0.1, H / 2, 0, 0.2, H, 2 * D)
    block(name .. "WallE", wall, cx + W + 0.1, H / 2, 0, 0.2, H, 2 * D)
    block(name .. "WallN", wall, cx, H / 2, D + 0.1, 2 * W + 0.4, H, 0.2)
    block(name .. "WallS", wall, cx, H / 2, -D - 0.1, 2 * W + 0.4, H, 0.2)
end

local function light(name, kind, x, y, z)
    local area = kind == "AreaLight"
    local id = Scene.CreateEntity(name, area and "PointLight" or kind)
    Transform.SetPosition(id, x, y, z)
    if area then Light.SetType(id, "Area") else Light.SetMode(id, "Realtime") end
    Light.SetCastShadows(id, false)
    return id
end

local cx = ROOMS.mirror * STEP
room("Mirror", cx)
block("Mirror", "mirror", cx - W + 0.03, 1.8, 0, 0.04, 3.0, 8.0)
for i, y in ipairs({ 1.0, 3.0 }) do
    block("FrameBar" .. i, "frame", cx + W - 0.05, y, 0, 0.1, 0.12, 3.0)
end
for i, z in ipairs({ -1.5, 1.5 }) do     block("FrameSide" .. i, "frame", cx + W - 0.05, 2.0, z, 0.1, 2.0, 0.12)
end
for i, x in ipairs({ 0.5, 1.5, 2.5 }) do
    block("Rafter" .. i, "frame", cx + x, H - 0.2, 0, 0.15, 0.3, 2 * D)
end
local lamp = light("MirrorLamp", "PointLight", cx + 2, 3.0, 0)
Light.SetIntensity(lamp, 40)

cx = ROOMS.floor * STEP
room("Floor", cx, "gloss", { open = true })
block("Panel", "mirror", cx - 1.0, 1.5, 0, 0.04, 3.0, 6.0)
-- What the floor's grazing specular reflects, through the probe.
block("FloorGlow", "dimglow", cx + W - 0.05, 1.0, 0, 0.1, 2.0, 8.0)
local floor_probe = Reflection.Add(cx, 2.0, 0, W - 0.5, H / 2 - 0.2, D - 0.5)
Reflection.Set(floor_probe, { intensity = 1.0 })

cx = ROOMS.metal * STEP
room("Metal", cx, nil, { wall = "greenwall" })
local sphere = Scene.CreateEntity("MetalSphere", "Sphere")
Transform.SetPosition(sphere, cx + 1.0, 1.0, -1.5)
Transform.SetLocalScale(sphere, 1.4, 1.4, 1.4)
Material.Set(sphere, "steel")
Scene.SetStatic(sphere, true)
block("MetalPanel", "brushed", cx + 1.0, 1.5, 3.0, 3.0, 2.4, 0.1)
for i, z in ipairs({ -3, 0, 3 }) do
    block("Strip" .. i, "glow", cx, H - 0.05, z, 8.0, 0.1, 0.5)
end
local metal_lamp = light("MetalLamp", "PointLight", cx - 2, 3.0, 0)
Light.SetIntensity(metal_lamp, 30)
local probe = Reflection.Add(cx, 2.0, 0, W - 0.5, H / 2 - 0.2, D - 0.5)
Reflection.Set(probe, { intensity = 1.5 })

cx = ROOMS.movers * STEP
room("Movers", cx)
block("MoversMirror", "mirror", cx - W + 0.03, 1.8, 0, 0.04, 3.0, 8.0)
local cube = Scene.CreateEntity("MovingCube", "Box")
Transform.SetPosition(cube, cx + 3.0, 1.0, 0)
Transform.SetLocalScale(cube, 1.2, 1.2, 1.2)
Material.Set(cube, "red")
Scene.AddScript(cube, "assets/scripts/sway.lua", { reach = 1.5, period = 4 })
local ball = Scene.CreateEntity("MovingBall", "Sphere")
Transform.SetPosition(ball, cx + 2.0, 0.6, -2.0)
Transform.SetLocalScale(ball, 1.2, 1.2, 1.2)
Material.Set(ball, "blue")
Scene.AddScript(ball, "assets/scripts/sway.lua", { reach = 1.5, period = 5 })
local movers_lamp = light("MoversLamp", "PointLight", cx + 1, 3.2, 0)
Light.SetIntensity(movers_lamp, 40)

cx = ROOMS.lamps * STEP
room("Lamps", cx, nil, { open = true })
for i, z in ipairs({ -3, 0, 3 }) do
    local area = light("AreaLamp" .. i, "AreaLight", cx - 3, 3.5, z)
    Light.SetAreaSize(area, 1.5, 0.5)
    Light.SetIntensity(area, 40)
    Transform.SetRotation(area, -90, 0, 0)
end
for i, z in ipairs({ -2, 2 }) do
    local point = light("PointLamp" .. i, "PointLight", cx + 2, 2.5, z)
    Light.SetIntensity(point, 6)
end
local daylight = light("Daylight", "DirectionalLight", cx, 5, 0)
Transform.SetRotation(daylight, -45, 20, 0)
Light.SetIntensity(daylight, 0.7)
Light.SetCastShadows(daylight, true)
-- Dynamic pillars, near and far: both inside the cascades.
Scene.SetStatic(block("Pillar", "wall", cx, 1.5, 0, 0.8, 3.0, 0.8), false)
Scene.SetStatic(block("Pillar2", "wall", cx + 3.5, 1.5, 0, 0.8, 3.0, 0.8), false)

-- The east half sees the lamp's light through a doorway alone.
cx = ROOMS.doorway * STEP
room("Doorway", cx)
block("DoorwayRed", "redwall", cx - W + 0.05, H / 2, 0, 0.1, H, 2 * D)
block("DoorwayNorth", "wall", cx, H / 2, D / 2 + 0.3, 0.8, H, D - 0.6)
block("DoorwaySouth", "wall", cx, H / 2, -D / 2 - 0.3, 0.8, H, D - 0.6)
block("DoorwayLintel", "wall", cx, (H + 2.2) / 2, 0, 0.8, H - 2.2, 1.2)
local doorway_lamp = light("DoorwayLamp", "PointLight", cx - 3, 3.0, 3)
Light.SetIntensity(doorway_lamp, 40)
Light.SetCastShadows(doorway_lamp, true)

cx = ROOMS.walls * STEP
block("WallsFloor", "wall", cx, -0.1, 0, 2 * W + 0.4, 0.2, 2 * D + 0.4)
block("WallsCeiling", "wall", cx, H + 0.1, 0, 2 * W + 0.4, 0.2, 2 * D + 0.4)
block("WallsW", "wall", cx - W - 0.1, H / 2, 0, 0.2, H, 2 * D)
block("WallsE", "wall", cx + W + 0.1, H / 2, 0, 0.2, H, 2 * D)
block("ThinWall", "wall", cx, H / 2, -1.5, 0.1, H, 7)
block("ThinWallEnd", "wall", cx, H / 2, 4.1, 0.1, H, 1.8)
block("ThinWallLintel", "wall", cx, (H + 2.2) / 2, 2.6, 0.1, H - 2.2, 1.2)
Scene.SetStatic(block("Door", "wall", cx, 1.1, 1.4, 0.06, 2.2, 1.2), false)
block("WallsN", "wall", cx - 0.05, H / 2, D + 0.4, 1.3, H, 0.8)
block("WallsNE", "wall", cx + 2.9, H / 2, D + 0.4, 4.6, H, 0.8)
block("WallsNW", "wall", cx - 3.45, H / 2, D + 0.4, 3.5, H, 0.8)
block("PaneUnder", "wall", cx - 1.2, 0.5, D + 0.4, 1.0, 1.0, 0.8)
block("PaneOver", "wall", cx - 1.2, (H + 2.4) / 2, D + 0.4, 1.0, H - 2.4, 0.8)
block("Pane", "gloss", cx - 1.2, 1.7, D + 0.75, 1.0, 1.4, 0.1)
local walls_lamp = light("WallsLamp", "PointLight", cx - 2.5, 2.6, -1.0)
Light.SetIntensity(walls_lamp, 40)
Light.SetCastShadows(walls_lamp, true)

-- One camera a room; Play keeps the first.
local views = Scene.CreateEntity("Viewpoints")
local VIEWS = {
    { "Mirror", ROOMS.mirror, -0.5, 1.6, 0, 180 },
    { "Floor", ROOMS.floor, 3.5, 1.2, 0, 180 },
    { "Metal", ROOMS.metal, -3.5, 1.6, -3.5, 40 },
    { "Movers", ROOMS.movers, -0.5, 1.6, 0, 180 },
    { "Lamps", ROOMS.lamps, -4.0, 1.6, 0, 0 },
    { "Doorway", ROOMS.doorway, 4.5, 1.6, -4.0, 145 },
    { "Walls", ROOMS.walls, 0.6, 2.4, -10.5, 90 },
}
for _, v in ipairs(VIEWS) do
    local id = Scene.CreateEntity(v[1] .. "View")
    Scene.SetParent(id, views)
    Scene.AddComponent(id, "Camera")
    Transform.SetPosition(id, v[2] * STEP + v[3], v[4], v[5])
    Transform.SetRotation(id, 0, -90 - v[6], 0)
end
Scene.AddScript(views, "assets/scripts/viewpoints.lua")
-- Each viewpoint's own volume, so `make bench-scenes` draws a room as its scenario does.
for _, camera in ipairs(Scene.GetChildren(views)) do
    Scene.AddComponent(camera, "PostProcessing")
    Component.Set(camera, "PostProcessing", { shadows = { cascades = 4, distance = 60 }, ssr = {
        -- SSR off in the metal room: only its probe is reflected
        active = Scene.GetName(camera) ~= "MetalView", quality = "Custom", tracing = "Mixed", min_smoothness = 0.1,
        trace_dynamic_objects = Scene.GetName(camera) == "MoversView",
    }, surface_cache = {
        active = Scene.GetName(camera) == "DoorwayView" or Scene.GetName(camera) == "WallsView", quality = "Medium",
    } })
end

Scene.Save(SCENE)
if p.bake then
    Lighting.SetSettings({ texelsPerUnit = 1, samples = 8, bounces = 1,
        maxLightmapSize = 64, denoiser = "None", prioritizeView = false })
    Lighting.Generate()
else
    Reflection.Bake()
end
Scene.Save(SCENE)
Application.SetStartupScene(SCENE)
