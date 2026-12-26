-- `Gpu` sparks falling on a flight of stairs, bouncing on what the camera sees. It holds
-- about the recipe's `load`, so a desktop times 100000 colliding particles here. They
-- collide over the ticks a frame is drawn for, so a `Harness.Step` alone lets them fall through.
local Collide = { x = 210, shot = 90, emitters = { "Shower" } }

function Collide.build(kit)
    local x = Collide.x
    for i = 1, 4 do
        kit.solid("Stair " .. i, "Box", "wall", x - 0.9 + 0.6 * i, 0.125 * i, 0, 0.6, 0.25 * i, 1.6)
    end
    local shower = kit.emitter("Shower", x - 0.2, 2.1, 0.2, {
        simulation = "Gpu", blend = "Additive", rate = kit.load // 2,
        max_particles = 2 * kit.load,
        collision = "Bounce", bounciness = 0.45,
        direction = { 0, -1, 0 }, shape = { Box = { size = { 2.4, 0.1, 0.6 } } },
        lifetime = { min = 1.4, max = 2 }, speed = { min = 0.5, max = 1.5 },
        size = { min = 0.02, max = 0.035 }, gravity = { 0, -9.8, 0 },
        color = { min = { 1, 0.55, 0.15, 1 }, max = { 1, 0.85, 0.45, 1 } },
    })
    Particles.SetRenderMode(shower, "stretched")
    Particles.SetStretch(shower, 1, 0.03)
end

return Collide
