-- Rays pass through leaves and what the wind moves, so the engine gives each plant a still shape
-- of its mesh: the wood darkens and tints the ground with no ray mesh set by hand.

local SIZE = { width = 320, height = 180 } -- a frame of the wood costs by its pixels
local SETTLE = 60 -- frames the surface cache's light takes here

Harness.Step(2)
local trees = Scene.GetChildren(Scene.FindEntityByName("Wood"))
for _, tree in ipairs(trees) do
    Harness.Expect(Mesh.GetRayMesh(tree) == nil, "no tree names a shape for rays")
end

local function shot(name, settle)
    Harness.Step(1)
    local taken = { width = SIZE.width, height = SIZE.height, settle = settle }
    if not Harness.Screenshot("cache/test/shots/" .. name .. ".png", taken) then return nil end
    return Debug.Stats({ window = 1 }).ray_tree_objects.last
end

-- The sky alone lights the ground between the trunks, and no blade hides it.
Scene.SetActive(Scene.FindEntityByName("Sun"), false)
Scene.RemoveComponent(Scene.FindEntityByName("Hill"), "GrassRenderer")
Camera.SetPosition(4.0, 8.2, -6)
Camera.SetYaw(-60)
Camera.SetPitch(-25)

local function ground()
    local r, g, b = Harness.Mean(0, SIZE.height * 2 // 3, SIZE.width, SIZE.height // 3)
    return { light = (r + g + b) / 3, green = g / ((r + b) / 2) }
end

local off = shot("rays_off", 0)
if not off then
    Harness.Log("skipped: no GPU adapter")
    return
end
Harness.Expect(off == 0, "nothing traces until a volume asks")
Graphics.SetSurfaceCacheActive(true)
local shaped = shot("rays_on", SETTLE)
local under = ground()
for _, tree in ipairs(trees) do Mesh.SetRayMesh(tree, "None") end
local bare = shot("rays_bare", SETTLE)
local open = ground()
Harness.Log(string.format("%d trees: rays can hit %d objects with their shapes, %d without", #trees, shaped, bare))
Harness.Log(string.format("the ground: %.1f bright and %.3f green under them, %.1f and %.3f without",
    under.light, under.green, open.light, open.green))
-- lavapipe: 16.2 bright and 3.078 green under them, 36.5 and 2.017 without.
-- Its trunk and its crown, at the finest level alone.
Harness.Expect(shaped - bare == 2 * #trees, string.format("rays hit each tree's two meshes (%d of %d)", shaped - bare, 2 * #trees))
Harness.Expect(under.light < 0.9 * open.light, "the wood darkens the ground")
Harness.Expect(under.green > 1.2 * open.green, "and tints it")
