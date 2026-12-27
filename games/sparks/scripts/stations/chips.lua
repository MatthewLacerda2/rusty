-- `Gpu` mesh particles: a panel blown to chips that tumble, bounce off the static scene and lie
-- still. It stands again as the next round starts.
local EVERY, BLAST = 240, 60 -- ticks; the blast's tick in a round
local Chips = { x = 450, shot = 100, emitters = { "Chips" } }

local WIDE, TALL, THICK = 2.4, 1.8, 0.12

function Chips.build(kit)
    local panel = kit.solid("Panel", "Box", "rubble", Chips.x, TALL / 2, 0, WIDE, TALL, THICK)
    Scene.SetStatic(panel, false) -- gone from Play's blast on, so in no ray's way
    local id = kit.emitter("Chips", Chips.x, TALL / 2, 0, {
        simulation = "Gpu", rate = 0, burst_count = kit.chips, max_particles = kit.chips,
        collision = "Bounce", collision_source = "Static", bounciness = 0.35,
        shape = { Box = { size = { WIDE, TALL, THICK } } },
        direction = { 0, 0.25, 1 }, spread = 0.8, speed = { min = 0.5, max = 5 },
        lifetime = { min = 2.9, max = 2.9 }, gravity = { 0, -9.8, 0 },
        size = { min = 0.02, max = 0.09 }, rotation = { min = 0, max = 360 },
        rotation_speed = { keys = { { t = 0, value = 500 } } },
    })
    Particles.SetRenderMode(id, "mesh")
    Particles.SetMesh(id, "Box", "rubble")
    kit.lamps("Chips", Chips.x, { key = { 1.6, 2.6, 2.4, 6 } })
end

local tick, panel = 0, nil
function Chips.Update()
    panel = panel or Scene.FindEntityByName("Panel")
    local at = tick % EVERY
    if at == 0 then Scene.SetActive(panel, true) end
    if at == BLAST then
        Scene.SetActive(panel, false)
        Particles.Burst(Scene.FindEntityByName("Chips"))
    end
    tick = tick + 1
end

return Chips
