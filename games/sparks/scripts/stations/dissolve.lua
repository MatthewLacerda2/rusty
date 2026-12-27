-- A monkey's head turning to dust, from its left ear across: the `Dissolve` shape sheds the
-- skin's own colours off the ragged edge of the cut, and the wind takes them.
local DEATH, EVERY = 180, 330 -- ticks
local MODEL = "assets/models/monkey.glb"
-- `drawn`: these births are the renderer's, a frame at a time, so the ticks before its shot are
-- drawn, and no count sees them.
local Dissolve = { x = 390, shot = 280, drawn = 90, start = 190, emitters = { "Monkey" } }

function Dissolve.build(kit)
    local maps = Texture.BakeMeshMaps(MODEL, { "position" }, "assets/textures/monkey_", 512)
    local mask = Texture.Bake({ resolution = 512, seed = kit.seed, nodes = {
        { id = "at", op = "image", path = maps.position, encoding = "linear" },
        { id = "n", op = "noise", kind = "fbm", scale = 24, octaves = 5 },
        { id = "out", op = "expression", inputs = { "at", "n" },
            expr = "clamp(0.02 + 0.76 * (1 - a.r) + 0.5 * (b - 0.28), 0.01, 0.97)" },
    } }, "assets/textures/monkey_mask.png", "data")
    local flake = Texture.Bake({ resolution = 64, seed = kit.seed, nodes = {
        { id = "white", op = "constant", color = { 1, 1, 1, 1 } },
        { id = "chip", op = "shape", kind = "polygon", sides = 5, size = { 0.9, 0.6 }, softness = 0.15 },
        { id = "out", op = "combine_rgb", inputs = { "white", "white", "white", "chip" } },
    } }, "assets/textures/flake.png", "base_color")
    Shader.Bake({ pass = "surface", name = "to_dust", blocks = {
        { id = "dissolve", params = { edge_width = 0.02, edge_color = { 0.03, 0.02, 0.015 } } },
    } })

    local id = Scene.Instantiate(MODEL .. "::Monkey", "Monkey")
    Transform.SetPosition(id, Dissolve.x - 0.15, 1.25, 1.5)
    Transform.SetRotation(id, 0, 8, 0)
    Transform.SetLocalScale(id, 0.8, 0.8, 0.8)
    Material.SetShader(id, "to_dust")
    Material.SetShaderTexture(id, "mask", mask)
    for name, l in pairs({ Key = { -1.6, 2.9, 3.6, 9 }, Rim = { 1.9, 2.4, -0.4, 6 } }) do
        local lamp = Scene.CreateEntity("Monkey " .. name, "PointLight")
        Transform.SetPosition(lamp, Dissolve.x + l[1], l[2], l[3])
        Light.SetMode(lamp, "Realtime")
        Light.SetIntensity(lamp, l[4])
    end
    Scene.AddComponent(id, "Particles")
    Component.Set(id, "Particles", {
        simulation = "Gpu", shape = { Dissolve = { density = 0.5 } }, seed = kit.seed,
        texture = flake, blend = "Alpha", max_particles = 200000,
        lifetime = { min = 1.4, max = 2.4 }, speed = { min = 0.05, max = 0.35 }, spread = 0.5,
        size = { min = 1.5, max = 5 }, rotation = { min = -180, max = 180 },
        rotation_speed = { keys = { { t = 0, value = 40 }, { t = 1, value = 160 } } },
        size_over_life = { keys = { { t = 0, value = 1 }, { t = 0.5, value = 0.8 }, { t = 1, value = 0.1 } } },
        color_over_life = { color_keys = { { t = 0, color = { 1, 1, 1 } }, { t = 1, color = { 0.8, 0.8, 0.8 } } },
            alpha = { keys = { { t = 0, value = 1 }, { t = 0.6, value = 1 }, { t = 1, value = 0 } } } },
        drag = { keys = { { t = 0, value = 0.8 } } },
    })
    Particles.SetForce(id, 1.1, 0.4, 0.1)
    Particles.SetNoise(id, 1.7, { frequency = 1.4, scroll_speed = 0.5, octaves = 3 })
end

local tick = 0
function Dissolve.Update()
    local t = (tick - Dissolve.start) % EVERY
    if tick < Dissolve.start then t = 0 end
    Material.SetShaderParam(Scene.FindEntityByName("Monkey"), "dissolve.amount", math.min(t / DEATH, 1))
    tick = tick + 1
end

return Dissolve
