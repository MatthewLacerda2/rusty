-- Moves its entity back and forth along +Z by `reach` metres, `period` seconds a
-- round, from where it starts: a non-static object that is always moving.

local Sway = {
    fields = {
        reach = { type = "number", default = 1.0, range = { 0, 20 }, tooltip = "Metres to each side" },
        period = { type = "number", default = 4.0, range = { 0.1, 60 }, tooltip = "Seconds per round" },
    },
}

function Sway.Start(id)
    local x, y, z = Transform.GetPosition(id)
    Sway.home = { x, y, z }
    Sway.t = 0
end

function Sway.Update(id, dt)
    Sway.t = Sway.t + dt
    local h = Sway.home
    Transform.SetPosition(id, h[1], h[2], h[3] + Sway.reach * math.sin(2 * math.pi * Sway.t / Sway.period))
end

return Sway
