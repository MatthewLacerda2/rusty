-- Mesh particles: a `Cpu` emitter's tumbling rubble, bouncing on the floor.
local EVERY = 90 -- ticks
local Debris = { x = 30, shot = 40, emitters = { "Rubble" } }

function Debris.build(kit)
    local id = kit.emitter("Rubble", Debris.x, 0.3, 0, {
        rate = 0, burst_count = 60, max_particles = 240, collision = "Bounce", bounciness = 0.4,
        shape = { Hemisphere = { radius = 0.2 } },
        lifetime = { min = 1.5, max = 2.5 }, speed = { min = 2, max = 5 },
        size = { min = 0.06, max = 0.16 }, gravity = { 0, -9.8, 0 },
    })
    Particles.SetRenderMode(id, "mesh")
    Particles.SetMesh(id, "Box", "rubble")
end

local tick = 0
function Debris.Update()
    if tick % EVERY == 0 then Particles.Burst(Scene.FindEntityByName("Rubble")) end
    tick = tick + 1
end

return Debris
