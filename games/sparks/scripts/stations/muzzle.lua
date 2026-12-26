-- A muzzle flash at a gun's tip and sparks off the steel plate it fires at.
local EVERY = 30 -- ticks
local Muzzle = { x = 120, shot = 33, emitters = { "Flash", "Sparks" } }

function Muzzle.build(kit)
    local x = Muzzle.x
    kit.solid("Gun", "Box", "iron", x - 1.6, 1.1, 0, 0.7, 0.14, 0.1)
    kit.solid("Grip", "Box", "iron", x - 1.85, 0.92, 0, 0.12, 0.3, 0.1)
    kit.solid("Stand", "Box", "crate", x - 1.75, 0.38, 0, 0.5, 0.76, 0.5)
    kit.solid("Plate", "Box", "iron", x + 1.7, 1.1, 0, 0.2, 1.6, 1.4)
    kit.emitter("Flash", x - 1.18, 1.1, 0, {
        blend = "Additive", rate = 0, burst_count = 12, max_particles = 24,
        direction = { 1, 0, 0 }, shape = { Cone = { angle = 20, radius = 0.02 } },
        lifetime = { min = 0.06, max = 0.1 }, speed = { min = 0.5, max = 3 },
        size = { min = 0.2, max = 0.4 },
        color = { min = { 1, 0.6, 0.2, 0.8 }, max = { 1, 0.9, 0.5, 1 } },
    })
    local sparks = kit.emitter("Sparks", x + 1.57, 1.1, 0, {
        blend = "Additive", rate = 0, burst_count = 50, max_particles = 200,
        collision = "Bounce", bounciness = 0.35,
        direction = { -1, 0, 0 }, shape = { Hemisphere = { radius = 0.04 } },
        lifetime = { min = 0.4, max = 0.9 }, speed = { min = 1.5, max = 4.5 },
        size = { min = 0.02, max = 0.035 }, gravity = { 0, -9.8, 0 },
        color = { min = { 1, 0.6, 0.15, 1 }, max = { 1, 0.85, 0.45, 1 } },
    })
    Particles.SetRenderMode(sparks, "stretched")
    Particles.SetStretch(sparks, 1, 0.04)
end

local tick = 0
function Muzzle.Update()
    if tick % EVERY == 0 then
        Particles.Burst(Scene.FindEntityByName("Flash"))
        Particles.Burst(Scene.FindEntityByName("Sparks"))
    end
    tick = tick + 1
end

return Muzzle
