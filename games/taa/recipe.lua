-- What temporal anti-aliasing finds hard, one still view each (`make taa-quality`).
-- A view is an empty entity holding the pose the camera takes. Nothing may move.

local p = { seed = 1 }
for key, value in pairs(... or {}) do
    if p[key] == nil then error("taa: unknown parameter '" .. key .. "'") end
    p[key] = value
end

local SCENE = "assets/scenes/taa.scene"
local STEP = 60 -- m between stations
local CARD = 0.8 / 15 -- 0.8 m: the Plane is 15 m
local GOLDEN = 0.6180339887

Scene.New()

local function solid(name, primitive, material, x, y, z, sx, sy, sz)
    local id = Scene.CreateEntity(name, primitive)
    Transform.SetPosition(id, x, y, z)
    Transform.SetLocalScale(id, sx, sy, sz)
    Material.Set(id, material)
    Scene.SetStatic(id, true)
    return id
end

local function view(name, x, y, z, pitch)
    local id = Scene.CreateEntity(name)
    Transform.SetPosition(id, x, y, z)
    Transform.SetRotation(id, pitch, 180, 0) -- a view looks along its -Z
    return id
end

-- Nine leaves a card, their outline in the alpha.
local leaf = Texture.Bake({
    resolution = 512, seed = p.seed,
    nodes = {
        { id = "uv", op = "expression", r = "fract(3 * u) - 0.5", g = "fract(3 * v)" },
        { id = "vein", op = "expression", inputs = { "uv" },
          expr = "max(step(abs(a.r), 0.012), step(0.9, sin(tau * (9 * a.g + 8 * abs(a.r)))))" },
        { id = "leaf", op = "expression", inputs = { "uv", "vein" },
          r = "mix(0.10, 0.35, b)", g = "mix(0.28, 0.55, b)", b = "mix(0.04, 0.15, b)",
          a_out = "step(abs(a.r), 0.27 * sin(pi * a.g) * (1.15 - 0.5 * a.g) - 0.01)" },
    },
}, "assets/textures/leaf_base_color.png", "base_color")
local ripples = Texture.Bake({
    resolution = 512, seed = p.seed,
    nodes = {
        { id = "h", op = "noise", kind = "fbm", scale = 12.0, octaves = 4 },
        { id = "n", op = "bump_to_normal", strength = 0.4, inputs = { "h" } },
    },
}, "assets/textures/ripples_normal.png", "normal")
local checks = Texture.Bake({
    resolution = 256, seed = p.seed,
    nodes = { { id = "c", op = "checker", tiles = 8, color_a = "#d8d2c4", color_b = "#5a6470" } },
}, "assets/textures/checks_base_color.png", "base_color")

Material.DefineAsset("ground", { base_color = { 0.35, 0.34, 0.32 }, roughness = 0.9 })
Material.DefineAsset("wall", { base_color = { 0.75, 0.74, 0.7 }, roughness = 0.9 })
Material.DefineAsset("dark", { base_color = { 0.03, 0.03, 0.035 }, roughness = 0.8 })
Material.DefineAsset("iron", { base_color = { 0.05, 0.05, 0.055 }, roughness = 0.5 })
Material.DefineAsset("checks", { base_color_map = checks, roughness = 0.8,
    uv_mapping = "Triplanar", world_size = 0.8 })
Material.DefineAsset("leaf", { base_color_map = leaf, roughness = 0.7, render_mode = "Cutout",
    alpha_cutoff = 0.5, render_face = "Both" })
Material.DefineAsset("water", { base_color = { 0.05, 0.16, 0.18 }, roughness = 0.05,
    normal_map = ripples, uv_mapping = "Planar", world_size = 3.0,
    render_mode = "Transparent", alpha = 0.6 })
Material.DefineAsset("glass", { base_color = { 0.9, 0.97, 1.0 }, roughness = 0.02, ior = 1.5,
    render_mode = "Transparent", alpha = 0.15, render_face = "Both" })
Material.DefineAsset("glaze", { base_color = { 0.7, 0.15, 0.08 }, roughness = 0.15 })
Material.DefineAsset("chrome", { base_color = { 0.95, 0.95, 0.95 }, metallic = 1.0, roughness = 0.05 })
Material.DefineAsset("strip", { base_color = { 0, 0, 0 }, emissive = { 40.0, 26.0, 12.0 } })

