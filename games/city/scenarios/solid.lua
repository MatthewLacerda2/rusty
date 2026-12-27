-- The kit's buildings (`buildings=nolan`) stop rays where they stand: from the front at
-- street level and half way up, and from above at the roof. A city of boxes has nothing to
-- check here and says so.
if Scene.FindEntityByName("Streamer") then Scene.Load("assets/scenes/city.scene") end
Harness.Step(2) -- enter Play: the queries ask the live physics world
if not Scene.FindEntityByName("Yards") then
    Harness.Log("the city is boxes (no buildings=nolan): nothing to check")
    return
end

local files = {}
for _, asset in ipairs(Assets.Manifest()) do
    local parts = {}
    for _, s in ipairs(asset.subObjects or {}) do parts[s.id] = s end
    files[asset.path] = parts
end

-- The parts of one building share a place.
local buildings, order = {}, {}
for _, id in ipairs(Scene.GetChildren(Scene.FindEntityByName("Buildings"))) do
    local path = Mesh.GetSharedMesh(id):match("^(.-)::")
    local x, y, z = Transform.GetPosition(id)
    local key = string.format("%s %.2f %.2f", path, x, z)
    if not buildings[key] then
        local _, yaw = Transform.GetRotation(id)
        buildings[key] = { path = path, x = x, y = y, z = z, yaw = math.rad(yaw), ids = {} }
        order[#order + 1] = key
    end
    buildings[key].ids[id] = true
end

local seen, open = {}, {}
for _, key in ipairs(order) do
    local b = buildings[key]
    local parts = files[b.path]
    local name = b.path:match("([^/]+)%.glb$")
    seen[name:match("^(%a+)")] = true
    local top = parts.Facade.max.y
    -- The front is local +Z: a ray from outside it must meet the building before its middle.
    local out = parts.Trim.max.z + 0.5
    local dx, dz = math.sin(b.yaw), math.cos(b.yaw)
    for _, h in ipairs({ 1, top / 2 }) do
        local hit, id = Physics.Raycast(b.x + dx * out, b.y + h, b.z + dz * out, -dx, 0, -dz, nil, nil, out)
        if not (hit and b.ids[id]) then open[#open + 1] = string.format("%s open at %.1f m", key, h) end
    end
    local hit, id, _, _, py = Physics.Raycast(b.x, 500, b.z, 0, -1, 0)
    -- A setback's roof steps down from its crown, so the middle may sit well under the top.
    if not (hit and b.ids[id] and py > b.y + 0.75 * top) then
        open[#open + 1] = string.format("%s: a ray from above lands at %s, under its %.1f m roof",
            key, hit and string.format("%.1f m", py - b.y) or "nothing", top)
    end
end

local awning = Scene.FindEntityByName("Awning")
Harness.Expect(awning and Material.GetRenderFace(awning) == "Both", "an awning draws both faces")

Harness.Log("kit buildings checked: " .. #order)
for _, family in ipairs({ "brownstone", "tenement", "storefront", "glass", "deco" }) do
    Harness.Expect(seen[family], "the city stands a " .. family .. " building")
end
Harness.Expect(#open == 0, #open .. " rays pass into a building, first: " .. tostring(open[1]))
