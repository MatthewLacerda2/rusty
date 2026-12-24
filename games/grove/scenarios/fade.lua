-- A tree is two meshes and a picture, and while two of them cross-fade both are drawn. The same
-- view with fading off draws one level a tree, so the difference is what the fades cost.

local SIZE = { width = 640, height = 360 } -- a frame of the wood costs by its pixels

Harness.Step(2)
local hill = Scene.FindEntityByName("Hill")
if GrassRenderer.GetDensity(hill) then GrassRenderer.SetDensity(hill, 0) end -- the trees' own cost
local groups = {}
for _, tree in ipairs(Scene.GetChildren(Scene.FindEntityByName("Wood"))) do
    if LODGroup.GetLevelCount(tree) >= 2 then groups[#groups + 1] = tree end
end
Harness.Expect(#groups > 0, "the wood's trees carry LODGroups")

local function view(mode, shot)
    for _, tree in ipairs(groups) do LODGroup.SetFadeMode(tree, mode) end
    for _ = 1, 3 do -- the culled triangles are read back a frame or two late
        Harness.Step(1)
        if not Harness.Screenshot("cache/test/shots/" .. shot .. ".png", SIZE) then return nil end
    end
    local s = {}
    for key, stat in pairs(Debug.Stats({ window = 1 })) do
        if type(stat) == "table" then s[key] = stat.last end
    end
    Harness.Log(string.format("%s: %.0f entities, %.0f draw calls, %.0f triangles, %.2f ms",
        mode, s.visible_entities, s.draw_calls, s.triangles, s.renderer_ms))
    return s
end

local off = view("None", "fade_off")
if not off then
    Harness.Log("skipped: no GPU adapter")
    return
end
local on = view("CrossFade", "fade_on")
local far = 0
for _, tree in ipairs(groups) do far = far + #LODGroup.GetRenderers(tree, 1) end
Harness.Expect(on.visible_entities > off.visible_entities, "trees between their levels draw both")
Harness.Expect(on.visible_entities < off.visible_entities + far, "the others draw one")
