-- Level 5's breakables, broken the three ways: a vase shot, a vase knocked off its
-- shelf, a stack of crates caught in the barrel's blast. The pieces leave, land and
-- settle, and a second run on the same seed gives every tick to the bit.

local function targets(name)
    local out = {}
    for _, id in ipairs(Scene.GetChildren(Scene.FindEntityByName("Bodies"))) do
        if Scene.GetName(id) == name then out[#out + 1] = id end
    end
    return out
end

local function speed(id)
    local x, y, z = Physics.GetVelocity(id)
    return math.sqrt(x * x + y * y + z * z)
end

local function run(shots)
    local log, all = {}, {}
    -- The pieces cut loose so far.
    local function pieces()
        local out = {}
        for _, id in ipairs(all) do
            if Scene.IsActive(id) then out[#out + 1] = id end
        end
        return out
    end
    local function step(ticks)
        for _ = 1, ticks do
            Harness.Step(1)
            for _, id in ipairs(pieces()) do
                log[#log + 1] = string.format("%d %a %a %a", id, Transform.GetPosition(id))
            end
        end
    end
    local function shoot(name)
        if shots then Harness.Screenshot("cache/test/shots/shatter_" .. name .. ".png", { settle = name == "after" and 2 or 0 }) end
    end
    local function broken(ids)
        local n = 0
        for _, id in ipairs(ids) do n = n + (Breakable.IsBroken(id) and 1 or 0) end
        return n
    end

    Scene.Load("assets/scenes/level_5.scene")
    Harness.Step(30)
    Random.SetSeed(7)
    local vases, crates = targets("TargetVase"), targets("TargetCrate")
    for _, list in ipairs({ vases, crates }) do
        for _, whole in ipairs(list) do
            for _, piece in ipairs(Scene.GetChildren(whole)) do all[#all + 1] = piece end
        end
    end
    Harness.Expect(#vases == 3 and #crates == 3 and #pieces() == 0, "three vases and three crates, whole")
    shoot("before")

    local x, y, z = Transform.GetPosition(vases[1])
    local hits = Physics.RaycastAll(x, y, z - 4, 0, 0, 1, 20)
    Harness.Expect(hits[1] and hits[1].id == vases[1], "the shot meets the first vase")
    Damage.ApplyPoint(hits[1], 25, 0, 0, 1, { type = "bullet", impulse = 1 })
    Harness.Expect(broken(vases) == 1 and #pieces() == 10, "one shot, one vase in ten pieces")
    step(6)
    shoot("shot")
    step(40)

    x, y, z = Transform.GetPosition(vases[2])
    Physics.AddImpulseAtPosition(vases[2], 0, 0, -1.5, x, y + 0.1, z)
    local ticks = 0
    while broken(vases) < 2 and ticks < 120 do
        step(1)
        ticks = ticks + 1
    end
    local _, landed = Transform.GetPosition(vases[2])
    Harness.Log(string.format("the second vase broke %d ticks after the knock, at y %.2f", ticks, landed))
    Harness.Expect(broken(vases) == 2 and landed < 1.5, "the second breaks where it lands")
    step(4)
    shoot("fall")

    x, y, z = Transform.GetPosition(Scene.FindEntityByName("Barrel"))
    Damage.Apply(Scene.FindEntityByName("Barrel"), 10)
    Harness.Expect(broken(crates) == 3, "the blast takes all three crates")
    Harness.Expect(broken(vases) == 2, "and not the last vase, out of its reach")
    local out = 0
    for _, id in ipairs(pieces()) do
        local px = Transform.GetPosition(id)
        if px > 0 and Physics.GetVelocity(id) < 0 then out = out + 1 end
    end
    Harness.Expect(out >= 25, out .. " crate pieces leave away from the barrel")
    step(5)
    shoot("blast")
    step(300)
    shoot("after")

    local list, still, low = pieces(), 0, 0
    for _, id in ipairs(list) do
        if speed(id) == 0 then still = still + 1 end
        local _, py = Transform.GetPosition(id)
        if py > -0.05 and py < 2.6 then low = low + 1 end
    end
    Harness.Log(string.format("%d pieces, %d asleep, %d on something", #list, still, low))
    Harness.Expect(#list == 50 and still == #list and low == #list, "every piece landed and settled")
    return log
end

Harness.Step(1)
local first = run(true)
local second = run(false)
local same = #first == #second
for i = 1, #first do same = same and first[i] == second[i] end
Harness.Log(#first .. " piece poses a run")
Harness.Expect(same, "a second run gives every piece's every tick to the bit")
