-- Baked area lamps beside realtime point lights and a realtime sun with cascades:
-- every light is drawn (none dropped), and the sun casts its cascaded shadows.

Harness.Step(2)
Camera.SetPosition(92.0, 1.6, 0)
Camera.SetYaw(0)
Camera.SetPitch(0)
Camera.ResetHistory()
if not Harness.Render() then
    Harness.Log("skipped: no GPU adapter")
    return
end
Harness.Screenshot("cache/test/shots/lamps_view.png")
local s = Debug.Stats{ window = 1 }
local r, g, b = Harness.Mean(0, 0, 1280, 720)
local mean = 0.2126 * r + 0.7152 * g + 0.0722 * b
Harness.Log(string.format("mean %.1f, lights_dropped %s, shadow_draws %s", mean,
    tostring(s.lights_dropped and s.lights_dropped.last), tostring(s.shadow_draws and s.shadow_draws.last)))
Harness.Expect(mean > 15, "the room is lit")
Harness.Expect(s.lights_dropped.last == 0, "no light is dropped")
Harness.Expect(s.shadow_draws.last > 0, "the sun's cascades draw shadow casters")
