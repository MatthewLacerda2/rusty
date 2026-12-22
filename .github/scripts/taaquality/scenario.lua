-- One mode of `make taa-quality`; `render.py` writes `local RUN = { … }` above this.
-- A change to the settling, the drift or the move makes every kept table incomparable.
local OUT, MODE = RUN.out, RUN.mode

if #RUN.view == 5 then
    Camera.SetPosition(RUN.view[1], RUN.view[2], RUN.view[3])
    Camera.SetYaw(RUN.view[4])
    Camera.SetPitch(RUN.view[5])
elseif #RUN.view == 1 then
    local id = Scene.FindEntityByName(RUN.view[1])
    if id == nil then error("no entity named '" .. RUN.view[1] .. "' to take the view of") end
    local pitch, yaw = Transform.GetRotation(id)
    Camera.SetPosition(Transform.GetPosition(id))
    Camera.SetYaw(-90 - yaw)
    Camera.SetPitch(pitch)
end
local px, py, pz = Camera.GetPosition()
local yaw, pitch = Camera.GetYaw(), Camera.GetPitch()
local rx, ry, rz = Camera.GetRight()
local function pose(strafe, turn)
    Camera.SetPosition(px + rx * strafe, py + ry * strafe, pz + rz * strafe)
    Camera.SetYaw(yaw + turn)
    Camera.SetPitch(pitch)
end
-- Posed before the tick, so it sees the pose, and after: a game script may have moved it.
local function tick(strafe, turn)
    pose(strafe, turn)
    Harness.Step(1)
    pose(strafe, turn)
end

local function set_mode()
    -- The player's options gate what the camera asks for. `play` saves neither.
    Graphics.SetOption("taa", true)
    Graphics.SetOption("fxaa", true)
    Graphics.SetRenderScale(RUN.scale)
    Graphics.SetTaaActive(RUN.taa)
    Graphics.SetFxaaActive(RUN.fxaa)
    Graphics.SetMotionBlurActive(false) -- it would hide what the fast move shows
    if RUN.taa then
        Graphics.SetTaaQuality(RUN.quality)
        Graphics.SetTaaMipBias(RUN.mip)
        Graphics.SetTaaContrastAdaptiveSharpening(0)
        Graphics.SetTaaBaseBlendFactor(0.9)
        Graphics.SetTaaVarianceClampScale(0.9)
        Graphics.SetTaaJitterScale(1)
        Graphics.SetTaaAntiFlicker(0.5)
    end
end

set_mode()
tick(0, 0)
set_mode() -- a game's own `Start` may have changed it
tick(0, 0)
Harness.Expect(Graphics.GetTaaActive() == RUN.taa and Graphics.GetFxaaActive() == RUN.fxaa
    and Graphics.GetOption("taa") and Graphics.GetOption("fxaa")
    and math.abs(Graphics.GetRenderScale() - RUN.scale) < 0.001,
    MODE .. ": the Graphics setters took (if not, the scene has no active screen camera, "
    .. "or a script sets them every tick)")
Camera.ResetHistory()
Harness.Screenshot(OUT .. "/first.png")
Harness.Screenshot(OUT .. "/still.png", { settle = 96 })
for i = 1, 8 do
    Harness.Screenshot(OUT .. "/flick_" .. i .. ".png")
end
-- Slow drift: about a third of a pixel a frame.
for k = 1, 24 do
    tick(0.0005 * k, 0.02 * k)
    if k > 8 then
        Harness.Screenshot(OUT .. string.format("/drift_%02d.png", k))
    else
        Harness.Render()
    end
end
-- Fast move: 2 cm and 0.6 degrees a frame (36 degrees a second at 60 fps).
Camera.ResetHistory()
for k = 1, 40 do
    tick(0.02 * k, 0.6 * k)
    if k > 20 then
        Harness.Screenshot(OUT .. string.format("/move_%02d.png", k))
    else
        Harness.Render()
    end
end
Harness.Log(string.format("%s: scale %.2f taa %s fxaa %s, from %.2f,%.2f,%.2f yaw %.1f pitch %.1f", MODE,
    Graphics.GetRenderScale(), tostring(Graphics.GetTaaActive()), tostring(Graphics.GetFxaaActive()), px, py, pz, yaw, pitch))
