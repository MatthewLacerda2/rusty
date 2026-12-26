-- Hot motes over a bare floor, each carrying a point light (`--param lights=` how many, 0 none).
local Embers = { x = 210, shot = 120, emitters = { "Motes" } }

function Embers.build(kit)
    local motes = kit.emitter("Motes", Embers.x, 0.45, 0, {
        blend = "Additive", rate = 60, max_particles = 256, spread = 0.2,
        shape = { Box = { size = { 5, 0.3, 2.5 } } },
        lifetime = { min = 1.6, max = 2.4 }, speed = { min = 0.05, max = 0.25 },
        size = { min = 0.05, max = 0.07 },
        color = { min = { 1, 0.35, 0.05, 1 }, max = { 1, 0.65, 0.2, 1 } },
    })
    Particles.SetLights(motes, kit.lights > 0, { max_lights = kit.lights, range = 15, intensity = 3 })
end

return Embers
