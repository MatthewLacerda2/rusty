-- The blast, counted: its light right after it goes off and none once it has died, and its
-- smoke still there when the flash is gone.

local SCENE = "assets/scenes/sparks.scene"
local SIZE = { width = 640, height = 360 }
local station = dofile("assets/scripts/stations/explosion.lua")

local function luma(x, y, w, h)
    local r, g, b = Harness.Mean(x, y, w, h)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b
end

local function find(name) return Scene.FindEntityByName(name) end

-- The floor in front of the blast, drawn with every particle hidden: the light's alone.
local function floor_light()
    local own = { find("BlastFlash") }
    for _, name in ipairs(station.emitters) do own[#own + 1] = find(name) end
    for _, id in ipairs(own) do Scene.SetActive(id, false) end
    Camera.ResetHistory()
    local drawn = Harness.Screenshot("cache/test/explosion/floor.png", SIZE)
    local lit
    if drawn then
        local sx, sy = Camera.WorldToScreen(station.x + 1, 0, 1)
        lit = luma(math.floor(sx / 2) - 6, math.floor((720 - sy) / 2) - 6, 12, 12)
    end
    for _, id in ipairs(own) do Scene.SetActive(id, true) end
    return lit
end

-- Tiles the fireball changes, or nil with no GPU adapter.
local function smoke_tiles(path)
    local function grid()
        Camera.ResetHistory()
        if not Harness.Screenshot(path, SIZE) then return nil end
        local out = {}
        for row = 0, 8 do
            for col = 0, 15 do out[#out + 1] = luma(col * 40, row * 40, 40, 40) end
        end
        return out
    end
    local fire = find("Fireball")
    local with = grid()
    if not with then return nil end
    Scene.SetActive(fire, false)
    local without = grid()
    Scene.SetActive(fire, true)
    local n = 0
    for i = 1, #with do
        if math.abs(with[i] - without[i]) > 3 then n = n + 1 end
    end
    return n
end

Harness.Step(1)
Scene.Load(SCENE)
Harness.Step(2) -- `Start` leaves only the first camera on
local views = find("Viewpoints")
for _, camera in ipairs(Scene.GetChildren(views)) do
    Scene.SetActive(camera, Scene.GetName(camera) == "explosion")
end
local tick = 2
local function to(n)
    Harness.Step(n - tick)
    tick = n
end

to(3)
Harness.Expect(Particles.GetCount(find("BlastFlash")) > 0, "the blast flashes")
local bright = Light.GetIntensity(find("BlastLight"))
Harness.Expect(bright > 0, "its light is on right after it goes off")
local lit = floor_light()

to(station.fade + 10)
Harness.Expect(Light.GetIntensity(find("BlastLight")) == 0, "and out once it has died")
local dark = floor_light()
local lamp = find("BlastLight") -- found while active: `Find` skips an inactive entity
Scene.SetActive(lamp, false)
local unlit = floor_light() -- the sun's and the ambient's share of the same spot
Scene.SetActive(lamp, true)
if lit and dark then
    -- lavapipe: 146 at the blast, 43 once the light has died (the sun's).
    Harness.Log(string.format("explosion: floor %.1f at the blast, %.1f after, %.1f with no lamp", lit, dark, unlit))
    Harness.Expect(lit > dark + 40, "the floor is lit at the blast")
    Harness.Expect(dark == unlit, "and by nothing once the light has died")
else
    Harness.Log("skipped: no GPU adapter")
end

to(120)
Harness.Expect(Particles.GetCount(find("BlastFlash")) == 0, "the flash is gone")
Harness.Expect(Particles.GetCount(find("Fireball")) > 0, "the smoke is still there")
local n = smoke_tiles("cache/test/explosion/smoke.png")
if n then
    -- lavapipe: 94 of 144 tiles.
    Harness.Log(string.format("explosion: smoke changes %d tiles", n))
    Harness.Expect(n >= 8, "and it shows")
end

to(station.every + 3)
Harness.Expect(Particles.GetCount(find("BlastFlash")) > 0, "it goes off again")
