-- A blast every `EVERY` ticks: a flash, a fireball that turns to smoke, sparks, a ring of
-- dust along the floor, tumbling debris and a light that dies away.
local EVERY = 200 -- ticks
local FADE = 30 -- ticks the light takes to die
local PEAK = 40 -- its intensity at the blast
local EMITTERS = { "BlastFlash", "Fireball", "BlastSparks", "BlastRing", "BlastChunks" }
-- The flash is gone by the shot's tick, so `emitters`, those still holding, leaves it out.
local Explosion = { x = 180, shot = 14, every = EVERY, fade = FADE,
    emitters = { "Fireball", "BlastSparks", "BlastRing", "BlastChunks" } }

local function keys(list)
    local out = {}
    for _, k in ipairs(list) do out[#out + 1] = { t = k[1], value = k[2] } end
    return { keys = out }
end

function Explosion.build(kit)
    local x = Explosion.x
    local lamp = Scene.CreateEntity("BlastLight", "PointLight")
    Transform.SetPosition(lamp, x, 1, 0.4)
    Light.SetMode(lamp, "Realtime")
    Light.SetCastShadows(lamp, false)
    Light.SetColor(lamp, 1, 0.55, 0.2)
    Light.SetRange(lamp, 8)
    Light.SetIntensity(lamp, 0)

    kit.emitter("BlastFlash", x, 0.7, 0, {
        blend = "Additive", rate = 0, burst_count = 10, max_particles = 20, seed = kit.seed + 1,
        shape = { Sphere = { radius = 0.1 } },
        lifetime = { min = 0.08, max = 0.14 }, speed = { min = 0.2, max = 1 },
        size = { min = 0.9, max = 1.7 },
        color = { min = { 1, 0.75, 0.4, 0.8 }, max = { 1, 0.95, 0.75, 1 } },
    })
    -- Alpha blended, so the same puffs glow and then darken into smoke.
    local fire = kit.emitter("Fireball", x, 0.7, 0, {
        texture = kit.cloud, rate = 0, burst_count = 45, max_particles = 90,
        shape = { Sphere = { radius = 0.35 } },
        lifetime = { min = 2.4, max = 3.3 }, speed = { min = 0.6, max = 2.4 },
        size = { min = 0.6, max = 1 }, size_over_life = keys({ { 0, 0.5 }, { 0.15, 1.2 }, { 1, 2 } }),
        drag = keys({ { 0, 0.85 } }), gravity = { 0, 0.35, 0 },
        color_over_life = {
            color_keys = {
                { t = 0, color = { 3, 1.9, 0.7 } }, { t = 0.08, color = { 2, 0.65, 0.1 } },
                { t = 0.18, color = { 0.6, 0.16, 0.04 } }, { t = 0.3, color = { 0.13, 0.11, 0.1 } },
                { t = 1, color = { 0.22, 0.22, 0.23 } },
            },
            alpha = keys({ { 0, 0.95 }, { 0.3, 0.75 }, { 0.7, 0.45 }, { 1, 0 } }),
        },
    })
    Particles.SetSoft(fire, 0.4)
    local sparks = kit.emitter("BlastSparks", x, 0.6, 0, {
        blend = "Additive", rate = 0, burst_count = 90, max_particles = 180, seed = kit.seed + 2,
        collision = "Bounce", bounciness = 0.35, shape = { Hemisphere = { radius = 0.15 } },
        lifetime = { min = 0.5, max = 1.3 }, speed = { min = 3, max = 8 },
        size = { min = 0.025, max = 0.045 }, gravity = { 0, -9.8, 0 },
        color = { min = { 1, 0.55, 0.12, 1 }, max = { 1, 0.85, 0.45, 1 } },
    })
    Particles.SetRenderMode(sparks, "stretched")
    Particles.SetStretch(sparks, 1, 0.04)
    local ring = kit.emitter("BlastRing", x, 0.18, 0, {
        texture = kit.cloud, rate = 0, burst_count = 140, max_particles = 280, seed = kit.seed + 3,
        shape = { Circle = { radius = 0.5 } }, emit_from = "Surface", spread = 0.03,
        lifetime = { min = 0.9, max = 1.5 }, speed = { min = 4, max = 5.5 },
        size = { min = 0.3, max = 0.5 }, size_over_life = keys({ { 0, 0.6 }, { 1, 1.8 } }),
        drag = keys({ { 0, 0.93 } }),
        color = { min = { 0.2, 0.16, 0.11, 0.35 }, max = { 0.32, 0.26, 0.18, 0.5 } },
    })
    Particles.SetSoft(ring, 0.2)
    local chunks = kit.emitter("BlastChunks", x, 0.4, 0, {
        rate = 0, burst_count = 35, max_particles = 70, seed = kit.seed + 4,
        collision = "Bounce", bounciness = 0.35, shape = { Hemisphere = { radius = 0.25 } },
        lifetime = { min = 1.4, max = 2.6 }, speed = { min = 2.5, max = 6 },
        size = { min = 0.06, max = 0.15 }, gravity = { 0, -9.8, 0 },
    })
    Particles.SetRenderMode(chunks, "mesh")
    Particles.SetMesh(chunks, "Box", "rubble")
end

local tick = 0
function Explosion.Update()
    local since = tick % EVERY
    if since == 0 then
        for _, name in ipairs(EMITTERS) do Particles.Burst(Scene.FindEntityByName(name)) end
    end
    local left = math.max(0, 1 - since / FADE)
    Light.SetIntensity(Scene.FindEntityByName("BlastLight"), PEAK * left * left)
    tick = tick + 1
end

return Explosion
