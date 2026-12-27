-- The two death loops by tick: when each phase of the monkey's and the castle's starts and ends,
-- read off what is drawn, and no jump at the seam.

local function find(name) return Scene.FindEntityByName(name) end
local function near(a, b) return math.abs(a - b) < 1e-4 end

-- Every tick of one loop and the first of the next: `read` is what the station shows.
local function film(start, length, read)
    Scene.Load("assets/scenes/sparks.scene")
    Harness.Step(1) -- the load lands, no script ticked
    Harness.Step(start) -- ticks 0 to start - 1
    local shown = {}
    for t = 0, length do
        Harness.Step(1)
        shown[t] = read()
    end
    return shown
end

-- `phases` are { name, ticks, amount at the first tick, amount past the last }: amounts run evenly.
local function check(name, shown, phases, length)
    local first = 0
    for _, phase in ipairs(phases) do
        local label, ticks, from, to = table.unpack(phase)
        local wrong
        for i = 0, ticks - 1 do
            local want = from + (to - from) * i / ticks
            if not wrong and not near(shown[first + i].amount, want) then
                wrong = string.format("tick %d cuts %.4f, not %.4f", first + i, shown[first + i].amount, want)
            end
        end
        Harness.Expect(not wrong, name .. ", " .. label .. ": " .. (wrong or "the cut runs evenly"))
        first = first + ticks
    end
    for key, value in pairs(shown[0]) do
        local same = type(value) == "number" and near(value, shown[length][key]) or value == shown[length][key]
        Harness.Expect(same, name .. ": the next loop starts as this one did, in " .. key)
    end
    Harness.Expect(math.abs(shown[length - 1].amount - shown[length].amount) < 0.01, name .. ": no jump at the seam")
end

local function mask(id) return Material.GetAsset(Material.Get(id)):match('"mask":%s*"([^"]+)"') end

Harness.Step(1)
local monkey = film(60, 900, function()
    return { amount = Material.GetShaderParam(find("Monkey"), "dissolve.amount"), mask = mask(find("Monkey")),
        edge = Material.GetShaderParam(find("Monkey"), "dissolve.edge_color")[1],
        motes = Particles.GetCount(find("Monkey motes")) }
end)
check("monkey", monkey, { { "death", 480, 0, 1 }, { "gone", 120, 1, 1 }, { "back", 300, 1, 0 } }, 900)
Harness.Expect(monkey[599].mask == monkey[0].mask and monkey[600].mask ~= monkey[0].mask,
    "monkey: it comes back by another mask, put on while nothing is drawn")
Harness.Expect(monkey[600].edge > monkey[0].edge, "monkey: its edge chars in death and glows coming back")
Harness.Expect(monkey[300].motes == 0 and monkey[660].motes > 100 and monkey[899].motes == 0,
    "monkey: motes fly only as it comes back")

-- In a view taken up while the mound is high, its shadow sinks with it.
local VIEW, STANDS, HIGH = "cache/test/stations/sand_gate.png", 900, 420
local function ground()
    if not Harness.Screenshot(VIEW, { width = 640, height = 360 }) then return nil end
    local r, g, b = Harness.Mean(340, 300, 20, 20)
    return (r + g + b) / 3
end
local function sun_check(t)
    if t == HIGH then
        for _, camera in ipairs(Scene.GetChildren(find("Viewpoints"))) do
            Scene.SetActive(camera, Scene.GetName(camera) == "sand")
        end
        Harness.Render()
    elseif t == STANDS then
        local kept, crate = ground(), find("sand crate")
        if not kept then return Harness.Log("skipped: no GPU adapter") end
        Scene.SetStatic(crate, false) -- redraws the sun's cached shadow maps
        Harness.Render()
        Scene.SetStatic(crate, true)
        local fresh = ground()
        Harness.Log(string.format("castle: the ground in its gate reads %.2f, %.2f with its shadows afresh", kept, fresh))
        -- lavapipe: 0, or 6 when baked.
        Harness.Expect(math.abs(kept - fresh) < 2, "castle: the sun's shadow sinks with the mound")
    end
end

local at = -1
local sand = film(60, 960, function()
    at = at + 1
    sun_check(at)
    local _, high = Transform.GetLocalScale(find("Heap"))
    return { amount = Material.GetShaderParam(find("Castle"), "dissolve.amount"), mask = mask(find("Castle")),
        heap = high, rising = Particles.GetCount(find("Rising sand")) }
end)
check("castle", sand, { { "fall", 360, 0, 1 }, { "rest", 120, 1, 1 }, { "rise", 360, 1, 0 }, { "stand", 120, 0, 0 } }, 960)
Harness.Expect(sand[479].mask == sand[0].mask and sand[480].mask ~= sand[0].mask,
    "castle: it rises by another mask, put on while nothing is drawn")
Harness.Expect(sand[840].mask == sand[480].mask, "castle: and keeps it until it stands whole")
local swells, sinks, step = true, true, 0
for t = 1, 960 do
    local by = sand[t].heap - sand[t - 1].heap
    if t < 480 and by < 0 then swells = false end
    if t > 480 and by > 0 then sinks = false end
    step = math.max(step, math.abs(by))
end
Harness.Expect(swells and sand[479].heap > 0.95, "castle: the mound only swells under the falling sand")
Harness.Expect(sinks and near(sand[840].heap, 0.01), "castle: and only sinks as the castle rises, to nothing")
Harness.Expect(step < 0.02, "castle: the mound never jumps")
Harness.Expect(sand[360].rising == 0 and sand[600].rising > 1000 and sand[959].rising == 0,
    "castle: grains lift only as it rises")
