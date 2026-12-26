-- The room past the doorway sees no lamp: the surface cache's bounces light it, tinted by the
-- red wall beside the lamp.

Harness.Step(2)
Scene.SetActive(Scene.FindEntityByName("MirrorView"), false)
Scene.SetActive(Scene.FindChild(Scene.FindEntityByName("Viewpoints"), "DoorwayView"), true)
Camera.ResetHistory()
-- Half the Game view: the wall is a flat patch, and a frame costs a third.
local function draw()
    return Harness.Screenshot("cache/test/shots/doorway_view.png", { width = 640, height = 360 })
end
if not draw() then
    Harness.Log("skipped: no GPU adapter")
    return
end
Graphics.SetSsrActive(false)

local function frames(count)
    for _ = 1, count do
        Harness.Step(1)
        draw()
    end
end
-- The wall by the camera, which faces away from the doorway's light.
local function wall()
    local r, g, b = Harness.Mean(10, 100, 100, 100)
    return r, (g + b) / 2
end

Graphics.SetSurfaceCacheActive(false)
frames(1)
local dark = wall()
Graphics.SetSurfaceCacheActive(true)
-- lavapipe: red 9 at frame 11, 27 at 18, then within 25.4 to 28.7 up to 60.
frames(20)
local red, rest = wall()
Harness.Log(string.format("the wall: %.1f without the cache, %.1f red and %.1f with it", dark, red, rest))
Harness.Expect(red > 1.5 * dark, "light that bounced lights the dark room")
-- A neutral wall reads twice the rest, from the warm walls and lamp; the red one seven times.
Harness.Expect(red > 3 * rest, "tinted by the red wall")
