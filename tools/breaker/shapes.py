"""The primitives the breaker cuts, centred on the origin, +Y up."""

import math

from solid import Refused


def ring(sides, radius, y):
    turns = (2.0 * math.pi * i / sides for i in range(sides))
    return [(radius * math.cos(a), y, -radius * math.sin(a)) for a in turns]


def band(low, high):
    """The faces between two rings, outward; a ring of one point is a pole."""
    faces = []
    n = max(len(low), len(high))
    for i in range(n):
        points = [low[i % len(low)], low[(i + 1) % len(low)]]
        points += [high[(i + 1) % len(high)], high[i % len(high)]]
        faces.append((list(dict.fromkeys(points)), False))
    return faces


def box(x, y, z):
    at = lambda i: ((x if i & 1 else -x) / 2, (y if i & 2 else -y) / 2, (z if i & 4 else -z) / 2)
    sides = ((0, 4, 6, 2), (1, 3, 7, 5), (0, 1, 5, 4), (2, 6, 7, 3), (0, 2, 3, 1), (4, 5, 7, 6))
    return [([at(i) for i in side], False) for side in sides]


def cylinder(radius, height, sides):
    low, high = ring(sides, radius, -height / 2), ring(sides, radius, height / 2)
    return band(low, high) + [(low[::-1], False), (high, False)]


def sphere(radius, sides):
    stacks = max(sides // 2, 2)
    rings = [[(0.0, -radius, 0.0)]]
    for i in range(1, stacks):
        a = math.pi * i / stacks - math.pi / 2
        rings.append(ring(sides, radius * math.cos(a), radius * math.sin(a)))
    rings.append([(0.0, radius, 0.0)])
    return [face for low, high in zip(rings, rings[1:]) for face in band(low, high)]


def primitive(kind, extents, radius, height, sides):
    for name, value in (("size", min(extents)), ("size", max(extents)), ("radius", radius),
                        ("height", height)):
        if not (math.isfinite(value) and value > 0.0):
            raise Refused(f"--{name} must be a positive length")
    if not 3 <= sides <= 128:
        raise Refused("--sides must be from 3 to 128")
    if kind == "box":
        return box(*extents)
    if kind == "cylinder":
        return cylinder(radius, height, sides)
    return sphere(radius, sides)
