-- The room past the doorway sees no lamp: the surface cache's bounces light it, tinted by the
-- red wall beside the lamp.

Harness.Step(2)
Scene.SetActive(Scene.FindEntityByName("MirrorView"), false)
Scene.SetActive(Scene.FindChild(Scene.FindEntityByName("Viewpoints"), "DoorwayView"), true)
Camera.ResetHistory()
if not Harness.Render() then
    Harness.Log("skipped: no GPU adapter")
    return
end
Graphics.SetSsrActive(false)

local function frames(count)
    for _ = 1, count do
        Harness.Step(1)
        Harness.Render()
    end
end
-- The wall by the camera, which faces away from the doorway's light.
local function wall()
    local r, g, b = Harness.Mean(20, 200, 200, 200)
    return r, (g + b) / 2
end

Graphics.SetSurfaceCacheActive(false)
frames(1)
local dark = wall()
Graphics.SetSurfaceCacheActive(true)
frames(20)
Harness.Screenshot("cache/test/shots/doorway_view.png")
local red, rest = wall()
Harness.Log(string.format("the wall: %.1f without the cache, %.1f red and %.1f with it", dark, red, rest))
Harness.Expect(red > 1.5 * dark, "light that bounced lights the dark room")
Harness.Expect(red > 1.1 * rest, "tinted by the red wall")
