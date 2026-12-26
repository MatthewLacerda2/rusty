-- Embers that draw their paths: thrown up in a fountain, bouncing on the floor, each with a
-- trail that outlives it.
local Trails = { x = 270, shot = 90, emitters = { "Streaks" } }

function Trails.build(kit)
    local id = kit.emitter("Streaks", Trails.x, 0.3, 0, {
        blend = "Additive", rate = 25, max_particles = 64,
        collision = "Bounce", bounciness = 0.6,
        shape = { Cone = { angle = 35, radius = 0.1 } },
        lifetime = { min = 1, max = 1.6 }, speed = { min = 3, max = 5 },
        size = { min = 0.04, max = 0.07 }, gravity = { 0, -9.8, 0 },
        color = { min = { 1, 0.55, 0.12, 1 }, max = { 1, 0.85, 0.45, 1 } },
    })
    Component.Set(id, "Particles", { trails = {
        ratio = 1, time = 0.35, min_vertex_distance = 0.05,
        style = {
            blend = "Additive",
            width = { keys = { { t = 0, value = 0.05 }, { t = 1, value = 0 } } },
            color = {
                color_keys = { { t = 0, color = { 1, 0.6, 0.2 } }, { t = 1, color = { 0.8, 0.15, 0.02 } } },
                alpha = { keys = { { t = 0, value = 1 }, { t = 1, value = 0 } } },
            },
        },
    } })
end

return Trails
