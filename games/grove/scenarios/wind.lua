-- The wood sways while the game runs, and stands still where the wind is 0. A crown is watched
-- by the pixels around it, over one sway.

Harness.Step(2)
local W, H = 1280, 720 -- the harness's default Game view

local function frames(n)
    local cells = {}
    for f = 1, n do
        Harness.Step(20)
        if not Harness.Render() then return nil end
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
local swaying = frames(6)
if not swaying then
    Harness.Log("skipped: no GPU adapter")
    return
end
Harness.Screenshot("cache/test/shots/windy.png")
wind(0)
frames(4) -- the exposure and TAA settle
local still = frames(6)
Harness.Screenshot("cache/test/shots/calm.png")
Harness.Log(string.format("the most a patch changed over a sway: %.2f windy, %.2f calm", swaying, still))
Harness.Expect(swaying > 4 * still + 1, "the wood sways in the wind and stands still without it")
