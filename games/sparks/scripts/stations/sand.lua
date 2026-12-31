-- A sandcastle crumbles into grains (the `Dissolve` shape) that lie on the static scene while a
-- mound swells under them, then rises as others swirl up off it.
local FALL, REST, RISE, STAND = 360, 120, 360, 120 -- ticks
local MODEL = "assets/models/castle.glb"
local MASKS = { fall = "assets/textures/castle_fall.png", rise = "assets/textures/castle_rise.png" }
local HEIGHT = 1.75 -- m, the castle's
-- `drawn`: its window follows the `dissolve` station's.
local Sand = { x = 420, shot = 360, drawn = 84, start = 60, loop = FALL + REST + RISE + STAND,
    emitters = { "Castle" } }

local function smooth(from, to, v)
    local t = math.max(0, math.min(1, (v - from) / (to - from)))
    return t * t * (3 - 2 * t)
end

-- At `tick` from Play's start: the phase, how far through it is (0 to 1), the cut, the mound.
function Sand.at(tick)
    local t = tick < Sand.start and 0 or (tick - Sand.start) % Sand.loop
    if t < FALL then return "fall", t / FALL, t / FALL, smooth(0.08, 1.1, t / FALL) end
    t = t - FALL
    if t < REST then return "rest", t / REST, 1, smooth(0.08, 1.1, 1 + t / FALL) end
    t = t - REST
    if t < RISE then return "rise", t / RISE, 1 - t / RISE, 1 - smooth(0, 0.95, t / RISE) end
    return "stand", (t - RISE) / STAND, 0, 0
end

