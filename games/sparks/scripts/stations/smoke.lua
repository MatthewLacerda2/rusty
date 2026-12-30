-- Dense lit smoke from two sides, its puffs crossing in the middle, under one lamp.
local Smoke = { x = 150, shot = 180, emitters = { "SmokeLeft", "SmokeRight" } }

function Smoke.build(kit)
    local x = Smoke.x
    local lamp = Scene.CreateEntity("SmokeLamp", "PointLight")
    Transform.SetPosition(lamp, x, 3, 1)
    Light.SetMode(lamp, "Realtime")
    Light.SetCastShadows(lamp, false)
    Light.SetColor(lamp, 1, 0.8, 0.6)
    Light.SetIntensity(lamp, 6)
    local sides = {
        { name = "SmokeLeft", side = -1, color = { 0.75, 0.75, 0.78, 0.6 } },
        { name = "SmokeRight", side = 1, color = { 0.45, 0.5, 0.62, 0.6 } },
    }
    for i, s in ipairs(sides) do
        local id = kit.emitter(s.name, x + 2 * s.side, 0.5, 0, {
            texture = kit.cloud, rate = 25, max_particles = 128, seed = kit.seed + i,
            direction = { -s.side, 0.35, 0 }, shape = { Sphere = { radius = 0.25 } },
            lifetime = { min = 3, max = 4 }, speed = { min = 0.9, max = 1.3 },
            size = { min = 0.5, max = 0.8 }, size_over_life = { keys = { { t = 0, value = 0.6 }, { t = 1, value = 1.8 } } },
            color = { min = s.color, max = s.color },
            color_over_life = { alpha = { keys = { { t = 0, value = 0 }, { t = 0.1, value = 1 },
                { t = 0.7, value = 0.8 }, { t = 1, value = 0 } } } },
        })
        Particles.SetSoft(id, 0.5)
        Particles.SetLit(id, true)
    end
end

return Smoke
