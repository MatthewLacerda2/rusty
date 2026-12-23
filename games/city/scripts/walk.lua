-- The flythrough both cities share (`bench-scenes --walk`): the street camera, and the streamed
-- city's `Walker` with it, go 300 m down the avenue and back. The place is a function of
-- `Time.frameCount` alone, so both cities are at the same spot on the same tick.
local START = 120  -- ticks standing while the first pieces load (the bench's `STAND`)
local AVENUE = 300 -- m, then back to the start

local Walk = {
    fields = {
        speed = { type = "number", default = 6, tooltip = "Metres per second along +Z" },
    },
}

local function find(name, from)
    local id = from or Scene.FindEntityByName(name)
    if not id then return end
    local x, y, z = Transform.GetPosition(id)
    return { id = id, x = x, y = y, z = z }
end

function Walk.Update()
    if not Walk.camera then
        -- The first viewpoint, by its place: a road segment is named `Street` too.
        local views = Scene.FindEntityByName("Viewpoints")
        if not views then return end -- the base has not loaded yet
        Walk.camera = find(nil, Scene.GetChildren(views)[1])
    end
    Walk.walker = Walk.walker or find("Walker")
    local ticks = math.max(0, Time.frameCount() - START)
    local along = (ticks * Walk.speed / 60) % (2 * AVENUE)
    local d = along <= AVENUE and along or 2 * AVENUE - along
    for _, at in ipairs({ Walk.camera, Walk.walker }) do
        Transform.SetPosition(at.id, at.x, at.y, at.z + d)
    end
end

return Walk
