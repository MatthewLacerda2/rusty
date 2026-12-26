-- `Gpu` sparks falling on a flight of stairs with the `Static` collision source: they land
-- on the static geometry over every tick replayed, whether or not a frame saw it.
local Stairs = { x = 330, shot = 90, emitters = { "Landing" } }

function Stairs.build(kit)
    local x = Stairs.x
    for i = 1, 4 do
        kit.solid("Landing " .. i, "Box", "wall", x - 0.9 + 0.6 * i, 0.125 * i, 0, 0.6, 0.25 * i, 1.6)
    end
    local sparks = kit.emitter("Landing", x - 0.2, 2.1, 0.2, {
        simulation = "Gpu", blend = "Additive", rate = 1000, max_particles = 2000,
        collision = "Bounce", collision_source = "Static", bounciness = 0.45,
        direction = { 0, -1, 0 }, shape = { Box = { size = { 2.4, 0.1, 0.6 } } },
        lifetime = { min = 1.4, max = 2 }, speed = { min = 0.5, max = 1.5 },
        size = { min = 0.02, max = 0.035 }, gravity = { 0, -9.8, 0 },
        color = { min = { 1, 0.55, 0.15, 1 }, max = { 1, 0.85, 0.45, 1 } },
    })
    Particles.SetRenderMode(sparks, "stretched")
    Particles.SetStretch(sparks, 1, 0.03)
end

return Stairs
