-- What every station is built from. A station stands at its own `x`, apart from the
-- others: its effect about z = 0, a wall behind it, its camera looking along -Z.

return function(p)
    local kit = { seed = p.seed, load = p.load, lights = p.lights, chips = p.chips }

    local function puff(name, nodes)
        return Texture.Bake({ resolution = 64, seed = p.seed, nodes = nodes },
            "assets/textures/" .. name .. ".png", "base_color")
    end
    local white = { id = "white", op = "constant", color = { 1, 1, 1, 1 } }
    local disc = { id = "disc", op = "shape", kind = "circle", size = { 0.9, 0.9 }, softness = 0.45 }
    kit.disc = puff("disc", { white, disc,
        { id = "out", op = "combine_rgb", inputs = { "white", "white", "white", "disc" } } })
    kit.cloud = puff("cloud", { white, disc,
        { id = "n", op = "noise", kind = "fbm", scale = 5.0, octaves = 4 },
        { id = "a", op = "expression", inputs = { "disc", "n" }, expr = "a.r * clamp(2.0 * b.r - 0.2, 0.0, 1.0)" },
        { id = "out", op = "combine_rgb", inputs = { "white", "white", "white", "a" } } })

    Material.DefineAsset("floor", { base_color = { 0.12, 0.12, 0.13 }, roughness = 0.9 })
    Material.DefineAsset("wall", { base_color = { 0.16, 0.15, 0.14 }, roughness = 0.9 })
    Material.DefineAsset("crate", { base_color = { 0.22, 0.13, 0.06 }, roughness = 0.8 })
    Material.DefineAsset("iron", { base_color = { 0.05, 0.05, 0.055 }, roughness = 0.5 })
    Material.DefineAsset("rubble", { base_color = { 0.45, 0.35, 0.25 }, roughness = 0.8 })

    -- A `dissolve` mask: `sum`, about `mean` by `spread`, ranked, so an even amount cuts evenly
    -- from `low` to 0.96: an edge narrower than `low` is gone before the amount falls to 0.
    function kit.mask(name, nodes, sum, mean, spread, low)
        local inputs = {}
        for i, node in ipairs(nodes) do inputs[i] = node.id end
        nodes[#nodes + 1] = { id = "out", op = "expression", inputs = inputs, expr = string.format(
            "%g + %g / (1 + exp(-1.7 * (%s - %g) / %g))", low, 0.96 - low, sum, mean, spread) }
        return Texture.Bake({ resolution = 512, seed = p.seed, nodes = nodes },
            "assets/textures/" .. name .. ".png", "data")
    end

    function kit.lamps(name, x, lamps)
        for part, l in pairs(lamps) do
            local lamp = Scene.CreateEntity(name .. " " .. part, "PointLight")
            Transform.SetPosition(lamp, x + l[1], l[2], l[3])
            Light.SetMode(lamp, "Realtime")
            Light.SetCastShadows(lamp, false)
            Light.SetIntensity(lamp, l[4])
        end
    end

    function kit.solid(name, primitive, material, x, y, z, sx, sy, sz)
        local id = Scene.CreateEntity(name, primitive)
        Transform.SetPosition(id, x, y, z)
        Transform.SetLocalScale(id, sx, sy, sz)
        Material.Set(id, material)
        Scene.SetStatic(id, true)
        return id
    end

    -- The floor collides, so `Cpu` sparks and debris bounce on it.
    function kit.stage(name, x)
        local floor = kit.solid(name .. " floor", "Box", "floor", x, -0.1, 0, 14, 0.2, 14)
        Scene.AddComponent(floor, "Collider")
        kit.solid(name .. " wall", "Box", "wall", x, 3, -2.6, 14, 6, 0.2)
        kit.solid(name .. " crate", "Box", "crate", x - 2.4, 0.4, -1.2, 0.8, 0.8, 0.8)
    end

    -- `fields` are the `Particles` component's (`Component.Fields("Particles")`).
    function kit.emitter(name, x, y, z, fields)
        local id = Scene.CreateEntity(name)
        Transform.SetPosition(id, x, y, z)
        Scene.AddComponent(id, "Particles")
        if fields.seed == nil then fields.seed = p.seed end
        fields.texture = fields.texture or kit.disc
        Component.Set(id, "Particles", fields)
        return id
    end

    -- The station's view, by its name: what its shot, its checks and the bench look through.
    function kit.view(parent, name, x)
        local id = Scene.CreateEntity(name)
        Scene.SetParent(id, parent)
        Scene.AddComponent(id, "Camera")
        Transform.SetPosition(id, x, 1.7, 4.5)
        Transform.SetRotation(id, -10, 0, 0)
    end

    return kit
end
