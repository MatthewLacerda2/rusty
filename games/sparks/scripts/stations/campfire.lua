-- Flame and embers (additive) under rising lit smoke.
local Campfire = { x = 0, shot = 150, emitters = { "Flame", "Embers", "FireSmoke" } }

function Campfire.build(kit)
    local x = Campfire.x
    for i, yaw in ipairs({ 0, 60, 120 }) do
        local log = kit.solid("Log" .. i, "Box", "crate", x, 0.08, 0, 0.9, 0.12, 0.14)
        Transform.SetRotation(log, 0, yaw, 0)
    end
    kit.emitter("Flame", x, 0.2, 0, {
        blend = "Additive", rate = 70, max_particles = 128,
        shape = { Cone = { angle = 8, radius = 0.22 } },
        lifetime = { min = 0.5, max = 0.9 }, speed = { min = 0.6, max = 1.4 },
        size = { min = 0.3, max = 0.55 }, size_over_life = { keys = { { t = 0, value = 1 }, { t = 1, value = 0.25 } } },
        color = { min = { 1, 0.42, 0.08, 0.55 }, max = { 1, 0.6, 0.15, 0.75 } },
    })
    kit.emitter("Embers", x, 0.4, 0, {
        blend = "Additive", rate = 18, max_particles = 128,
        shape = { Cone = { angle = 25, radius = 0.2 } },
        lifetime = { min = 1, max = 2 }, speed = { min = 0.8, max = 2.2 },
        size = { min = 0.025, max = 0.05 }, gravity = { 0, 0.3, 0 },
        color = { min = { 1, 0.5, 0.1, 1 }, max = { 1, 0.75, 0.25, 1 } },
    })
    local smoke = kit.emitter("FireSmoke", x, 1.1, 0, {
        texture = kit.cloud, rate = 9, max_particles = 64,
        shape = { Sphere = { radius = 0.15 } },
        lifetime = { min = 2.5, max = 3.5 }, speed = { min = 0.4, max = 0.7 },
        size = { min = 0.4, max = 0.6 }, size_over_life = { keys = { { t = 0, value = 0.7 }, { t = 1, value = 2.2 } } },
        color = { min = { 0.5, 0.5, 0.52, 0.45 }, max = { 0.65, 0.65, 0.68, 0.6 } },
    })
    Particles.SetLit(smoke, true)
    Particles.SetSoft(smoke, 0.4)
end

return Campfire
