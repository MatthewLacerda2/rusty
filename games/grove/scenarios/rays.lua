-- Rays pass through leaves and what the wind moves: each tree is hit as its ray mesh.

local SIZE = { width = 640, height = 360 } -- a frame of the wood costs by its pixels

Harness.Step(2)
local trees = Scene.GetChildren(Scene.FindEntityByName("Wood"))
for _, tree in ipairs(trees) do
    Harness.Expect(Mesh.GetRayMesh(tree) ~= nil, "every tree names a shape for rays")
end

local function bytes(name)
    if not Harness.Screenshot("cache/test/shots/" .. name .. ".png", SIZE) then return nil end
    return Debug.Stats({ window = 1 }).ray_tree_bytes.last
end

local function frames(name)
    Harness.Step(1)
    return bytes(name)
end

local off = frames("rays_off")
if not off then
    Harness.Log("skipped: no GPU adapter")
    return
end
Harness.Expect(off == 0, "nothing traces until a volume asks")
Graphics.SetSurfaceCacheActive(true)
local shaped = frames("rays_on")
for _, tree in ipairs(trees) do Mesh.SetRayMesh(tree) end
local bare = frames("rays_bare")
Harness.Log(string.format("%d trees: %.0f bytes of ray tree with their shapes, %.0f without", #trees, shaped, bare))
Harness.Expect(shaped > bare, "the wood is in the ray tree")
