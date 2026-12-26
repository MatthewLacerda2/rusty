-- Rigid moving cubes and balls seen in the mirror, with `trace_dynamic_objects` on and
-- off: the mirror shows a mover only with the switch on, and the moving objects' ray
-- tree is rebuilt only then.

Harness.Step(2)
Scene.SetActive(Scene.FindEntityByName("MirrorView"), false)
Scene.SetActive(Scene.FindChild(Scene.FindEntityByName("Viewpoints"), "MoversView"), true)
Camera.SetPosition(71.5, 1.6, 0)
Camera.SetYaw(180)
Camera.SetPitch(0)
Graphics.SetSsrQuality("Custom")

-- Half the Game view: only a wide band is read.
local function draw()
    return Harness.Screenshot("cache/test/shots/movers_on.png", { width = 640, height = 360 })
end
-- The band of the mirror where the movers show, as a mean over a wide rectangle.
local function band()
    local r, g, b = Harness.Mean(220, 170, 160, 65)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b
end
local function frame(trace)
    Graphics.SetSsrTraceDynamicObjects(trace)
    Camera.ResetHistory()
    draw() -- the switch rebuilds once
    Harness.Step(1)
    draw()
    return band(), Debug.Stats{ window = 1 }
end

Harness.Step(30) -- the movers are mid-sway
if not draw() then
    Harness.Log("skipped: no GPU adapter")
    return
end
local off, off_stats = frame(false)
local on, on_stats = frame(true)
Harness.Log(string.format("mirror band: off %.1f, on %.1f; moving rebuilds off %s on %s", off, on, tostring(off_stats.ray_moving_rebuilds.last), tostring(on_stats.ray_moving_rebuilds.last)))
-- lavapipe: off 42.4, on 104.1.
Harness.Expect(on > off + 3, string.format("the movers show in the mirror only with the switch on (off %.1f, on %.1f)", off, on))
Harness.Expect(on_stats.ssr_ray_texels.last > 0, "the room's volume traces SSR rays")
Harness.Expect(off_stats.ray_moving_rebuilds.last == 0, "the switch off rebuilds no moving ray tree")
Harness.Expect(on_stats.ray_moving_rebuilds.last >= 1, "the switch on rebuilds it the frame the movers moved")

-- With it on and the movers still swaying, a later frame builds it again; the static
-- tree is not rebuilt by a mover.
Harness.Step(10)
local _, later = frame(true)
Harness.Expect(later.ray_moving_rebuilds.last >= 1, "a frame after the movers moved rebuilds the moving tree")
Harness.Expect(later.ray_tree_rebuilds.last == 0, "a mover rebuilds no static ray tree")
