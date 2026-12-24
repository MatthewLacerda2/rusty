-- The wood sways while the game runs, and stands still where the wind is 0. A crown is watched
-- by the pixels around it, over one sway. The hill's grass is counted first, then cleared.

local W, H = 640, 360 -- a frame of the wood costs by its pixels
local function draw(shot)
    return Harness.Screenshot("cache/test/shots/" .. shot .. ".png", { width = W, height = H })
end

Harness.Step(2)
local hill = Scene.FindEntityByName("Hill")
if GrassRenderer.GetDensity(hill) and draw("grass") then
    local s = Debug.Stats({ window = 1 })
    Harness.Log(string.format("%.0f clumps of grass, %.0f draw calls", s.grass_clumps.last, s.draw_calls.last))
    Harness.Expect(s.grass_clumps.last > 1000, "the ground in view is grown")
    GrassRenderer.SetDensity(hill, 0)
end

local function frames(n, shot)
    local cells = {}
    for f = 1, n do
        Harness.Step(20)
        if not draw(shot) then return nil end
        for y = 0, 8 do
            for x = 0, 15 do
                local r, g, b = Harness.Mean(x * W // 16, y * H // 9, W // 16, H // 9)
                local k = y * 16 + x + 1
                cells[k] = cells[k] or { lo = 255, hi = 0 }
                local luma = (r + g + b) / 3
                cells[k].lo, cells[k].hi = math.min(cells[k].lo, luma), math.max(cells[k].hi, luma)
            end
        end
    end
    local most = 0
    for _, c in ipairs(cells) do most = math.max(most, c.hi - c.lo) end
    return most
end
local function wind(strength)
    for _, asset in ipairs({ "bark", "leaves" }) do
        Material.SetAssetShaderParam(asset, "plant_sway.strength", strength)
    end
    Harness.Step(1)
end

wind(0.1)
local swaying = frames(5, "windy")
if not swaying then
    Harness.Log("skipped: no GPU adapter")
    return
end
wind(0)
frames(2, "calm") -- the exposure and TAA settle
local still = frames(5, "calm")
Harness.Log(string.format("the most a patch changed over a sway: %.2f windy, %.2f calm", swaying, still))
Harness.Expect(swaying > 4 * still + 1, "the wood sways in the wind and stands still without it")
