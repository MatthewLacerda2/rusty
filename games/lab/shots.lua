-- One shot a room, from its viewpoint (`scenarios/` take the same positions to read pixels),
-- at half the Game view: a shot is for looking, and the scenarios write theirs too.

local SIZE = { 640, 360 }

return {
    { name = "mirror", position = { -0.5, 1.6, 0 }, target = { -6, 1.6, 0 }, size = SIZE },
    { name = "floor", position = { 27.5, 1.2, 0 }, target = { 20, 0.4, 0 }, size = SIZE },
    { name = "metal", position = { 44.5, 1.6, -3.5 }, target = { 49, 1.0, -1.5 }, size = SIZE },
    { name = "movers", position = { 71.5, 1.6, 0 }, target = { 66, 1.6, 0 }, size = SIZE },
    { name = "lamps", position = { 92, 1.6, 0 }, target = { 100, 1.6, 0 }, size = SIZE },
    { name = "doorway", position = { 124.5, 1.6, -4 }, target = { 120, 1.2, -0.8 }, size = SIZE },
    { name = "walls", position = { 144.6, 2.4, -10.5 }, target = { 144.6, 2.2, 0 }, size = SIZE },
}
