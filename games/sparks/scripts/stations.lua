-- A station is a file in `stations/` named here. It returns `x` (m, its own: the recipe fails
-- on two at one x), `build(kit)` for the recipe, `emitters` (their names), `shot` (the tick from
-- Play's start its picture is taken on; `drawn`, how many ticks before it are drawn too) and, to
-- act in Play, the lifecycle functions of a script.
return {
    -- sorted: one station per line, so two branches adding one land on different lines
    "campfire",
    "chips",
    "collide",
    "debris",
    "dissolve",
    "dust",
    "embers",
    "explosion",
    "load",
    "muzzle",
    "sand",
    "smoke",
    "static",
    "surface",
    "trails",
}
