-- A monkey's head turns to dust from its left ear across (the `Dissolve` shape), then grows back
-- from the middle of its face outwards as motes settle on it.
local DEATH, GONE, BACK = 480, 120, 300 -- ticks
local MODEL = "assets/models/monkey.glb"
local MASKS = { death = "assets/textures/monkey_death.png", back = "assets/textures/monkey_back.png" }
local CHAR, WARM = { 0.03, 0.02, 0.015 }, { 0.7, 0.3, 0.1 }
-- `drawn`: these births are the renderer's, a frame at a time, so the ticks before its shot are
-- drawn, and no count sees them.
local Dissolve = { x = 390, shot = 270, drawn = 90, start = 60, loop = DEATH + GONE + BACK,
    emitters = { "Monkey" } }

-- At `tick` from Play's start: the phase, how far through it is (0 to 1), the cut.
function Dissolve.at(tick)
    local t = tick < Dissolve.start and 0 or (tick - Dissolve.start) % Dissolve.loop
    if t < DEATH then return "death", t / DEATH, t / DEATH end
    if t < DEATH + GONE then return "gone", (t - DEATH) / GONE, 1 end
    local k = (t - DEATH - GONE) / BACK
    return "back", k, 1 - k
end

function Dissolve.build(kit)
    local maps = Texture.BakeMeshMaps(MODEL, { "position" }, "assets/textures/monkey_", 512)
    local at = { id = "at", op = "image", path = maps.position, encoding = "linear" }
    kit.mask("monkey_death", { at, { id = "n", op = "noise", kind = "fbm", scale = 24, octaves = 5 } },
        "0.76 * (1 - a.r) + 0.5 * b", 0.7, 0.2, 0.004)
    kit.mask("monkey_back", { at, { id = "n", op = "noise", kind = "fbm", scale = 14, octaves = 5, seed = 7 } },
        "0.6 * b - sqrt((1.6 * (a.r - 0.5)) ^ 2 + (1.1 * (a.g - 0.5)) ^ 2 + (1 - a.b) ^ 2)", -0.2, 0.3, 0.04)
    local flake = Texture.Bake({ resolution = 64, seed = kit.seed, nodes = {
        { id = "white", op = "constant", color = { 1, 1, 1, 1 } },
        { id = "chip", op = "shape", kind = "polygon", sides = 5, size = { 0.9, 0.6 }, softness = 0.15 },
        { id = "out", op = "combine_rgb", inputs = { "white", "white", "white", "chip" } },
    } }, "assets/textures/flake.png", "base_color")
    Shader.Bake({ pass = "surface", name = "to_dust", blocks = {
        { id = "dissolve", params = { edge_width = 0.03, edge_color = CHAR } },
    } })

    local x, y, z = Dissolve.x - 0.15, 1.25, 1.5
    local function paint(hair, face, ear, eye)
        return string.format("mix(mix(mix(%g, %g, smoothstep(0.77, 0.85, a.b)), %g, " ..
            "smoothstep(0.35, 0.39, abs(a.r - 0.5)) * step(a.b, 0.3)), %g, step(0.745, u) * step(v, 0.51))",
            hair, face, ear, eye)
    end
    Material.DefineAsset("Monkey", { maps = { resolution = 512, seed = kit.seed, nodes = { at,
        { id = "paint", op = "expression", inputs = { "at" }, r = paint(0.16, 0.62, 0.7, 0.9),
            g = paint(0.07, 0.36, 0.3, 0.9), b = paint(0.03, 0.2, 0.22, 0.85) },
    }, outputs = { base_color = "paint" } }, metallic = 0.0, roughness = 0.7, render_face = "Both" })
    local id = Scene.Instantiate(MODEL .. "::Monkey", "Monkey")
    Transform.SetPosition(id, x, y, z)
    Transform.SetRotation(id, 0, 8, 0)
    Transform.SetLocalScale(id, 0.8, 0.8, 0.8)
    Material.SetShader(id, "to_dust")
    Material.SetShaderTexture(id, "mask", MASKS.death)
    kit.lamps("Monkey", Dissolve.x, { Key = { -1.6, 2.9, 3.6, 9 }, Rim = { 1.9, 2.4, -0.4, 6 } })
    Scene.AddComponent(id, "Particles")
    Component.Set(id, "Particles", {
        simulation = "Gpu", shape = { Dissolve = { density = 0.9 } }, seed = kit.seed,
        texture = flake, blend = "Alpha", max_particles = 200000,
        lifetime = { min = 2, max = 3.6 }, speed = { min = 0.05, max = 0.35 }, spread = 0.5,
        size = { min = 1.5, max = 5 }, rotation = { min = -180, max = 180 },
        rotation_speed = { keys = { { t = 0, value = 40 }, { t = 1, value = 160 } } },
        size_over_life = { keys = { { t = 0, value = 1 }, { t = 0.5, value = 0.8 }, { t = 1, value = 0.1 } } },
        color_over_life = { color_keys = { { t = 0, color = { 1, 1, 1 } }, { t = 1, color = { 0.8, 0.8, 0.8 } } },
            alpha = { keys = { { t = 0, value = 1 }, { t = 0.6, value = 1 }, { t = 1, value = 0 } } } },
        drag = { keys = { { t = 0, value = 0.8 } } },
    })
    Particles.SetForce(id, 0.9, 0.35, 0.1)
    Particles.SetNoise(id, 1.5, { frequency = 1.4, scroll_speed = 0.5, octaves = 3 })

    local motes = kit.emitter("Monkey motes", x, y, z + 0.2, {
        simulation = "Gpu", blend = "Additive", rate = 0, max_particles = 4000,
        shape = { Sphere = { radius = 1.25 } }, emit_from = "Surface",
        lifetime = { min = 1, max = 1.5 }, speed = { min = 0, max = 0.1 },
        size = { min = 0.006, max = 0.014 },
        color = { min = { 1, 0.6, 0.3, 0.5 }, max = { 1, 0.8, 0.55, 0.9 } },
        color_over_life = { alpha = { keys = { { t = 0, value = 0 }, { t = 0.3, value = 1 },
            { t = 0.85, value = 1 }, { t = 1, value = 0 } } } },
        drag = { keys = { { t = 0, value = 0.8 } } },
    })
    Particles.SetAttract(motes, 3.2, { radius = 4 })
    Particles.SetNoise(motes, 0.5, { frequency = 1.2, scroll_speed = 0.4, octaves = 2 })
end

local tick, was = 0, nil
function Dissolve.Update()
    local phase, k, amount = Dissolve.at(tick)
    local head, motes = Scene.FindEntityByName("Monkey"), Scene.FindEntityByName("Monkey motes")
    if phase ~= was then -- the masks change places while nothing, or all of it, is drawn
        if phase ~= "gone" then
            Material.SetShaderTexture(head, "mask", MASKS[phase])
            Material.SetShaderParam(head, "dissolve.edge_color", phase == "back" and WARM or CHAR)
        end
        was = phase
    end
    Material.SetShaderParam(head, "dissolve.amount", amount)
    -- A mote flies for over a second, so they lead the skin.
    local flying = phase == "gone" and k > 0.7 or phase == "back" and k < 0.7
    Particles.SetRate(motes, flying and 1200 or 0)
    tick = tick + 1
end

return Dissolve
