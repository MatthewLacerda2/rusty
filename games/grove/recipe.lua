-- `trees` widens the hill, never thickens the wood; `grass` is clumps a square metre, `reach` in m.

local p = { seed = 1, trees = 300, grass = 12, reach = 16 }
for key, value in pairs(... or {}) do
    if p[key] == nil then error("grove: unknown parameter '" .. key .. "'") end
    p[key] = value
end
if math.type(p.trees) ~= "integer" or p.trees < 1 or p.trees > 20000 then
    error("grove: trees is a whole number 1..20000, not " .. tostring(p.trees))
end
if math.type(p.seed) ~= "integer" then error("grove: seed is a whole number, not " .. tostring(p.seed)) end

for _, key in ipairs({ "grass", "reach" }) do
    if type(p[key]) ~= "number" or p[key] < 0 then error("grove: " .. key .. " is a number from 0") end
end

local SCENE = "assets/scenes/grove.scene"
local GAP = 5.0        -- m between trees
local PATH = 1.5       -- m, half the path's width
local PICTURE = 0.15   -- the screen height a picture takes over at
local HALF = GAP * math.ceil(math.sqrt(p.trees * 1.4)) / 2 + 5 -- m, half the hill's side

local state = p.seed * 2654435761 % 2147483647 + 1
local function rand(lo, hi) -- Park–Miller
    state = state * 48271 % 2147483647
    return lo + (hi - lo) * state / 2147483647
end

local function height(x, z)
    local r = math.min(1, math.sqrt(x * x + z * z) / HALF)
    return 6 * (0.5 + 0.5 * math.cos(math.pi * r)) + 0.3 * math.sin(x * 0.21) * math.cos(z * 0.17)
end
local function path_x(z) return 7 * math.sin(z * 0.06) end

