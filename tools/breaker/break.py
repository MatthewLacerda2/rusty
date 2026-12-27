#!/usr/bin/env python3
"""Makes a model to break: `<Name>`, the whole, and `<Name>_BREAK0`, `_BREAK1`, …, the pieces
it cuts into, modelled in place (`docs/api/Assets.md`, *Models made to break*).

    python3 tools/breaker/break.py box -o assets/models/crate.glb --name Crate --size 1 1 1
    python3 tools/breaker/break.py cylinder -o vase.glb --radius 0.15 --height 0.5
    python3 tools/breaker/break.py rock.obj -o rock_broken.glb --pieces 16 --seed 3

A primitive (`box`, `sphere`, `cylinder`), or a closed convex `.obj`, `.glb` or `.gltf`, is cut
by the planes halfway between points spread inside it. The same arguments write the same
bytes. A model it can't cut cleanly (open, concave) is refused. An input model's materials
and UVs are not carried over."""

import argparse
import math
import random
import struct
import sys
from pathlib import Path

import gltf
import shapes
from solid import Refused, centroid, check, clip, corners, dot, planes, sub, unit

PRIMITIVES = ("box", "sphere", "cylinder")


def welded(triangles):
    """Faces whose shared corners are one value."""
    every = [p for t in triangles for p in t]
    if not every or not all(math.isfinite(x) for p in every for x in p):
        raise Refused("the model holds no triangles, or a corner that is not a number")
    extent = max(max(p[i] for p in every) - min(p[i] for p in every) for i in range(3))
    grid = (extent or 1.0) * 1e-5
    seen = {}
    faces = []
    for triangle in triangles:
        points = [seen.setdefault(tuple(round(x / grid) for x in p), p) for p in triangle]
        if len(set(points)) == 3:
            faces.append((points, False))
    return faces


def read_obj(path):
    points, triangles = [], []
    for line in Path(path).read_text().splitlines():
        words = line.split()
        if words[:1] == ["v"]:
            points.append(tuple(float(w) for w in words[1:4]))
        elif words[:1] == ["f"]:
            at = [int(w.split("/")[0]) for w in words[1:]]
            face = [points[i - 1 if i > 0 else i] for i in at]
            triangles += [[face[0], b, c] for b, c in zip(face[1:], face[2:])]
    return triangles


def load(path):
    kind = Path(path).suffix.lower()
    if kind not in (".obj", ".glb", ".gltf"):
        raise Refused(f"{path}: not one of {', '.join(PRIMITIVES)}, nor a .obj, .glb or .gltf")
    try:
        return welded(read_obj(path) if kind == ".obj" else gltf.triangles(path))
    except (OSError, ValueError, LookupError, TypeError, RecursionError, struct.error) as error:
        raise Refused(f"{path}: cannot read it: {error!r}") from error


def seeds(faces, count, rng):
    """Points inside, each the farthest from the others of a few tries, so no two crowd."""
    points = corners(faces)
    low = [min(p[i] for p in points) for i in range(3)]
    high = [max(p[i] for p in points) for i in range(3)]
    walls = planes(faces)

    def inside():
        for _ in range(100_000):
            p = tuple(low[i] + rng.random() * (high[i] - low[i]) for i in range(3))
            if all(dot(n, p) < d for n, d in walls):
                return p
        raise Refused("the model is too thin to place pieces inside")

    chosen = [inside()]
    while len(chosen) < count:
        tries = [inside() for _ in range(8)]
        chosen.append(max(tries, key=lambda p: min(dot(sub(p, q), sub(p, q)) for q in chosen)))
    return chosen


def shatter(faces, count, seed):
    """The cell of each seed: what of the solid is nearer to it than to any other."""
    if not 2 <= count <= 256:
        raise Refused("--pieces must be from 2 to 256")
    points = seeds(faces, count, random.Random(seed))
    pieces = []
    for mine in points:
        piece = faces
        for other in points:
            if other is mine or not piece:
                continue
            normal = unit(sub(other, mine))
            middle = tuple((a + b) / 2 for a, b in zip(mine, other))
            piece = clip(piece, normal, dot(normal, middle))
        pieces.append(piece)
    return pieces


def build(args):
    if args.solid in PRIMITIVES:
        faces = shapes.primitive(args.solid, args.size, args.radius, args.height, args.sides)
    else:
        faces = load(args.solid)
    faces = check(faces)
    name = args.name or Path(args.output).stem
    if "_break" in name.lower() or "_lod" in name.lower():
        raise Refused(f"--name {name}: a whole model's name holds no _BREAK or _LOD")
    parts = [(name, (0.0, 0.0, 0.0), faces)]
    for i, piece in enumerate(shatter(faces, args.pieces, args.seed)):
        at = tuple(gltf.f32(x) for x in centroid(piece))
        parts.append((f"{name}_BREAK{i}", at, piece))
    gltf.write(args.output, parts, args.color)


def parser():
    p = argparse.ArgumentParser(description=__doc__,
                                formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("solid", help="box, sphere, cylinder, or a .obj, .glb or .gltf file")
    p.add_argument("-o", "--output", required=True, help="the .glb to write")
    p.add_argument("--name", help="the whole's name (default: the output file's)")
    p.add_argument("--pieces", type=int, default=10)
    p.add_argument("--seed", type=int, default=0)
    p.add_argument("--size", type=float, nargs=3, default=[1.0, 1.0, 1.0], help="a box's, m")
    p.add_argument("--radius", type=float, default=0.5, help="a sphere's or cylinder's, m")
    p.add_argument("--height", type=float, default=1.0, help="a cylinder's, m")
    p.add_argument("--sides", type=int, default=16, help="around a sphere or cylinder")
    p.add_argument("--color", type=float, nargs=3, default=[0.8, 0.8, 0.8], help="linear RGB")
    return p


def main(argv=None):
    args = parser().parse_args(argv)
    try:
        build(args)
    except (Refused, OSError) as error:
        print(f"break: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
