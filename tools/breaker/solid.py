"""Convex solids as lists of faces, cut by planes. A face is `(points, inside)`: its corners
counter-clockwise from outside, and whether a cut made it."""

import math

# Corners and planes closer than this share of the solid's size are one.
EPSILON = 1e-7


class Refused(Exception):
    """A solid that can't be cut cleanly, with the reason."""


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(a):
    length = math.sqrt(dot(a, a))
    return (a[0] / length, a[1] / length, a[2] / length) if length else a


def corners(faces):
    return list(dict.fromkeys(p for points, _ in faces for p in points))


def size(faces):
    points = corners(faces)
    return max(max(p[i] for p in points) - min(p[i] for p in points) for i in range(3))


def plane(points):
    """The face's outward unit normal and offset, by Newell's method."""
    n = (0.0, 0.0, 0.0)
    for a, b in zip(points, points[1:] + points[:1]):
        n = tuple(x + y for x, y in zip(n, cross(a, b)))
    n = unit(n)
    return n, sum(dot(n, p) for p in points) / len(points)


def planes(faces):
    """The planes of the faces that have an area: a sliver's normal is noise."""
    least = 1e-9 * size(faces) ** 2

    def area(points):
        rel = [sub(p, points[0]) for p in points]
        total = (0.0, 0.0, 0.0)
        for a, b in zip(rel[1:], rel[2:]):
            total = tuple(x + y for x, y in zip(total, cross(a, b)))
        return math.sqrt(dot(total, total))

    return [plane(points) for points, _ in faces if area(points) > least]


def volume(faces):
    """Signed: negative when the faces wind inwards."""
    six = 0.0
    origin = faces[0][0][0]
    for points, _ in faces:
        rel = [sub(p, origin) for p in points]
        for b, c in zip(rel[1:], rel[2:]):
            six += dot(rel[0], cross(b, c))
    return six / 6.0


def centroid(faces):
    origin = faces[0][0][0]
    total, weight = [0.0, 0.0, 0.0], 0.0
    for points, _ in faces:
        rel = [sub(p, origin) for p in points]
        for b, c in zip(rel[1:], rel[2:]):
            v = dot(rel[0], cross(b, c))
            weight += v
            for i in range(3):
                total[i] += v * (rel[0][i] + b[i] + c[i]) / 4.0
    return tuple(origin[i] + total[i] / weight for i in range(3))


def is_closed(faces):
    """Every edge walked once each way."""
    edges = {}
    for points, _ in faces:
        for a, b in zip(points, points[1:] + points[:1]):
            edges[(a, b)] = edges.get((a, b), 0) + 1
    return bool(edges) and all(n == 1 and edges.get((b, a)) == 1 for (a, b), n in edges.items())


def check(faces):
    """Refuses a solid that is flat, open or concave; returns it winding outwards."""
    if not faces or size(faces) <= 0.0:
        raise Refused("the model holds no solid")
    if not is_closed(faces):
        raise Refused("the model is open: some edge does not join two faces")
    if volume(faces) < 0.0:
        faces = [(points[::-1], inside) for points, inside in faces]
    scale = size(faces)
    if volume(faces) <= EPSILON * scale**3:
        raise Refused("the model encloses no volume")
    every = corners(faces)
    for n, d in planes(faces):
        if any(dot(n, p) - d > 1e-4 * scale for p in every):
            raise Refused("the model is concave: cut it into convex parts first")
    return faces


def clip(faces, normal, offset):
    """What of `faces` lies where `dot(normal, p) <= offset`, the cut closed."""
    eps = EPSILON * size(faces)
    away = {p: dot(normal, p) - offset for p in corners(faces)}
    away = {p: 0.0 if abs(d) <= eps else d for p, d in away.items()}
    if all(d <= 0.0 for d in away.values()):
        return faces
    if all(d >= 0.0 for d in away.values()):
        return []
    made = {}

    def crossing(a, b):
        # The same corner for both faces on this edge, whichever way each walks it.
        key = (min(a, b), max(a, b))
        if key not in made:
            p, q = key
            t = away[p] / (away[p] - away[q])
            point = tuple(p[i] + (q[i] - p[i]) * t for i in range(3))
            near = (m for m in list(away) if dot(sub(m, point), sub(m, point)) <= eps * eps)
            point = next(near, point)
            away.setdefault(point, 0.0)
            made[key] = point
        return made[key]

    kept = []
    for points, inside in faces:
        out = []
        for a, b in zip(points, points[1:] + points[:1]):
            if away[a] <= 0.0:
                out.append(a)
            if away[a] * away[b] < 0.0:
                out.append(crossing(a, b))
        out = [p for i, p in enumerate(out) if p != out[i - 1]]
        if len(out) >= 3 and any(away[p] < 0.0 for p in out):
            kept.append((out, inside))
    cap = close(kept, normal)
    return kept + [(cap, True)]


def close(faces, normal):
    """The cut's face: the edges no other face walks back, chained."""
    edges = {(a, b) for points, _ in faces for a, b in zip(points, points[1:] + points[:1])}
    after = {b: a for a, b in edges if (b, a) not in edges}
    if len(after) < 3:
        raise Refused("a cut left no face to close it with: try another seed")
    start = min(after)
    ring = [start]
    while after.get(ring[-1]) != start:
        step = after.get(ring[-1])
        if step is None or step in ring:
            raise Refused("a cut did not close: try another seed")
        ring.append(step)
    if len(ring) != len(after) or dot(plane(ring)[0], normal) <= 0.0:
        raise Refused("a cut did not close: try another seed")
    return ring
