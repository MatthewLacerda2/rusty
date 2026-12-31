-- The city's textured surfaces. Streets are projected in world space, so segments join;
-- the kit's UVs are in metres.
local Surfaces = {}

local RESOLUTION = 512
local LIBRARY = "engine/textures/library/"

local function outputs(color, normal, roughness)
    return { base_color = color, normal = normal, roughness = roughness }
end

local function asphalt(seed)
    local maps = outputs("a", "a.normal", "a.roughness")
    maps.occlusion = "a.occlusion"
    return { resolution = RESOLUTION, seed = seed, outputs = maps, nodes = {
        -- Worn, its tar patches repeat down the avenue. `tile_m` is the material's `world_size`.
        { id = "a", op = "graph", path = LIBRARY .. "asphalt.graph.json", params = { wear = 0, tile_m = 2 } },
    } }
end

-- Flags 1.5 m a side.
local function sidewalk(seed)
    return { resolution = RESOLUTION, seed = seed, outputs = outputs("color", "normal", "rough"), nodes = {
        { id = "flag", op = "shape", kind = "rect", size = { 0.99, 0.99 } },
        { id = "flags", op = "tile", count = 2, inputs = { "flag" } },
        { id = "mottle", op = "noise", kind = "fbm", scale = 4, octaves = 5 },
        { id = "grain", op = "noise", kind = "fbm", scale = 96, octaves = 2, seed = 1 },
        { id = "face", op = "expression", expr = "0.55 * a + 0.45 * b", inputs = { "mottle", "grain" } },
        { id = "concrete", op = "color_ramp", inputs = { "face" }, stops = {
            { pos = 0.35, color = "#8d8a83" }, { pos = 0.65, color = "#aeaba3" } } },
        { id = "joint", op = "constant", color = "#55524c" },
        { id = "color", op = "mix", mode = "mix", inputs = { "joint", "concrete", "flags" } },
        { id = "relief", op = "expression", expr = "0.8 * a + 0.2 * b", inputs = { "flags", "grain" } },
        { id = "normal", op = "bump_to_normal", strength = 0.004, inputs = { "relief" } },
        { id = "rough", op = "map_range", from_min = 0, from_max = 1, to_min = 0.8, to_max = 0.95,
          inputs = { "face" } },
    } }
end

-- A texture multiplies the material's colour, so the kit's bake near white.
local function pale(source, low)
    return { id = "color", op = "map_range", from_min = 0, from_max = 1, to_min = low, to_max = 1,
             inputs = { source } }
end

local function paled(seed, graph, params, low, extra)
    local nodes = {
        { id = "g", op = "graph", path = LIBRARY .. graph .. ".graph.json", params = params },
        { id = "bw", op = "rgb_to_bw", inputs = { "g" } },
        { id = "level", op = "auto_levels", inputs = { "bw" } },
        pale("level", low),
    }
    local maps = outputs("color", "g.normal", "g.roughness")
    for slot, name in pairs(extra or {}) do maps[slot] = name end
    return { resolution = RESOLUTION, seed = seed, outputs = maps, nodes = nodes }
end

-- Ashlar blocks 0.6 m by 0.3 m.
local function stone(seed)
    return { resolution = RESOLUTION, seed = seed, outputs = outputs("color", "normal", "rough"), nodes = {
        { id = "blocks", op = "brick", rows = 4, cols = 2, mortar = 0.02 },
        { id = "tone", op = "brick", rows = 4, cols = 2, mortar = 0.02, output = "random" },
        { id = "grain", op = "noise", kind = "fbm", scale = 16, octaves = 5 },
        { id = "face", op = "expression", expr = "a * (0.35 * b + 0.65 * c)",
          inputs = { "blocks", "tone", "grain" } },
        { id = "color", op = "map_range", from_min = 0, from_max = 0.7, to_min = 0.62, to_max = 1,
          inputs = { "face" } },
        { id = "relief", op = "expression", expr = "a * (0.9 + 0.2 * b)", inputs = { "blocks", "grain" } },
        { id = "normal", op = "bump_to_normal", strength = 0.006, inputs = { "relief" } },
        { id = "rough", op = "map_range", from_min = 0, from_max = 1, to_min = 0.75, to_max = 0.95,
          inputs = { "grain" } },
    } }
end

local function world(name, size, maps)
    Material.DefineAsset(name, { uv_mapping = "Triplanar", world_size = size, roughness = 1, maps = maps })
end

-- `pavement` is the sidewalks and the lots' ground.
function Surfaces.streets(seed)
    world("asphalt", 2, asphalt(seed))
    world("pavement", 3, sidewalk(seed))
end

-- Metres one repeat covers, and the recipe.
local KIT = {
    brick = { 1, function(seed)
        return paled(seed, "brick_wall", { tint = "#9a9a9a", wear = 0.3, tile_m = 1 }, 0.55,
            { occlusion = "g.occlusion" })
    end },
    stone = { 1.2, stone },
    metal = { 1, function(seed)
        return paled(seed, "metal_painted_worn", { tint = "#b0b0b0", wear = 0.15, tile_m = 1 }, 0.75)
    end },
}

KIT.red_brick, KIT.brownstone = KIT.brick, KIT.stone

function Surfaces.kit(name, material, seed, color)
    local size, maps = KIT[name][1], KIT[name][2]
    local asset = { tiling = { 1 / size, 1 / size }, roughness = 1, maps = maps(seed),
        base_color = color }
    -- Rails.
    if name == "metal" then asset.render_face = "Both" end
    Material.DefineAsset(material, asset)
end

return Surfaces