local function shape() return { positions = {}, normals = {}, uvs = {}, indices = {} } end
local function vertex(m, pos, normal, u, v)
    for _, n in ipairs(pos) do m.positions[#m.positions + 1] = n end
    if normal then for _, n in ipairs(normal) do m.normals[#m.normals + 1] = n end end
    m.uvs[#m.uvs + 1] = u
    m.uvs[#m.uvs + 1] = v
    return #m.positions // 3 - 1
end
local function quad(m, a, b, c, d)
    for _, i in ipairs({ a, b, c, a, c, d }) do m.indices[#m.indices + 1] = i end
end
local function create(name, m)
    if #m.normals == 0 then m.normals = nil end
    Mesh.Create(name, m)
end

-- A strip of ground `nx` by `nz` cells, `at` giving a corner's x and z.
local function ground(name, nx, nz, lift, tile, at)
    local m = shape()
    for j = 0, nz do
        for i = 0, nx do
            local x, z = at(i / nx, j / nz)
            vertex(m, { x, height(x, z) + lift, z }, nil, x / tile, z / tile)
        end
    end
    for j = 0, nz - 1 do
        for i = 0, nx - 1 do
            local a = j * (nx + 1) + i
            quad(m, a, a + nx + 1, a + nx + 2, a + 1)
        end
    end
    create(name, m)
end

-- A tapered trunk whose origin is its foot, sunk half a metre into the slope.
local function trunk(name, top, radius, sides)
    local m = shape()
    for side = 0, sides do
        local a = side / sides * 2 * math.pi
        local c, s = math.cos(a), math.sin(a)
        vertex(m, { c * radius, -0.5, s * radius }, { c, 0, s }, side / sides, 0)
        vertex(m, { c * radius * 0.35, top, s * radius * 0.35 }, { c, 0, s }, side / sides, 2)
    end
    for side = 0, sides - 1 do quad(m, side * 2, side * 2 + 1, side * 2 + 3, side * 2 + 2) end
    create(name, m)
end

-- Leaf cards filling an ellipsoid, their normals out from its centre as a crown is shaded.
local function crown(name, cards, centre, wide, tall, size)
    local m = shape()
    for _ = 1, cards do
        local yaw, up = rand(0, 2 * math.pi), rand(-1, 1)
        local flat = math.sqrt(1 - up * up)
        local out = { math.cos(yaw) * flat, up, math.sin(yaw) * flat }
        local at = { out[1] * wide, centre + up * tall, out[3] * wide }
        local turn, tilt = rand(0, 2 * math.pi), rand(-0.6, 0.6)
        local side = { math.cos(turn) * size, 0, math.sin(turn) * size }
        local rise = { -math.sin(turn) * math.sin(tilt) * size, math.cos(tilt) * size, math.cos(turn) * math.sin(tilt) * size }
        local function corner(s, r)
            local pos = {}
            for k = 1, 3 do pos[k] = at[k] + s * side[k] + r * rise[k] end
            return vertex(m, pos, out, (s + 1) / 2, (1 - r) / 2)
        end
        quad(m, corner(-1, -1), corner(1, -1), corner(1, 1), corner(-1, 1))
    end
    create(name, m)
end

local function noise_map(name, scale, dark, light)
    return Texture.Bake({
        resolution = 128, seed = p.seed,
        nodes = {
            { id = "n", op = "noise", kind = "fbm", scale = scale, octaves = 4 },
            { id = "c", op = "color_ramp", inputs = { "n" },
              stops = { { pos = 0.2, color = dark }, { pos = 0.8, color = light } } },
        },
    }, "assets/textures/" .. name .. "_base_color.png", "base_color")
end
local leaves = Texture.Bake({
    resolution = 256, seed = p.seed, output = "leaves",
    nodes = {
        { id = "leaf", op = "shape", kind = "circle", size = { 0.45, 0.95 } },
        { id = "spray", op = "scatter", inputs = { "leaf" }, amount = 90, scale = 0.16, scale_jitter = 0.4, rotation_jitter = 1 },
        { id = "round", op = "shape", kind = "circle", size = { 0.96, 0.96 } },
        { id = "cut", op = "math", func = "multiply", inputs = { "spray", "round" } },
        { id = "shade", op = "noise", kind = "fbm", scale = 6, octaves = 2 },
        { id = "r", op = "map_range", inputs = { "shade" }, from_min = 0, from_max = 1, to_min = 0.10, to_max = 0.30 },
        { id = "g", op = "map_range", inputs = { "shade" }, from_min = 0, from_max = 1, to_min = 0.28, to_max = 0.50 },
        { id = "b", op = "constant", color = { 0.06, 0.06, 0.06, 1 } },
        { id = "leaves", op = "combine_rgb", inputs = { "r", "g", "b", "cut" } },
    },
}, "assets/textures/leaves_base_color.png", "base_color")
local off_path = Texture.Bake({
    resolution = 256, seed = p.seed,
    nodes = { { id = "off", op = "expression", k1 = HALF, k2 = PATH,
        expr = "step(k2 + 0.15, abs((2 * u - 1) * k1 - 7 * sin((2 * v - 1) * k1 * 0.06)))" } },
}, "assets/textures/off_path.png", "height")

Scene.New()
Shader.Bake({ pass = "surface", name = "plant", blocks = { { id = "plant_sway" } } })
Material.DefineAsset("grass", { base_color_map = noise_map("grass", 10, { 0.10, 0.17, 0.05, 1 }, { 0.22, 0.31, 0.10, 1 }), roughness = 1 })
Material.DefineAsset("dirt", { base_color_map = noise_map("dirt", 8, { 0.22, 0.16, 0.10, 1 }, { 0.42, 0.33, 0.22, 1 }), roughness = 1 })
Material.DefineAsset("bark", { base_color_map = noise_map("bark", 12, { 0.12, 0.08, 0.05, 1 }, { 0.30, 0.22, 0.15, 1 }), roughness = 0.9, shader = "plant" })
Material.DefineAsset("leaves", {
    base_color_map = leaves, render_mode = "Cutout", alpha_cutoff = 0.5, render_face = "Both", roughness = 0.8,
    transmission = 0.5, transmission_color = { 0.7, 0.9, 0.3 }, shader = "plant",
})

Material.DefineAsset("blades", {
    base_color = { 0.17, 0.27, 0.07 }, render_face = "Both", roughness = 1,
    transmission = 0.4, transmission_color = { 0.7, 0.9, 0.3 }, shader = "plant",
})

local function no_navmesh(id)
    Scene.AddComponent(id, "NavMeshModifier")
    NavMeshModifier.SetIgnoreFromBuild(id, true)
end

local function still(name, mesh, material, parent)
    local id = Scene.CreateEntity(name)
    Mesh.SetSharedMesh(id, mesh)
    Material.Set(id, material)
    if parent then Scene.SetParent(id, parent) end
    Scene.SetStatic(id, true)
    return id
end

local cells = math.ceil(HALF)
ground("hill", cells, cells, 0, 4, function(u, v) return (u * 2 - 1) * HALF, (v * 2 - 1) * HALF end)
ground("path", 4, cells * 2, 0.06, 3, function(u, v)
    local z = (v * 2 - 1) * HALF
    return path_x(z) + (u * 2 - 1) * PATH, z
end)
for name, material in pairs({ hill = "grass", path = "dirt" }) do
    local id = still(name == "hill" and "Hill" or "Path", name, material)
    no_navmesh(id)
    if name == "hill" then
        Scene.AddComponent(id, "Collider")
        Physics.SetColliderShape(id, { kind = "Mesh" })
    end
end

trunk("oak_trunk", 5, 0.28, 7)
crown("oak_crown", 60, 5.2, 2.0, 1.6, 0.9)
trunk("poplar_trunk", 7, 0.2, 7)
crown("poplar_crown", 60, 5.2, 0.9, 3.4, 0.7)
trunk("oak_trunk_far", 5, 0.28, 3)
crown("oak_crown_far", 20, 5.2, 1.8, 1.4, 1.35)
trunk("poplar_trunk_far", 7, 0.2, 3)
crown("poplar_crown_far", 20, 5.2, 0.8, 3.2, 1.05)

local function tuft(name, blades, wide, tall)
    local m = shape()
    for _ = 1, blades do
        local a, out, h = rand(0, 2 * math.pi), rand(0.02, 0.12), rand(0.6, 1) * tall
        local c, s, lean = math.cos(a), math.sin(a), rand(0.1, 0.35) * h
        local x, z = c * out, s * out
        local up = { c * 0.3, 0.95, s * 0.3 }
        local l = vertex(m, { x - s * wide, -0.05, z + c * wide }, up, 0, 1)
        local r = vertex(m, { x + s * wide, -0.05, z - c * wide }, up, 1, 1)
        local tip = vertex(m, { x + c * lean, h, z + s * lean }, up, 0.5, 0)
        for _, i in ipairs({ l, r, tip }) do m.indices[#m.indices + 1] = i end
    end
    create(name, m)
end
tuft("tuft", 7, 0.012, 0.32)
if p.grass > 0 then
    local hill = Scene.FindEntityByName("Hill")
    Scene.AddComponent(hill, "GrassRenderer")
    GrassRenderer.SetMesh(hill, "tuft")
    GrassRenderer.SetMaterial(hill, "blades")
    GrassRenderer.SetDensity(hill, p.grass)
    GrassRenderer.SetDrawDistance(hill, p.reach)
    GrassRenderer.SetMask(hill, "Texture")
    GrassRenderer.SetMaskMap(hill, off_path)
end

-- A jittered grid, filled from the middle.
local spots = {}
local n = math.floor((HALF - 3) / GAP)
for j = -n, n do
    for i = -n, n do
        local x, z = i * GAP + rand(-1.6, 1.6), j * GAP + rand(-1.6, 1.6)
        if math.abs(x - path_x(z)) > PATH + 1.2 then spots[#spots + 1] = { x, z } end
    end
end
table.sort(spots, function(a, b) return a[1] ^ 2 + a[2] ^ 2 < b[1] ^ 2 + b[2] ^ 2 end)
if #spots < p.trees then error("grove: room for " .. #spots .. " trees, not " .. p.trees) end
local wood = Scene.CreateEntity("Wood")
no_navmesh(wood)

-- `picture` is nil without a GPU adapter.
local function tree(kind, picture, shape)
    local id = still("Tree", kind .. "_trunk", "bark", wood)
    local leafy = still("Crown", kind .. "_crown", "leaves", id)
    local far_trunk = still("FarTrunk", kind .. "_trunk_far", "bark", id)
    local far_leafy = still("FarCrown", kind .. "_crown_far", "leaves", id)
    Scene.AddComponent(id, "LODGroup")
    LODGroup.SetSize(id, 8)
    LODGroup.SetRenderers(id, 0, { id, leafy })
    LODGroup.SetRenderers(id, 1, { far_trunk, far_leafy })
    LODGroup.SetLevelHeight(id, 0, 0.3)
    LODGroup.SetFadeMode(id, "CrossFade")
    if shape then
        Mesh.SetRayMesh(id, shape.mesh)
        Mesh.SetRayMeshColor(id, table.unpack(shape.color))
    end
    if picture then
        local flat = Scene.Instantiate(picture .. ".glb::" .. kind)
        Material.Set(flat, kind .. "_impostor")
        Scene.SetParent(flat, id)
        Scene.SetStatic(flat, true)
        Component.Set(flat, "Mesh", { receive_gi = "LightProbes" })
        LODGroup.SetLevelHeight(id, 1, PICTURE)
        LODGroup.SetRenderers(id, LODGroup.AddLevel(id), { flat })
        LODGroup.SetLevelHeight(id, 2, 0)
    end
    return id
end
local pictures, shapes = {}, {}
for _, kind in ipairs({ "oak", "poplar" }) do
    local model = tree(kind)
    if Editor.BakeImpostor(model, kind, { atlas = 512, height = PICTURE }) then
        pictures[kind] = "assets/impostors/" .. kind
    end
    local shaped = Editor.BakeRayMesh(model, kind)
    shapes[kind] = { mesh = Mesh.GetRayMesh(shaped), color = { Mesh.GetRayMeshColor(shaped) } }
    Scene.DestroyEntity(model)
end
for k = 1, p.trees do
    local x, z = spots[k][1], spots[k][2]
    local kind = rand(0, 1) < 0.7 and "oak" or "poplar"
    local id = tree(kind, pictures[kind], shapes[kind])
    Transform.SetPosition(id, x, height(x, z), z)
    Transform.SetRotation(id, 0, rand(0, 360), 0)
    local s = rand(0.8, 1.3)
    Transform.SetLocalScale(id, s, s, s)
end

local sun = Scene.CreateEntity("Sun", "DirectionalLight")
Light.SetMode(sun, "Realtime")
Light.SetIntensity(sun, 3)
Transform.SetRotation(sun, -40, 150, 0)

local camera = Scene.CreateEntity("Camera")
Scene.AddComponent(camera, "Camera")
Scene.AddComponent(camera, "PostProcessing")
Graphics.SetTaaActive(true)
local z = -20
Transform.SetPosition(camera, path_x(z), height(path_x(z), z) + 1.7, z)
Transform.SetRotation(camera, 0, 0, 0)

Scene.Save(SCENE)
Application.SetStartupScene(SCENE)
