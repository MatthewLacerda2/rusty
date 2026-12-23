-- The default city: boxes on the lots, up to `MAX_PARTS` stacked, taller toward the core.
local Boxes = {}

local MAX_PARTS = 6
local LOT = 80     -- m²
local ALLEY = 0.6
local FACADES = { "brick", "stone", "glass", "render" }

-- `env`: blocks, budget (the entities the buildings take exactly), rand, box, curb, the block's
-- size, the group, cx, cz, reach. Returns the tallest building's `{ h, x, z }`.
function Boxes.build(env)
    local blocks, budget, rand, box = env.blocks, env.budget, env.rand, env.box
    local CURB, BLOCK_X, BLOCK_Z = env.curb, env.block_x, env.block_z
    local groups, cx, cz, reach = env.groups, env.cx, env.cz, env.reach
    local tallest, built = { h = 0 }, 0
    local ideal = #blocks * math.floor(BLOCK_X * BLOCK_Z / LOT)
    local parts = math.max(1, math.min(MAX_PARTS, math.floor(budget / ideal)))
    -- No building stacks past `parts`; the first `short` take one fewer.
    local buildings = math.ceil(budget / parts)
    local short = buildings * parts - budget

    local function building(x0, x1, z0, z1, n)
        local x, z, w, d = (x0 + x1) / 2, (z0 + z1) / 2, x1 - x0 - ALLEY, z1 - z0 - ALLEY
        local core = 1 - math.sqrt((x - cx) ^ 2 + (z - cz) ^ 2) / reach
        local h = (12 + 180 * core * core) * (0.35 + 0.65 * rand())
        local facade = FACADES[1 + math.floor(rand() * #FACADES)]
        local y, share = CURB, (n == 1) and 1 or 0.55
        for k = 1, n do
            local sy = (k == 1) and h * share or h * (1 - 0.55) / math.max(1, n - 1)
            box("Building", groups.Buildings, x, y, z, w, sy, d, facade, k == 1)
            y = y + sy
            w, d = w * 0.8, d * 0.8
        end
        if y > tallest.h then tallest = { h = y, x = x, z = z } end
    end
    for index, b in ipairs(blocks) do
        local count = math.floor(buildings / #blocks) + ((index <= buildings % #blocks) and 1 or 0)
        if count > 0 then
            local rows = math.max(1, math.floor(math.sqrt(count * BLOCK_Z / BLOCK_X) + 0.5))
            rows = math.min(rows, count)
            for r = 0, rows - 1 do
                local in_row = math.floor(count / rows) + ((r < count % rows) and 1 or 0)
                local rz0 = b.z0 + r * BLOCK_Z / rows
                for c = 0, in_row - 1 do
                    built = built + 1
                    local lx0 = b.x0 + c * BLOCK_X / in_row
                    building(lx0, lx0 + BLOCK_X / in_row, rz0, rz0 + BLOCK_Z / rows,
                        parts - ((built <= short) and 1 or 0))
                end
            end
        end
    end
    return tallest
end

return Boxes
