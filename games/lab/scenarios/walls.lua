-- A lit half and a dark one, 10 cm of wall and a door between them, over one floor.

Harness.Step(2)
Scene.SetActive(Scene.FindEntityByName("MirrorView"), false)
Scene.SetActive(Scene.FindChild(Scene.FindEntityByName("Viewpoints"), "WallsView"), true)
Graphics.SetSsrActive(false)
Camera.SetViewMode(nil, "IndirectOnly")
local CX, SIZE = 144, { width = 320, height = 180 }
local lamp, door = Scene.FindEntityByName("WallsLamp"), Scene.FindEntityByName("Door")

local function draw(settle)
    return Harness.Screenshot("cache/test/shots/walls_view.png", { width = SIZE.width, height = SIZE.height, settle = settle })
end
local function at(x, y, z, half)
    local sx, sy, _, seen = Camera.WorldToScreen(CX + x, y, z)
    assert(seen, "in view")
    sx, sy = sx * SIZE.width / 1280, sy * SIZE.height / 720
    local r, g, b = Harness.Mean(math.floor(sx) - half, math.floor(SIZE.height - sy) - half, 2 * half, 2 * half)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b, r, b
end
-- `away` metres off, through a lens that shows as much.
local function look(away)
    local d = { 0.1, 0.4, -math.sqrt(0.83) }
    Camera.SetPosition(CX + d[1] * away, d[2] * away, -2.5 + d[3] * away)
    Camera.SetYaw(math.deg(math.atan(-d[3], -d[1])))
    Camera.SetPitch(-math.deg(math.asin(d[2])))
    Camera.SetFov(math.deg(2 * math.atan(2.2 / away)))
    Camera.ResetHistory()
end
local function floor(x)
    return at(x, 0, -2.5, 2)
end
local DARK, LIT = { 0.12, 0.4, 0.8, 1.4 }, { -0.8, -1.4 }
local function most(list)
    local top = 0
    for _, x in ipairs(list) do top = math.max(top, (floor(x))) end
    return top
end
local function shut(is)
    local x, y = Transform.GetPosition(door)
    Transform.SetPosition(door, x, y, is and 2.6 or 1.4)
end

shut(true)
for _, away in ipairs({ 50, 25, 5 }) do
    look(away)
    if not draw(48) then
        Harness.Log("skipped: no GPU adapter")
        return
    end
    local dark, lit = most(DARK), most(LIT)
    Harness.Log(string.format("%d m: the dark floor %.1f, the lit %.1f", away, dark, lit))
    -- lavapipe: 30 to 34, the sky's own light, and 255.
    Harness.Expect(lit > 200 and dark < 40, "no light crosses the wall, seen from " .. away .. " m")
end

local first, moved = {}, 0
for i = 0, 6 do
    if i > 0 then draw(10) end
    for _, x in ipairs(DARK) do
        local now = floor(x)
        first[x] = first[x] or now
        moved = math.max(moved, math.abs(now - first[x]))
    end
end
Harness.Log(string.format("still for 60 frames: moves %.2f at most", moved))

Harness.Expect(moved <= 2, "a still view stays still")

shut(false)
draw(60)
local open = most(DARK)
shut(true)
draw(30)
local least, top = 255, 0
for i = 0, 8 do
    local now = at(0.5 + i * 0.12, 0, -1.8, 2)
    least, top = math.min(least, now), math.max(top, now)
end
local closed = most(DARK)
Harness.Log(string.format("the door open %.1f, shut for half a second %.1f, from %.1f to %.1f", open, closed, least, top))

Harness.Expect(open > closed + 3 and closed < 40, "light comes through the door only while it is open")
Harness.Expect(top - least < 4, "the floor by a door just shut is even")

-- The lamp swaps its colour, then goes out: ten frames each.
local function wall_colour()
    local _, r, b = at(-1.6, 0, -2.5, 3)
    return r, b
end
for _, away in ipairs({ 5, 50 }) do
    look(away)
    Light.SetColor(lamp, 1.0, 0.15, 0.1)
    Light.SetIntensity(lamp, 6)
    draw(48)
    local red, blue = wall_colour()
    Light.SetColor(lamp, 0.1, 0.15, 1.0)
    draw(10)
    local red_10, blue_10 = wall_colour()
    Light.SetIntensity(lamp, 0)
    draw(10)
    local _, out = wall_colour()
    Harness.Log(string.format("%d m: red %.1f and blue %.1f; ten frames after the swap %.1f and %.1f; blue ten after out %.1f",
        away, red, blue, red_10, blue_10, out))
    -- lavapipe: red 124 to 56 at 5 m, 120 to 75 at 50.
    Harness.Expect(red_10 < 0.75 * red and blue_10 > 0.7 * red, "the new colour takes over at " .. away .. " m")
    Harness.Expect(out < 0.65 * blue_10, "a lamp put out is gone at " .. away .. " m")
end

-- Beside a pane set back in it, the far wall is lit as on the lamp's other side.
Light.SetColor(lamp, 1, 1, 1)
Light.SetIntensity(lamp, 3)
Camera.SetPosition(CX - 2.5, 1.6, -30)
Camera.SetYaw(90)
Camera.SetPitch(0)
Camera.SetFov(6.5)
Camera.ResetHistory()
draw(48)
local worst, wall = 0, 255
for _, p in ipairs({ { 0.62, 1.4 }, { 0.62, 2.0 }, { 1.3, 0.8 } }) do
    local beside, other = at(-2.5 + p[1], p[2], 4.98, 2), at(-2.5 - p[1], p[2], 4.98, 2)
    worst, wall = math.max(worst, math.abs(beside / other - 1)), math.min(wall, beside)
end
local pane = at(-1.2, 1.7, 5.7, 3)
-- lavapipe: the pane 60 beside a wall of 64 to 66, where one patch for both reads 70.
Harness.Log(string.format("the wall by the pane %.1f, %.2f off across the room; the pane %.1f", wall, worst, pane))
Harness.Expect(worst < 0.12, "a flat wall shows no smudge by a pane set back in it")
Harness.Expect(pane < 0.97 * wall, "and the pane keeps its own light")
