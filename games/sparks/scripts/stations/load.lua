-- One `Gpu` emitter holding the recipe's `load` particles: `load` births a second, each living a
-- hair over one, so it holds them from tick 61, the bench's warm-up.
local Load = { x = 90, shot = 90, emitters = { "Load" } }

function Load.build(kit)
    kit.emitter("Load", Load.x, 1.4, -0.5, {
        simulation = "Gpu", blend = "Additive", rate = kit.load,
        max_particles = 2 * kit.load, -- room: a full emitter swallows a tick's births
        shape = { Box = { size = { 4, 2, 2 } } },
        lifetime = { min = 1.01, max = 1.01 }, speed = { min = 0.1, max = 0.5 },
        size = { min = 0.02, max = 0.04 },
        color = { min = { 0.15, 0.45, 1, 0.8 }, max = { 0.5, 0.8, 1, 0.8 } },
    })
end

return Load
