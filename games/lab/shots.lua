-- One shot a room, from its viewpoint (`scenarios/` take the same positions to read pixels).

return {
    { name = "mirror", position = { -0.5, 1.6, 0 }, target = { -6, 1.6, 0 } },
    { name = "floor", position = { 27.5, 1.2, 0 }, target = { 20, 0.4, 0 } },
    { name = "metal", position = { 44.5, 1.6, -3.5 }, target = { 49, 1.0, -1.5 } },
    { name = "movers", position = { 71.5, 1.6, 0 }, target = { 66, 1.6, 0 } },
    { name = "lamps", position = { 92, 1.6, 0 }, target = { 100, 1.6, 0 } },
    { name = "doorway", position = { 124.5, 1.6, -4 }, target = { 120, 1.2, -0.8 } },
}
