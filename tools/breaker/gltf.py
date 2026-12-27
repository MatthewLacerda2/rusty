"""The glTF the breaker reads and writes, with the standard library only."""

import base64
import json
import math
import struct
from pathlib import Path

from solid import Refused, cross, dot, sub

COMPONENTS = {5121: "B", 5123: "H", 5125: "I", 5126: "f"}


def f32(x):
    return struct.unpack("<f", struct.pack("<f", x))[0]


def mat_mul(a, b):
    return [[sum(a[r][k] * b[k][c] for k in range(4)) for c in range(4)] for r in range(4)]


def local(node):
    if "matrix" in node:
        m = node["matrix"]
        return [[m[c * 4 + r] for c in range(4)] for r in range(4)]
    x, y, z, w = node.get("rotation", [0, 0, 0, 1])
    s = node.get("scale", [1, 1, 1])
    t = node.get("translation", [0, 0, 0])
    rot = [
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ]
    return [[rot[r][c] * s[c] for c in range(3)] + [t[r]] for r in range(3)] + [[0, 0, 0, 1]]


def triangles(path):
    """The model's triangles in model space."""
    data = Path(path).read_bytes()
    blob = b""
    if data[:4] == b"glTF":
        length = struct.unpack_from("<I", data, 12)[0]
        doc = json.loads(data[20 : 20 + length])
        blob = data[28 + length :]
    else:
        doc = json.loads(data)
    buffers = []
    for buffer in doc.get("buffers", []):
        uri = buffer.get("uri")
        if uri is None:
            buffers.append(blob)
        elif uri.startswith("data:"):
            buffers.append(base64.b64decode(uri.split(",", 1)[1]))
        else:
            buffers.append((Path(path).parent / uri).read_bytes())

    def read(index, width):
        accessor = doc["accessors"][index]
        view = doc["bufferViews"][accessor["bufferView"]]
        code = COMPONENTS[accessor["componentType"]] * width
        stride = view.get("byteStride", struct.calcsize("<" + code))
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        data = buffers[view["buffer"]]
        return [struct.unpack_from("<" + code, data, start + i * stride)
                for i in range(accessor["count"])]

    out = []

    def walk(index, parent):
        node = doc["nodes"][index]
        world = mat_mul(parent, local(node))
        if "mesh" in node:
            for primitive in doc["meshes"][node["mesh"]]["primitives"]:
                if primitive.get("mode", 4) != 4:
                    raise Refused("the model holds lines or points")
                points = read(primitive["attributes"]["POSITION"], 3)
                points = [tuple(sum(world[r][c] * p[c] for c in range(3)) + world[r][3]
                                for r in range(3)) for p in points]
                order = range(len(points))
                if "indices" in primitive:
                    order = [i[0] for i in read(primitive["indices"], 1)]
                for i in range(0, len(order) - 2, 3):
                    out.append([points[order[i + k]] for k in range(3)])
        for child in node.get("children", []):
            walk(child, world)

    identity = [[float(r == c) for c in range(4)] for r in range(4)]
    scene = doc.get("scenes", [{}])[doc.get("scene", 0)]
    for root in scene.get("nodes", []):
        walk(root, identity)
    return out


def fan(points):
    """Triangles of a convex face, from its middle when a corner would give a flat one."""
    tris = [(points[0], b, c) for b, c in zip(points[1:], points[2:])]

    def flat(t):
        u, v = sub(t[1], t[0]), sub(t[2], t[0])
        n = cross(u, v)
        return dot(n, n) <= 1e-12 * dot(u, u) * dot(v, v)

    if not any(map(flat, tris)):
        return tris
    middle = tuple(sum(p[i] for p in points) / len(points) for i in range(3))
    return [(middle, a, b) for a, b in zip(points, points[1:] + points[:1])]


def write(path, parts, color):
    """One node and mesh for each `(name, at, faces)`: `faces` placed relative to `at`."""
    blob, views, accessors, meshes, nodes = bytearray(), [], [], [], []

    def accessor(code, component, kind, rows, target, **bounds):
        start = len(blob)
        for row in rows:
            blob.extend(struct.pack("<" + code, *row))
        views.append({"buffer": 0, "byteOffset": start, "byteLength": len(blob) - start,
                      "target": target})
        blob.extend(b"\0" * (-len(blob) % 4))
        accessors.append({"bufferView": len(views) - 1, "componentType": component,
                          "count": len(rows), "type": kind, **bounds})
        return len(accessors) - 1

    for name, at, faces in parts:
        primitives = []
        for material, inside in enumerate((False, True)):
            points, indices = {}, []
            for face, made in faces:
                if made != inside:
                    continue
                for triangle in fan(face):
                    for p in triangle:
                        key = tuple(f32(p[i] - at[i]) for i in range(3))
                        indices.append((points.setdefault(key, len(points)),))
            if not indices:
                continue
            rows = list(points)
            position = accessor("fff", 5126, "VEC3", rows, 34962,
                                min=[min(r[i] for r in rows) for i in range(3)],
                                max=[max(r[i] for r in rows) for i in range(3)])
            wide = len(rows) > 65535
            index = accessor("I" if wide else "H", 5125 if wide else 5123, "SCALAR",
                             indices, 34963)
            primitives.append({"attributes": {"POSITION": position}, "indices": index,
                               "material": material})
        meshes.append({"name": name, "primitives": primitives})
        node = {"name": name, "mesh": len(meshes) - 1}
        if any(at):
            node["translation"] = [f32(x) for x in at]
        nodes.append(node)

    stem = parts[0][0]
    materials = [
        {"name": f"{stem}_{part}", "pbrMetallicRoughness": {
            "baseColorFactor": [f32(c * shade) for c in color] + [1.0],
            "metallicFactor": 0.0, "roughnessFactor": 0.8}}
        for part, shade in (("surface", 1.0), ("inside", 0.6))
    ]
    doc = {"asset": {"version": "2.0", "generator": "rusty tools/breaker"}, "scene": 0,
           "scenes": [{"nodes": list(range(len(nodes)))}], "nodes": nodes, "meshes": meshes,
           "materials": materials, "accessors": accessors, "bufferViews": views,
           "buffers": [{"byteLength": len(blob)}]}
    if not all(math.isfinite(c) and 0.0 <= c <= 1.0 for c in color):
        raise Refused("--color takes three numbers from 0 to 1")
    text = json.dumps(doc, separators=(",", ":"), allow_nan=False).encode()
    text += b" " * (-len(text) % 4)
    chunks = struct.pack("<I4s", len(text), b"JSON") + text
    chunks += struct.pack("<I4s", len(blob), b"BIN\0") + bytes(blob)
    Path(path).write_bytes(struct.pack("<4sII", b"glTF", 2, 12 + len(chunks)) + chunks)
