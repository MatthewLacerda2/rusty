-- The street meshes. Each segment is two: the asphalt, and the `Walk` beside it (the
-- sidewalks and their curbs), so each takes its own material.
local Streets = {}

-- Each quad is wound to face along `n`.
local function mesh_builder()
    local m = { positions = {}, indices = {}, n = 0 }
    function m.quad(c, n)
        local a, b, d = c[1], c[2], c[3]
        local u = { b[1] - a[1], b[2] - a[2], b[3] - a[3] }
        local v = { d[1] - a[1], d[2] - a[2], d[3] - a[3] }
        local cross = { u[2] * v[3] - u[3] * v[2], u[3] * v[1] - u[1] * v[3], u[1] * v[2] - u[2] * v[1] }
        if cross[1] * n[1] + cross[2] * n[2] + cross[3] * n[3] < 0 then c = { c[4], c[3], c[2], c[1] } end
        for _, q in ipairs(c) do
            for k = 1, 3 do m.positions[#m.positions + 1] = q[k] end
        end
        for _, k in ipairs({ 0, 1, 2, 0, 2, 3 }) do m.indices[#m.indices + 1] = m.n + k end
        m.n = m.n + 4
    end
    function m.top(x0, x1, z0, z1, y) m.quad({ { x0, y, z0 }, { x0, y, z1 }, { x1, y, z1 }, { x1, y, z0 } }, { 0, 1, 0 }) end
    function m.bottom(x0, x1, z0, z1, y) m.quad({ { x0, y, z0 }, { x0, y, z1 }, { x1, y, z1 }, { x1, y, z0 } }, { 0, -1, 0 }) end
    function m.wall_x(x, z0, z1, y0, y1, nx) m.quad({ { x, y0, z0 }, { x, y1, z0 }, { x, y1, z1 }, { x, y0, z1 } }, { nx, 0, 0 }) end
    function m.wall_z(z, x0, x1, y0, y1, nz) m.quad({ { x0, y0, z }, { x0, y1, z }, { x1, y1, z }, { x1, y0, z } }, { 0, 0, nz }) end
    return m
end

local function create(name, m)
    Mesh.Create(name, { positions = m.positions, indices = m.indices })
end

-- One metre along Z, scaled to its length.
local function strip(c, name, w, walk, deck)
    local road, side, h, a = mesh_builder(), mesh_builder(), w / 2, w / 2 - walk
    local low = deck and -c.deck or 0
    road.top(-a, a, -0.5, 0.5, 0)
    side.top(-h, -a, -0.5, 0.5, c.curb); side.top(a, h, -0.5, 0.5, c.curb)
    side.wall_x(-a, -0.5, 0.5, 0, c.curb, 1); side.wall_x(a, -0.5, 0.5, 0, c.curb, -1)
    side.wall_x(-h, -0.5, 0.5, low, c.curb, -1); side.wall_x(h, -0.5, 0.5, low, c.curb, 1)
    if deck then side.bottom(-h, h, -0.5, 0.5, low) end
    create(name, road); create(name .. "Walk", side)
end

local function tile(c, name, deck)
    local road, side = mesh_builder(), mesh_builder()
    local hx, hz, ax, az = c.ave / 2, c.st / 2, c.ave / 2 - c.ave_walk, c.st / 2 - c.st_walk
    for _, sx in ipairs({ -1, 1 }) do
        for _, sz in ipairs({ -1, 1 }) do
            side.top(math.min(sx * ax, sx * hx), math.max(sx * ax, sx * hx),
                math.min(sz * az, sz * hz), math.max(sz * az, sz * hz), c.curb)
            side.wall_x(sx * ax, math.min(sz * az, sz * hz), math.max(sz * az, sz * hz), 0, c.curb, -sx)
            side.wall_z(sz * az, math.min(sx * ax, sx * hx), math.max(sx * ax, sx * hx), 0, c.curb, -sz)
        end
    end
    road.top(-ax, ax, -az, az, 0)
    road.top(-ax, ax, az, hz, 0); road.top(-ax, ax, -hz, -az, 0)
    road.top(ax, hx, -az, az, 0); road.top(-hx, -ax, -az, az, 0)
    if deck then side.bottom(-hx, hx, -hz, hz, -c.deck) end
    create(name, road); create(name .. "Walk", side)
end

-- `c`: the avenue's and street's widths and sidewalks, the curb, the deck's thickness and
-- whether the city stacks decks.
function Streets.meshes(c)
    strip(c, "Avenue", c.ave, c.ave_walk); strip(c, "Street", c.st, c.st_walk); tile(c, "Crossing")
    if c.decks then strip(c, "AvenueDeck", c.ave, c.ave_walk, true); tile(c, "CrossingDeck", true) end
end

return Streets
