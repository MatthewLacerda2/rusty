-- One sound through a wall that changes: thicker is quieter, and glass, wood and concrete of the
-- same thickness each have their own level.

Harness.Step(1) -- enter Play: the scripts start
Scene.GetScript(Scene.FindEntityByName("Match"), "match").over = true
Scene.SetActive(Scene.FindEntityByName("Player"), false)
-- High over the arena: the wall is all there is, with no way round it.
local camera = Scene.FindEntityByName("Camera")
Transform.SetPosition(camera, 10, 60, 10)
Transform.SetRotation(camera, 0, 180, 0)
local radio = Scene.CreateEntity("Radio")
Transform.SetPosition(radio, 10, 60, 18)
Scene.AddComponent(radio, "AudioSource")
Component.Set(radio, "AudioSource", {
    clip = "assets/sounds/shot.wav", loop = true, spatial_blend = 1,
    initial_distance = 20, final_distance = 80,
})
Audio.Play(radio)

local wall
local function through(what, thick, blocking)
    if wall then Scene.DestroyEntity(wall) end
    wall = Scene.CreateEntity("TestWall")
    Transform.SetPosition(wall, 10, 60, 14)
    Scene.AddComponent(wall, "Collider")
    Physics.SetColliderShape(wall, { kind = "Box", x = 20, y = 10, z = thick })
    Physics.SetPhysicsMaterial(wall, 0.5, 0, nil, nil, nil, blocking)
    Harness.Step(25)
    local gain, _, _, occlusion = Audio.GetSpatial(radio)
    Harness.Log(string.format("%s, %.2f m: gain %.3f (%.1f dB)", what, thick, gain,
        20 * math.log(gain, 10)))
    Harness.Expect(occlusion == 1, what .. " is in the way")
    return gain
end

local concrete = through("concrete", 0.05, 1)
local bunker = through("concrete", 1, 1)
local wood = through("wood", 0.05, 0.5)
local glass = through("glass", 0.05, 0.25)
Harness.Expect(concrete < 0.35, "a thin wall muffles no less than it did")
Harness.Expect(bunker < concrete / 3, "a metre of it far more")
Harness.Expect(concrete < wood * 0.7 and wood < glass * 0.85 and glass < 0.9,
    "concrete, wood and glass are told apart")