-- A lumpy heap 1 m in radius, its rim buried.
local function mound()
    local RINGS, SIDES = 20, 48
    local positions, uvs, indices = {}, {}, {}
    for r = 0, RINGS do
        for s = 0, SIDES - 1 do
            local a, d = 2 * math.pi * s / SIDES, r / RINGS
            local reach = d * (1 + 0.09 * math.sin(3 * a + 1) + 0.05 * math.sin(7 * a))
            local x, z = reach * math.cos(a), reach * math.sin(a)
            local lump = 0.05 * math.sin(6 * x + 2) * math.sin(5 * z) + 0.02 * math.sin(17 * x) * math.sin(15 * z + 1)
            local y = 0.34 * (0.5 + 0.5 * math.cos(math.pi * d)) ^ 0.9 + lump * (1 - d) - 0.03 * d
            for _, v in ipairs({ x, y, z }) do positions[#positions + 1] = v end
            uvs[#uvs + 1], uvs[#uvs + 2] = x, z
            if r < RINGS then
                local here, on = r * SIDES + s, r * SIDES + (s + 1) % SIDES
                for _, i in ipairs({ here, on, on + SIDES, here, on + SIDES, here + SIDES }) do
                    indices[#indices + 1] = i
                end
            end
        end
    end
    Mesh.Create("mound", { positions = positions, indices = indices, uvs = uvs })
end

function Sand.build(kit)
    local x, z = Sand.x, 0.9
    -- The model's UV is a cylinder: `v` here runs from the spire down to the foot.
    kit.mask("castle_fall", {
        { id = "large", op = "noise", kind = "perlin", scale = 4 },
        { id = "small", op = "noise", kind = "fbm", scale = 24, octaves = 4, seed = 3 },
    }, "0.6 * v + 0.9 * a + 0.35 * b", 0.93, 0.2, 0.004)
    kit.mask("castle_rise", {
        { id = "large", op = "noise", kind = "perlin", scale = 3, seed = 11 },
        { id = "small", op = "noise", kind = "fbm", scale = 14, octaves = 4, seed = 12 },
    }, "0.9 * v + 0.5 * a + 0.25 * b", 0.83, 0.25, 0.04)
    local grain = Texture.Bake({ resolution = 32, seed = kit.seed, nodes = {
        { id = "white", op = "constant", color = { 1, 1, 1, 1 } },
        { id = "dot", op = "shape", kind = "circle", size = { 0.9, 0.9 }, softness = 0.15 },
        { id = "out", op = "combine_rgb", inputs = { "white", "white", "white", "dot" } },
    } }, "assets/textures/grain.png", "base_color")
    Shader.Bake({ pass = "surface", name = "to_sand", blocks = {
        { id = "dissolve", params = { edge_width = 0.02, edge_color = { 0.2, 0.13, 0.07 } } },
    } })

    Material.DefineAsset("Sand", { base_color = { 0.55, 0.4, 0.22 },
        metallic = 0.0, roughness = 0.95, render_face = "Both" })
    local id = Scene.Instantiate(MODEL .. "::Castle", "Castle")
    Transform.SetPosition(id, x, 0, z)
    Transform.SetRotation(id, 0, 25, 0)
    Transform.SetLocalScale(id, 0.85, 0.85, 0.85)
    Material.SetShader(id, "to_sand")
    Material.SetShaderTexture(id, "mask", MASKS.fall)
    kit.lamps("Castle", x, { Key = { -2.2, 3, 3.4, 10 }, Rim = { 2.2, 2.4, -0.8, 6 } })
    Scene.AddComponent(id, "Particles")
    Component.Set(id, "Particles", {
        simulation = "Gpu", shape = { Dissolve = { density = 1 } }, seed = kit.seed,
        texture = grain, blend = "Alpha", max_particles = 250000,
        collision = "Bounce", collision_source = "Static", bounciness = 0.2,
        lifetime = { min = 7.5, max = 9.5 }, speed = { min = 0.05, max = 0.9 }, spread = 1.2,
        size = { min = 1.2, max = 2.4 }, gravity = { 0, -5, 0 },
        drag = { keys = { { t = 0, value = 0.4 } } },
    })
    Particles.SetVortex(id, 0, { pull = 0.3 })

    mound()
    Material.DefineAsset("heap", { roughness = 0.95, maps = { resolution = 512, seed = kit.seed, nodes = {
        { id = "n", op = "noise", kind = "fbm", scale = 60, octaves = 3 },
        { id = "colour", op = "expression", inputs = { "n" },
            r = "0.57 * (0.55 + 0.9 * a)", g = "0.41 * (0.55 + 0.9 * a)", b = "0.23 * (0.55 + 0.9 * a)" },
        { id = "bumps", op = "bump_to_normal", inputs = { "n" }, strength = 2 },
    }, outputs = { base_color = "colour", normal = "bumps" } } })
    local heap = Scene.CreateEntity("Heap")
    Mesh.SetSharedMesh(heap, "mound")
    Material.Set(heap, "heap")
    Transform.SetPosition(heap, x, -0.02, z)
    Transform.SetLocalScale(heap, 1, 0.01, 1)
    Scene.SetStatic(heap, true) -- for the grains
    -- A Static mesh's shadow is baked once: a moving child casts it.
    Component.Set(heap, "Mesh", { cast_shadows = "Off" })
    local shadow = Scene.CreateEntity("Heap shadow")
    Scene.SetParent(shadow, heap)
    Mesh.SetSharedMesh(shadow, "mound")
    Component.Set(shadow, "Mesh", { cast_shadows = "ShadowsOnly" })

    local rising = kit.emitter("Rising sand", x, 0.05, z, {
        simulation = "Gpu", blend = "Alpha", rate = 0, max_particles = 20000, texture = grain,
        shape = { Circle = { radius = 1 } }, speed = { min = 0.05, max = 0.3 },
        lifetime = { min = 1.2, max = 2.2 }, size = { min = 0.005, max = 0.011 },
        color = { min = { 0.14, 0.1, 0.055, 1 }, max = { 0.36, 0.25, 0.13, 1 } },
        drag = { keys = { { t = 0, value = 2.5 } } },
    })
    Particles.SetVortex(rising, 2.6)
    Particles.SetForce(rising, 0, 1.4, 0)
    Particles.SetNoise(rising, 1, { frequency = 1.5, scroll_speed = 0.3, octaves = 2 })
end

local tick, was = 0, nil
function Sand.Update()
    local phase, k, amount, heaped = Sand.at(tick)
    local castle, heap = Scene.FindEntityByName("Castle"), Scene.FindEntityByName("Heap")
    local rising = Scene.FindEntityByName("Rising sand")
    if phase ~= was then
        if MASKS[phase] then Material.SetShaderTexture(castle, "mask", MASKS[phase]) end
        was = phase
    end
    Material.SetShaderParam(castle, "dissolve.amount", amount)
    local wide = 0.7 + 0.45 * heaped
    Transform.SetLocalScale(heap, wide, math.max(heaped, 0.01), wide)
    local lifting = phase == "rest" and k > 0.7 or phase == "rise" and k < 0.8
    Particles.SetRate(rising, lifting and 9000 or 0)
    Particles.SetAttract(rising, 3, { y = HEIGHT * (phase == "rise" and 0.8 * k or 0), radius = 4 })
    tick = tick + 1
end

return Sand
