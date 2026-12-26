-- The `Mesh` shape: a swaying dummy of primitives burns from its own surface, the births
-- taken from where it stands this tick.
local Surface = { x = 210, shot = 120, emitters = { "TorsoFire", "HeadFire" } }

function Surface.build(kit)
    local x = Surface.x
    local torso = kit.solid("Dummy", "Capsule", "iron", x, 1.0, 0, 0.8, 1.0, 0.8)
    local head = kit.solid("DummyHead", "Sphere", "iron", x, 2.3, 0, 0.55, 0.55, 0.55)
    Scene.SetStatic(torso, false)
    Scene.SetStatic(head, false)
    local function burn(name, target, rate)
        kit.emitter(name, x, 1.0, 0, {
            blend = "Additive", rate = rate, max_particles = 512,
            shape = { Mesh = { target = target } }, spread = 0.2,
            lifetime = { min = 0.3, max = 0.6 }, speed = { min = 0.2, max = 0.5 },
            size = { min = 0.14, max = 0.28 }, gravity = { 0, 2.5, 0 },
            size_over_life = { keys = { { t = 0, value = 1 }, { t = 1, value = 0.3 } } },
            color = { min = { 1, 0.35, 0.05, 0.5 }, max = { 1, 0.65, 0.15, 0.7 } },
        })
    end
    burn("TorsoFire", torso, 500)
    burn("HeadFire", head, 150)
end

local tick = 0
function Surface.Update()
    local dx = 0.5 * math.sin(tick / 30)
    Transform.SetPosition(Scene.FindEntityByName("Dummy"), Surface.x + dx, 1.0, 0)
    Transform.SetPosition(Scene.FindEntityByName("DummyHead"), Surface.x + dx, 2.3, 0)
    tick = tick + 1
end

return Surface
