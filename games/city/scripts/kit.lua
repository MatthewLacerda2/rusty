-- The `buildings = "nolan"` city: the kit in place of the boxes, the rest of `objects` as
-- clutter in the back yards.
local Kit = {}

local DIR = "assets/models/kit/"
local SETBACK = 2.6 -- m: the widest front projection
local YARD_CELL = 2 -- m: one box a cell
local YARD_DEPTH = 19 -- m from the block edge

-- Metallic and roughness a role; `COLOR_0` is the paint.
local ROLES = {
    facade = { 0, 0.85 }, base = { 0, 0.8 }, trim = { 0, 0.7 }, roof = { 0, 0.9 },
    frame = { 0, 0.5 }, door = { 0, 0.6 }, glass = { 0.2, 0.15 }, curtain = { 0.3, 0.1 },
    metal = { 0.6, 0.5 },
}

local function read()
    local files = {}
    for _, asset in ipairs(Assets.Manifest()) do
        local name = asset.path:match("^" .. DIR .. "(.+)%.glb$")
        if name then
            local f = { name = name, path = asset.path, parts = {},
                        min = { x = 0, y = 0, z = 0 }, max = { x = 0, y = 0, z = 0 } }
            for _, s in ipairs(asset.subObjects) do
                f.parts[#f.parts + 1] = s.id
                -- A fire escape hangs past the body.
                if s.id == "Facade" then f.back = -s.min.z end
                for _, k in ipairs({ "x", "y", "z" }) do
                    f.min[k] = math.min(f.min[k], s.min[k])
                    f.max[k] = math.max(f.max[k], s.max[k])
                end
            end
            files[name] = f
        end
    end
    return files
end

local function of(files, pattern)
    local found = {}
    for name, f in pairs(files) do
        if name:match(pattern) then found[#found + 1] = f end
    end
    table.sort(found, function(a, b) return a.name < b.name end)
    if #found == 0 then error("city: no kit file matches " .. pattern .. " under " .. DIR) end
    return found
end

local shared = {}
local function share(id)
    for slot, key in ipairs(Material.GetAll(id)) do
        local role = key:match("CityGen_(%a+)")
        if not ROLES[role] then error("city: a kit material with no role: " .. key) end
        if not shared[role] then
            shared[role] = "nolan_" .. role
            local m = ROLES[role]
            Material.DefineAsset(shared[role], { metallic = m[1], roughness = m[2] })
            Material.SetAt(id, slot - 1, shared[role])
            -- Rails are seen from both sides.
            if role == "metal" then Material.SetRenderFace(id, "Both") end
        else
            Material.SetAt(id, slot - 1, shared[role])
        end
    end
end

-- The body's parts by height, differing by file: all collide.
local BODY = { Base = true, Curtain = true, Facade = true }

-- Returns the entities instanced and the tallest `{ h, x, z }`.
function Kit.build(env)
    local files = read()
    local rows = of(files, "^brownstone_")
    for _, pattern in ipairs({ "^tenement_", "^storefront_%a$" }) do
        for _, f in ipairs(of(files, pattern)) do rows[#rows + 1] = f end
    end
    local west, east = of(files, "^storefront_left$")[1], of(files, "^storefront_right$")[1]
    local glass, deco = of(files, "^glass_tower_"), of(files, "^deco_setback_")
    local rand, used, full = env.rand, 0, false
    local tallest = { h = 0 }

    local function place(f, x, z, yaw)
        if full or used + #f.parts > env.budget then full = true; return false end
        for _, part in ipairs(f.parts) do
            local id = Scene.Instantiate(f.path .. "::" .. part, part)
            Scene.SetParent(id, env.buildings)
            Transform.SetPosition(id, x, env.curb, z)
            Transform.SetRotation(id, 0, yaw, 0)
            share(id)
            if BODY[part] then
                Scene.AddComponent(id, "Collider")
                Physics.SetColliderShape(id, { kind = "Mesh", convex = true })
            end
            Scene.SetStatic(id, true)
        end
        used = used + #f.parts
        if env.curb + f.max.y > tallest.h then tallest = { h = env.curb + f.max.y, x = x, z = z } end
        return true
    end

    -- `side`: -1 west, 1 east. Returns the metres taken.
    local function tower(b, side)
        local x = side < 0 and b.x0 or b.x1
        local core = 1 - math.sqrt((x - env.cx) ^ 2 + ((b.z0 + b.z1) / 2 - env.cz) ^ 2) / env.reach
        local roll, pick = rand(), rand()
        if roll > 0.25 + 0.6 * core then return 0 end
        local kit = (roll < core * core) and glass or deco
        local f = kit[1 + math.floor(pick * #kit)]
        -- Faces the avenue: depth along x.
        local front, back = f.max.z, -f.min.z
        local edge = x - side * 2
        local cx = edge - side * front
        local cz = (b.z0 + b.z1) / 2 + side * (f.min.x + f.max.x) / 2
        if not place(f, cx, cz, side * 90) then return 0 end
        return 2 + front + back + 2
    end

    local function row(b, x0, x1, north)
        local yaw = north and 0 or 180
        local function stand(f, x)
            local z = north and (b.z1 - SETBACK - f.back) or (b.z0 + SETBACK + f.back)
            local cx = north and (x - f.min.x) or (x + f.max.x)
            return place(f, cx, z, yaw)
        end
        local function width(f) return f.max.x - f.min.x end
        -- Turned around, left is east.
        local first, last = north and west or east, north and east or west
        if not stand(first, x0) then return end
        x0, x1 = x0 + width(first), x1 - width(last)
        if not stand(last, x1) then return end
        while true do
            local fits = {}
            for _, f in ipairs(rows) do
                if width(f) <= x1 - x0 then fits[#fits + 1] = f end
            end
            if #fits == 0 then break end
            local f = fits[1 + math.floor(rand() * #fits)]
            if not stand(f, x0) then return end
            x0 = x0 + width(f)
        end
    end

    local spans = {}
    for _, b in ipairs(env.blocks) do
        local w, e = tower(b, -1), tower(b, 1)
        local x0, x1 = b.x0 + w, b.x1 - e
        row(b, x0, x1, true)
        row(b, x0, x1, false)
        spans[#spans + 1] = { x0 = x0, x1 = x1, z0 = b.z0 + YARD_DEPTH, z1 = b.z1 - YARD_DEPTH }
    end

    local left = env.budget - used
    local cells, room = {}, 0
    for i, s in ipairs(spans) do
        local nx = math.max(0, math.floor((s.x1 - s.x0) / YARD_CELL))
        local nz = math.max(0, math.floor((s.z1 - s.z0) / YARD_CELL))
        cells[i] = { nx = nx, n = nx * nz }
        room = room + nx * nz
    end
    if left > room then
        error(string.format("city: buildings=nolan has room for %d entities fewer than objects asks: "
            .. "ask for fewer objects or a larger size", left - room))
    end
    local CLUTTER = { "pavement", "steel", "barrier", "render" }
    local seen, taken = 0, 0
    for i, s in ipairs(spans) do
        local c = cells[i]
        seen = seen + c.n
        local quota = room > 0 and math.floor(left * seen / room) - taken or 0
        taken = taken + quota
        for k = 0, quota - 1 do
            local cell = math.floor(k * c.n / quota)
            local x = s.x0 + (cell % c.nx + 0.5) * YARD_CELL
            local z = s.z0 + (math.floor(cell / c.nx) + 0.5) * YARD_CELL
            local w, h = 0.4 + 1.2 * rand(), 0.3 + 1.3 * rand()
            env.box("Clutter", env.yards, x, env.curb, z, w, h, w, CLUTTER[1 + math.floor(rand() * #CLUTTER)])
        end
    end
    return used, tallest
end

return Kit
