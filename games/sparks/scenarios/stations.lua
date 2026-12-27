-- Each station in Play, on the tick it names: its emitters hold particles, they change its
-- view's picture, and its shot is written. A shot of `shots.lua` is drawn in edit mode,
-- where no emitter draws, so the stations' shots are taken here.

local SIZE = { width = 640, height = 360 }
local names = dofile("assets/scripts/stations.lua")
for i = 2, #names do
    Harness.Expect(names[i - 1] < names[i], "stations.lua lists " .. names[i] .. " after " .. names[i - 1] .. ", in order")
end

local function load_station(name)
    return dofile("assets/scripts/stations/" .. name .. ".lua")
end

local function look(name)
    local views = Scene.FindEntityByName("Viewpoints")
    for _, camera in ipairs(Scene.GetChildren(views)) do
        Scene.SetActive(camera, Scene.GetName(camera) == name)
    end
    Camera.ResetHistory()
end

-- A grid of mean colours over the frame last drawn: what moved between two frames.
local function picture()
    local out = {}
    for row = 0, 8 do
        for col = 0, 15 do
            local r, g, b = Harness.Mean(col * 40, row * 40, 40, 40)
            out[#out + 1] = 0.2126 * r + 0.7152 * g + 0.0722 * b
        end
    end
    return out
end

local function changed(a, b)
    local n = 0
    for i = 1, #a do
        if math.abs(a[i] - b[i]) > 3 then n = n + 1 end
    end
    return n
end

local function emitters(station)
    local found = {}
    for _, name in ipairs(station.emitters) do found[#found + 1] = { name, Scene.FindEntityByName(name) } end
    return found
end

table.sort(names, function(a, b) return load_station(a).shot < load_station(b).shot end)
Harness.Step(1)
local tick = 1
for _, name in ipairs(names) do
    local station = load_station(name)
    local drawn = station.drawn or 0
    Harness.Step(station.shot - drawn - tick)
    tick = station.shot
    look(name)
    for _ = 1, drawn // 6 do
        Harness.Step(6)
        Harness.Render()
    end
    local own = emitters(station) -- found while active: `Find` skips an inactive entity
    for _, e in ipairs(own) do
        local count = Particles.GetCount(e[2])
        Harness.Log(string.format("%s: %s holds %d", name, e[1], count))
        Harness.Expect(count > 0 or drawn > 0, name .. ": " .. e[1] .. " holds particles on its shot's tick")
    end
    if Harness.Screenshot("cache/test/shots/" .. name .. ".png", SIZE) then
        local with = picture()
        -- An emitter on the body it dissolves is cleared, for its body to stay in the picture.
        for _, e in ipairs(own) do
            if drawn > 0 then Particles.Clear(e[2]) else Scene.SetActive(e[2], false) end
        end
        Camera.ResetHistory()
        Harness.Screenshot("cache/test/stations/" .. name .. "_without.png", SIZE)
        local n = changed(with, picture())
        for _, e in ipairs(own) do Scene.SetActive(e[2], true) end
        Harness.Log(string.format("%s: particles change %d of 144 tiles", name, n))
        -- Nothing else moves, so none changes without particles; lavapipe: 4 (muzzle) to 89.
        Harness.Expect(n >= 2, name .. ": its particles show in its view")
    else
        Harness.Log("skipped: no GPU adapter")
    end
end
