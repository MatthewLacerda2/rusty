-- A dust burst off the floor, slowed by drag.
local EVERY = 120 -- ticks
local Dust = { x = 60, shot = 30, emitters = { "Dust" } }

function Dust.build(kit)
    local id = kit.emitter("Dust", Dust.x, 0.15, 0, {
        texture = kit.cloud, rate = 0, burst_count = 80, max_particles = 240,
        shape = { Hemisphere = { radius = 0.3 } },
        lifetime = { min = 1, max = 1.8 }, speed = { min = 1, max = 3.5 },
        size = { min = 0.3, max = 0.7 }, size_over_life = { keys = { { t = 0, value = 0.5 }, { t = 1, value = 1.8 } } },
        drag = { keys = { { t = 0, value = 0.9 } } }, gravity = { 0, -0.3, 0 },
        color = { min = { 0.55, 0.45, 0.32, 0.35 }, max = { 0.75, 0.62, 0.45, 0.55 } },
    })
    Particles.SetSoft(id, 0.3)
    Particles.SetLit(id, true)
end

local tick = 0
function Dust.Update()
    if tick % EVERY == 0 then Particles.Burst(Scene.FindEntityByName("Dust")) end
    tick = tick + 1
end

return Dust