local cx = 0
solid("LeavesGround", "Box", "ground", cx, -0.1, 6, 40, 0.2, 20)
for i = 1, 90 do
    local a, h = (i * GOLDEN) % 1, (i * GOLDEN * GOLDEN) % 1
    local reach = 1.7 * math.sqrt((i - 0.5) / 90)
    local card = solid("Card" .. i, "Plane", "leaf", cx + reach * math.cos(a * 2 * math.pi) * 1.3,
        3.2 + reach * math.sin(a * 2 * math.pi), 5 + 1.5 * (h - 0.5), CARD, 1, CARD)
    Transform.SetRotation(card, 360 * h, 90 + 100 * (a - 0.5), 90)
end
local first = view("leaves", cx, 1.6, 0, 18)

cx = STEP
solid("Bed", "Box", "ground", cx, -0.9, 12, 30, 0.2, 26)
solid("FarWall", "Box", "checks", cx, 1.0, 22, 30, 3.0, 0.4)
for i = 1, 15 do solid("Post" .. i, "Cylinder", "iron", cx - 8 + i, 0.6, 16, 0.04, 0.7, 0.04) end
local water = solid("Water", "Plane", "water", cx, 0, 11, 2, 1, 1.6)
Component.Set(water, "Mesh", { cast_shadows = "Off" })
view("water", cx, 1.6, 0, -8)

cx = 2 * STEP
solid("Table", "Box", "wall", cx, 0.4, 1.5, 3.0, 0.8, 1.0)
solid("CheckedWall", "Box", "checks", cx, 1.2, 3.0, 6.0, 2.4, 0.2)
for i = -2, 2 do
    local tumbler = solid("Tumbler" .. i, "Cylinder", "glass", cx + 0.24 * i, 0.89, 1.3, 0.09, 0.09, 0.09)
    local bowl = solid("Bowl" .. i, "Sphere", "glass", cx + 0.24 * i + 0.12, 0.88, 1.55, 0.16, 0.16, 0.16)
    for _, id in ipairs({ tumbler, bowl }) do Component.Set(id, "Mesh", { cast_shadows = "Off" }) end
    solid("Ball" .. i, "Sphere", i % 2 == 0 and "glaze" or "chrome", cx + 0.3 * i, 0.9, 1.8, 0.2, 0.2, 0.2)
end
view("glasses", cx, 1.2, 0.4, -15)

cx = 3 * STEP
solid("BarsWall", "Box", "wall", cx, 1.5, 6.0, 10, 3, 0.2)
solid("BarsGround", "Box", "ground", cx, -0.1, 4, 10, 0.2, 8)
for i = 1, 24 do
    local bar = solid("Bar" .. i, "Box", "iron", cx + (i - 12.5) * 0.12, 1.5, 4.0, 0.006, 2.6, 0.006)
    Transform.SetRotation(bar, 0, 0, (i - 12.5) * 0.4) -- off the pixel grid
end
view("bars", cx, 1.5, 0, 0)

cx = 4 * STEP
solid("StripBack", "Box", "dark", cx, 1.5, 6.1, 8.4, 3.4, 0.2)
solid("StripFront", "Box", "dark", cx, 1.5, -1.1, 8.4, 3.4, 0.2)
solid("StripFloor", "Box", "dark", cx, -0.1, 2.5, 8.4, 0.2, 7.4)
solid("StripCeiling", "Box", "dark", cx, 3.1, 2.5, 8.4, 0.2, 7.4)
for _, side in ipairs({ -1, 1 }) do
    solid("StripSide" .. side, "Box", "dark", cx + side * 4.1, 1.5, 2.5, 0.2, 3.4, 7.4)
end
for i = -2, 2 do
    local strip = solid("Strip" .. i, "Box", "strip", cx, 1.5 + 0.45 * i, 5.9, 5.0, 0.008, 0.02)
    Transform.SetRotation(strip, 0, 0, 3 * i + 0.8) -- a level one falls between pixel rows
end
view("strip", cx, 1.5, 0, 0)

local sun = Scene.CreateEntity("Sun", "DirectionalLight")
Light.SetMode(sun, "Realtime")
Light.SetIntensity(sun, 2.5)
Transform.SetRotation(sun, -40, 200, 0)

local camera = Scene.CreateEntity("Camera")
Scene.AddComponent(camera, "Camera")
Scene.AddComponent(camera, "PostProcessing")
Transform.SetPosition(camera, Transform.GetPosition(first))
Transform.SetRotation(camera, Transform.GetRotation(first))
Graphics.SetBloomActive(true)

Scene.Save(SCENE)
Application.SetStartupScene(SCENE)
