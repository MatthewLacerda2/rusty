-- The hill's grass: what it draws and costs from the walker's eye, against none, and none of it
-- on the path. `reach` and `grass` size it (`docs/testing.md`, *Test games*).

Harness.Step(2)
local hill = Scene.FindEntityByName("Hill")
local density = GrassRenderer.GetDensity(hill)
Harness.Expect(density and density > 0, "the hill grows grass")

local function view(per_metre, shot)
    GrassRenderer.SetDensity(hill, per_metre)
    for _ = 1, 3 do -- the culled triangles are read back a frame or two late
        Harness.Step(1)
        if not Harness.Render() then return nil end
    end
    local s = {}
    for key, stat in pairs(Debug.Stats({ window = 1 })) do
        if type(stat) == "table" then s[key] = stat.last end
    end
    Harness.Screenshot("cache/test/shots/" .. shot .. ".png")
    Harness.Log(string.format("%.0f a square metre: %.0f clumps, %.0f draw calls, %.0f triangles, %.2f ms, GPU %s ms",
        per_metre, s.grass_clumps, s.draw_calls, s.triangles, s.renderer_ms, tostring(s.gpu_ms)))
    return s
end

local grown = view(density, "grass_on")
if not grown then
    Harness.Log("skipped: no GPU adapter")
    return
end
local bare = view(0, "grass_off")
Harness.Expect(bare.grass_clumps == 0, "density 0 draws none")
Harness.Expect(grown.grass_clumps > 1000, "the ground in view is grown")
Harness.Expect(grown.draw_calls - bare.draw_calls < 60, "a call for each square in view")
