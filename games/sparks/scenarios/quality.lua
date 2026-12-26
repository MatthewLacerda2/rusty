-- What can be counted: light in the fire and none beside it, and one picture a seed,
-- from a `Cpu` and a `Gpu` emitter.

local SCENE = "assets/scenes/sparks.scene"
local SIZE = { width = 640, height = 360 }

local function luma(x, y, w, h)
    local r, g, b = Harness.Mean(x, y, w, h)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b
end

-- The mean under a world point, on the 640x360 frame of the 1280x720 Game view.
local function at(x, y, z)
    local sx, sy = Camera.WorldToScreen(x, y, z)
    return luma(math.floor(sx / 2) - 6, math.floor((720 - sy) / 2) - 6, 12, 12)
end

-- A fresh run of `ticks` seen from station `name`, its emitter reseeded if `seed`:
-- a grid of means over the frame, or nil with no GPU adapter.
local function run(name, emitter, seed, ticks)
    Scene.Load(SCENE)
    Harness.Step(1) -- the load lands, no emitter ticked: a seed still takes
    if seed then Component.Set(Scene.FindEntityByName(emitter), "Particles", { seed = seed }) end
    Harness.Step(1) -- `Start` leaves only the first camera on
    local views = Scene.FindEntityByName("Viewpoints")
    for _, camera in ipairs(Scene.GetChildren(views)) do
        Scene.SetActive(camera, Scene.GetName(camera) == name)
    end
    Harness.Step(ticks - 1)
    Harness.Expect(Scene.IsActive(Scene.FindChild(views, name)),
        "looking from " .. name)
    Camera.ResetHistory()
    if not Harness.Screenshot("cache/test/quality/" .. name .. ".png", SIZE) then return nil end
    local out = {}
    for row = 0, 17 do
        for col = 0, 31 do out[#out + 1] = luma(col * 20, row * 20, 20, 20) end
    end
    return out
end

local function differing(a, b)
    local n = 0
    for i = 1, #a do
        if a[i] ~= b[i] then n = n + 1 end
    end
    return n
end

Harness.Step(1)
for _, case in ipairs({ { "campfire", "Flame" }, { "explosion", "Fireball" }, { "load", "Load" } }) do
    local name, emitter = case[1], case[2]
    local first = run(name, emitter, nil, 90)
    if not first then
        Harness.Log("skipped: no GPU adapter")
        return
    end
    if name == "campfire" then
        -- lavapipe: 238 in the flame, 46 beside it.
        local fire, beside = at(0, 0.45, 0), at(1.6, 0.45, 0)
        Harness.Log(string.format("campfire: flame %.1f, beside it %.1f", fire, beside))
        Harness.Expect(fire > 150, "there is light where the fire is")
        Harness.Expect(beside < 60, "and none beside it")
    end
    local again = differing(first, run(name, emitter, nil, 90))
    local other = differing(first, run(name, emitter, 977, 90))
    Harness.Log(string.format("%s: %d tiles differ on the same seed, %d on another", name, again, other))
    Harness.Expect(again == 0, name .. ": the same seed draws the same picture")
    Harness.Expect(other > 0, name .. ": another seed draws another")
end
