## `Texture`

**Snyder**, rusty's procedural texture graph (Substance Designer / Blender's shader
nodes, baked to PNG). Snyder is the tool's name; its API is this `Texture` namespace.

Agent-composed **procedural texture authoring** (#270): build a *recipe* — a small
DAG of curated ops — and **bake** it to a tiling `.png` a material map slot consumes.
This is the texture leg of the authoring layer and the shared spine (recipe →
op-runner → bake) the material/shader legs build on.

A recipe is authored as a Lua **table** whose shape mirrors the on-disk JSON document
one-to-one, so the same DAG describes a Lua-built recipe and one loaded from a file.
An `op` tag and an enum param (`kind`, `mode`, …) are read in any case (`"NOISE"`).
Output maps are **seamless by construction** (the procedural domain wraps, and every
periodic param is a whole count of repeats per tile — see *Tiling* below),
**resolution-independent** (`resolution` only chooses how finely the pattern is
sampled — see *Units* below) and **deterministic** — the same recipe + `seed` always
bakes a byte-identical PNG (every stochastic op draws from a seeded integer hash, never
wall-clock or unseeded RNG).

| Function | Signature | Returns |
|---|---|---|
| `Texture.Bake` | `(recipe, path, slot)` | the written `path` |
| `Texture.BakeSet` | `(recipe, prefix)` | `{ [slot] = path, … }` — one PNG per entry of the recipe's `outputs` |
| `Texture.BakeMeshMaps` | `(model, maps, prefix, [resolution = 1024 \| settings])` | `{ [map] = path, … }` — one PNG per mesh map, baked from a model's UV0 |
| `Texture.BakeSky` | `(options, path)` | the light of the sky it wrote, for `Lighting.ApplySky` (*A sky from a place and a moment*, below) |
| `Texture.ToJson` | `(recipe)` | the recipe's canonical JSON string |
| `Texture.Stats` | `(recipe, [resolution])` | `{ [node_id] = { min, max, mean, std, p1, p99 }, … }` for **every** node, each field an `{r, g, b, a}` array |
| `Texture.Preview` | `(recipe, path, [size = 128])` | `{ path, columns, order = { node ids } }` — a PNG contact sheet of every node |
| `Texture.Ops` | `()` | the op catalog: `{ {op, category, min_inputs, max_inputs, params = { {name, type, default, required, values} } }, … }`, then the project's graphs and the engine's (`op = "graph"`, with `path` and `inputs`; *Graphs* below) |

`recipe` is a table **or** its serialized JSON string (from `Texture.ToJson`, or a
saved `.json`) — both forms decode alike, with the same errors. `slot` names the target map and selects the **glTF encoding** applied on the
way out (case-insensitive, `-`/`_` ignored). An unknown slot name is an **error** that
lists the valid ones — a typo like `"basecolour"` never silently bakes linear albedo:

| `slot` | Encoding | Channel packing |
|---|---|---|
| `base_color` / `albedo` | **sRGB** | — |
| `emissive` | **sRGB** | — |
| `normal` | linear | tangent-space (use a `bump_to_normal` op) |
| `normal16` | linear, **16-bit** | as `normal`, for relief subtler than one 8-bit step |
| `roughness` | linear | — |
| `metallic` | linear | — |
| `metallic_roughness` / `orm` | linear | reads **metallic from the input's R, roughness from its G** (input B is ignored), and writes them as glTF's packed map: **metallic → B, roughness → G**, R = 0 |
| `occlusion` / `ao` | linear | — (the material reads R: an `ambient_occlusion` node's output drops straight in) |
| `specular` | linear | the input's **R written to every channel** (the material reads the level from A, as glTF's `specularTexture`) |
| `height` | linear, **16-bit** | the input's **R written to RGB**, A opaque (the material's `height_map`, read from R: white the surface, black the deepest point) |
| `detail` | linear | as wired: the packed detail map, **R albedo, G normal Y, B smoothness, A normal X**, each neutral at 0.5 ([`Material`](Material.md#detail-layer-a-second-tiling)) |
| `data` | linear, **16-bit** | — (height/masks/anything raw; the explicit way to get unencoded output) |

To a PNG, every slot bakes 8 bits per channel except `data`, `normal16` and `height`, which bake a
**16-bit** PNG (#1491, #2002): a height field used as displacement or a terrain
heightmap keeps 65536 levels instead of terracing into 256 steps, and a normal map
keeps slopes under about 0.004 that 8 bits round flat (a mirror-polished stone, a
glazed tile tilted a fraction of a degree). A `data` map is uploaded at 8 bits per
channel at most (block-compressed below that once the import cache has made its
copy, unless its `compression` is `"None"`; see `Assets.md`), so its extra precision
serves what reads the file itself (an `image` node, a terrain or displacement bake).
A `normal16` map in a material's normal slot keeps it on the GPU too: a 16-bit
`"NormalMap"` is never block-compressed and uploads as signed half floats, which keep
every step of the file up to a tilt of about 3.5° and step 0.056° at 60°, at eight
bytes a texel (twice an 8-bit map, eight times BC5; `Assets.md`, `textureType`), so bake
`normal16` for the subtle relief that needs it and `normal` for the rest.
A `height` map's parallax reads the file as uploaded, BC4 by default, which marches
without visible terracing (`Material.md`, `SetHeightMap`).

**A float bake.** A `path` ending `.hdr` (Radiance RGBE) or `.exr` (OpenEXR), in any
case, gets **linear floats**, the values the graph gives: not clamped at 1, not sRGB
encoded and not dithered, whatever the slot. The slot's channel packing still applies, and
alpha is dropped. A texel that is not a number or is negative is written 0, and one above
65504 is written 65504, as the import cleans it ([`Assets`](Assets.md), *HDR images*).
`.hdr` keeps eight bits against a texel's largest channel; `.exr` keeps 32-bit floats.
`Texture.Bake` and `BakeSky` take such a path; `BakeSet`, `BakeMeshMaps` and `Preview` write PNGs.

`orm` is only another name for the glTF metallic-roughness packing, not an
occlusion-roughness-metallic map: nothing is written to R, so bake occlusion as its
own `occlusion` output (`occlusion_map`) rather than naming an `orm` file there.

**The target folder.** `Bake`, `BakeSet` and `Preview` make the missing folders
above `path` (or above `prefix`) when they lie inside the project, so a new set can bake to
`assets/textures/<new set>/brick` at once (#1850). A target outside the project is
written only into a folder that already exists. A write that still fails names the
verb and the path: `Texture.BakeSet: cannot write <path>: <os error>`.

**A bake ships at its size.** The importer downsizes an image to its *Max Size*
(2048 by default, `Assets.SetTextureImportSettings`). Every texture bake
(`Bake`, `BakeSet`, `BakeMeshMaps`, a material's `maps`) raises or lowers a Max Size
the engine chose to fit its longer side (the next of 2048, 4096 or 8192), writing
the `.meta` before the image, and never touches one the developer chose (Assets'
`maxSizeChosen`: set by changing `maxSize` there or in the inspector): that file is
warned of once on import when it is shrunk. A `.meta` without that key, such as
the one a material slot writes, holds the engine's. A bake whose longer side is
above 8192, the largest Max Size, is refused before it writes anything, a folder included (`Texture.Bake: a 16384x16384 bake is larger than the largest Max Size,
8192, …`). Nothing is written to a `.meta` during Play. `Material.DefineAsset`'s
`maps` and `Material.Rebake` bake the same way.

The returned `path` drops straight into a material slot, e.g.
`Material.SetTexture(id, Texture.Bake(recipe, "out/albedo.png", "base_color"))`.
Baking again to a path already on screen shows the new texels on the next frame —
the renderer re-reads every file a bake writes — and a material that named the path
before the file existed picks it up once it is baked (#689).

### A whole map set from one graph — `Texture.BakeSet`

A PBR material needs albedo, normal and roughness derived from the **same** pattern
(the mortar lines must match across maps). Give the recipe an `outputs` table — slot
→ node id — and `Texture.BakeSet` evaluates the graph **once** (shared upstream nodes
run once), bakes each output with its slot's encoding to `<prefix>_<slot>.png`, and
returns canonical slot → path:

```lua ignore
local maps = Texture.BakeSet({
  resolution = 1024, seed = 7,
  nodes = { ...one brick+noise graph... },
  outputs = { base_color = "albedo", normal = "n", metallic_roughness = "mr" },
}, "out/brick")
-- maps = { base_color = "out/brick_base_color.png", normal = "out/brick_normal.png",
--          metallic_roughness = "out/brick_metallic_roughness.png" }
```

Each map is **byte-identical** to baking that node alone with `Texture.Bake`. The
`outputs` keys are slot names as in the table below (aliases accepted; the result
and the file name use the canonical name: `albedo` → `base_color`, `orm` →
`metallic_roughness`). The result's slots feed `Material.DefineAsset` map keys:

| Result key | `Material.DefineAsset` key(s) |
|---|---|
| `base_color` | `base_color_map` |
| `emissive` | `emissive_map` |
| `normal` | `normal_map` |
| `normal16` | `normal_map` (a set names `normal` or `normal16`, not both) |
| `roughness` | `roughness_map` |
| `metallic` | `metallic_map` |
| `metallic_roughness` | `metallic_map` **and** `roughness_map` (the same PNG) |
| `occlusion` | `occlusion_map` |
| `specular` | `specular_map` |
| `height` | `height_map` |
| `detail` | `detail.map` (`Material.SetDetailMap`), in a layer made if there is none |
| `data` | — (no material slot) |

To skip the hand-off, put the whole recipe in the material as `maps`
(`Material.DefineAsset(name, { maps = recipe })`, see `Material.md`): it bakes
with `BakeSet` and fills these keys for you, and `Material.Rebake` re-bakes it.

Everything is checked before a file is written: a recipe with no `outputs`, an
unknown slot, two keys naming one slot (`albedo` and `base_color`), or an unknown
node id is an error and nothing is baked. `outputs` is optional and ignored by
`Texture.Bake`, which still bakes the single `output`.

### Maps baked from a model — `Texture.BakeMeshMaps`

The ops' `curvature`, `cavity` and `ambient_occlusion` read a height field in texture
space, so they know nothing of a model's real edges. `Texture.BakeMeshMaps` is
Substance's *Bake Mesh Maps*: it bakes data about one model's surface into its
**UV0**, and a recipe reads each map with the `image` op (`encoding = "linear"`), so
edge wear follows the model's chamfers and grime its real recesses (#1849).

```lua no-run
local maps = Texture.BakeMeshMaps("assets/models/kolvik/generator.blend::Generator",
  { "curvature", "ao", "world_normal" }, "assets/textures/kolvik/generator_", 1024)
-- maps.curvature == "assets/textures/kolvik/generator_curvature.png"
Texture.Bake({ resolution = 1024, nodes = {
  { id = "edges", op = "image", path = maps.curvature, encoding = "linear" },
  { id = "wear", op = "levels", in_low = 0.55, in_high = 0.8, inputs = { "edges" } },
} }, "assets/textures/kolvik/generator_wear.png", "data")
```

- `model` is an asset reference as `Scene.Instantiate` takes it: `path::SubObject`,
  or a bare model path when the file holds one mesh (one holding several is an
  error that lists them). The mesh is baked **in its own space**, as imported:
  "world" means the model's frame before any scene transform.
- `maps` lists any of the names below (case-insensitive; a map named twice bakes
  once). Each is written to `<prefix><map>.png` as soon as it is baked, the folders
  above it made first as `Bake` makes them (a `prefix` ending in `/` names a folder
  of its own). The fourth argument is the square map's edge (1 to 8192) or a
  settings table (below). Memory grows with the texel count: at most about 1.2 GiB
  at 4096² and 4.6 GiB at 8192² (every texel covered), whatever the number of maps,
  since one map is held at a time. More rays cost time, not memory.
- Every map but `id` is a 16-bit `data` PNG; `id` is 8-bit.

The settings table follows Substance Painter's *Bake Mesh Maps* panel (#2260).
Every field is optional, and one left out bakes as a call naming none does, byte
for byte. A field the table doesn't know, or one out of its range, is an error
naming it.

| Field | Default | What it sets |
|---|---|---|
| `resolution` | `1024` | the square map's edge, 1 to 8192 |
| `size` | — | `{w, h}` instead of `resolution`, each side 1 to 8192: UV0's unit square stretches over it, as `Texture.Bake`'s `size` does, so a long thin model (a strip light) fills a wide map. Naming both is an error |
| `curvature_radius` | 2 % of the bounds diagonal | how far from a crease the `curvature` band reaches, in the model's own units (metres at import scale): `0.003` keeps a 3 mm chip on a 12 mm door edge. It is never narrower than three of its UV island's own texels: an island packed small in UV bakes wider, and the call warns once naming the radius asked for, the one those islands got and how many were raised (an island whose UVs enclose no area covers no texel and is never counted). One above the model's bounds diagonal is refused |
| `ao_distance` | the bounds diagonal | how far an `ao` ray looks for an occluder, in the model's own units (Substance's *Max Occluder Distance*): a ray that meets nothing within it counts as open, with a hard cut, no attenuation. A short one keeps only small-scale occlusion (a bolt's crease, a panel seam) and leaves out the large shade a lightmap already holds (under a vehicle, between two machines), so the map multiplies a lightmapped prop's lighting without darkening those places twice: `0.05` on a table opens the underside of its top and keeps the crease around a bolt head on it. One past the diagonal bakes as the diagonal; zero, a negative or a non-finite value is refused before the model is read. `thickness` keeps its own reach |
| `ao_rays` | `64` (Substance's *Secondary Rays*) | rays per texel for `ao`, 1 to 1024: the grain falls with the square root (256 rays, half the grain of 64), and the time grows with the count: at 1024 a fully covered 4096² map takes about half an hour on 4 cores |
| `thickness_rays` | `64` | rays per texel for `thickness`, 1 to 1024 |
| `material` | every material | a material slot's name, or a list of them: only those materials' faces write texels (Substance's bake per *texture set*), so a model whose slots each fill UV0's unit square bakes one map per slot, one call each. Every other face still occludes them, and still shapes `curvature` across a shared edge. A face with no material is never named |
| `ignore_occluders` | none | a list of material names (or one name) whose faces block no `ao` or `thickness` ray and pick no texel where triangles overlap (Substance's *Ignore* of a set among the occluders): glass, a decal sheet. They write no texel either, unless `material` names them too, which bakes their own atlas as if they were not there: a material in both lists blocks no ray of its own either, so a hollow glass bottle bakes `ao` and `thickness` flat |

```lua no-run
Texture.BakeMeshMaps("assets/models/pool_fixtures.blend::Locker_Bank",
  { "curvature", "ao" }, "assets/textures/pool/locker_",
  { resolution = 4096, curvature_radius = 0.004, ao_rays = 256 })
```

The locker doors' faces are about 1.1 mm a texel at 4096, so their floor is about
3.3 mm and they bake the 4 mm asked for; the faces packed into a small UV square
behind them bake wider, and the console says so.

| Map | What a texel holds | Off the islands |
|---|---|---|
| `curvature` | 0.5 flat; brighter towards a convex edge (1 on a right-angled one), darker towards a concave one (0), fading to flat at `curvature_radius` | 0.5 |
| `ao` | the share of `ao_rays` (64) cosine-weighted rays that meet no part of the model within `ao_distance` (the bounds' diagonal by default): 1 open, 0 enclosed | 1 |
| `world_normal` | the surface normal, `n * 0.5 + 0.5` per axis (Y up) | 0.5 |
| `position` | the surface point, normalised per axis to the model's bounds (a flat axis reads 0.5) | 0 |
| `thickness` | how far `thickness_rays` (64) rays cast into the model (around the inverted normal) travel before they leave it, averaged, over the bounds' diagonal; a ray that never leaves counts the whole diagonal: 1 thick, towards 0 thin | 1 |
| `id` | one fully saturated colour per material, hues a golden-ratio step apart (a triangle with no material red, then the model's materials in order); two runs drawn with one material share its colour | black |
| `coverage` | 1 on a texel the bake writes from a triangle, 0 elsewhere, with **no margin** (Substance's UV-island mask): every texel a triangle covers at its centre, and those an edge cuts deeper than about an eighth of a texel; one an edge only grazes is margin. A triangle narrower than that eighth (a thin bevel strip) keeps the texels it crosses, so its mask is wider than the strip itself | 0 |

A mask built from a map's changes (an edge detector on `world_normal`) also fires
along every island's margin. Multiply it by `coverage` (a `mix` with
`mode = "multiply"`) before anything reads it, so wear lands only on texels a
triangle uses; the masked node's `mean` in `Texture.Stats`, divided by
`coverage`'s own, is the mask's mean over the model's surface alone.

A name in `material` or `ignore_occluders` that the mesh's slots do not hold is an
error listing the ones it does (`has no material "Glas" (its materials: Steel,
Glass)`), and an empty list in either is refused before the model is read. A bake
left with no face inside UV0's unit square is an error too: a `material` none of
whose faces lies there, or an `ignore_occluders` that names every material. A material's render mode is not read: a `Transparent` one occludes like
any other until `ignore_occluders` names it.

```lua no-run
local island = "assets/models/kolvik/control_island.blend::Control_Island"
for _, slot in ipairs({ "Body", "Screens" }) do
  Texture.BakeMeshMaps(island, { "ao", "coverage" }, "assets/textures/kolvik/island_" .. slot .. "_",
    { resolution = 2048, ao_rays = 256, material = slot, ignore_occluders = { "Glass" } })
end
```

The settings table sets the size, the curvature band, `ao`'s reach, the ray counts and which
faces take part; the rest is Substance's defaults and no argument changes it: `thickness`
rays reach the whole bounds diagonal, and a **16-texel margin** around every UV island (a
continuous map's margin averages its border, the ID map's copies it, so no margin
holds a colour between two materials; `coverage` has none, and is the one map
that tells an island's texels from its margin). Rays are drawn around the interpolated
normal, and one that would leave under the triangle's own face is dropped, so on a
smooth low-poly mesh no ray starts under the face it leaves; a texel whose every
ray is dropped (few rays, a normal leaning far off its face) reads the map's
neutral 1, open and thick. A face wound
against its normals (an `.obj` face listed clockwise from its `vn`) draws them
around its face normal instead. A `curvature` crease lights a band reaching
`curvature_radius` (2% of the bounds diagonal by default; a radius past the
diagonal is refused, since the band would cover the whole model), never narrower
than 3 of its UV island's own texels (an island is the faces joined by corners
that share both position and UV; a texel measured by its world area, so a
stretched non-square map counts its real texels): each edge two faces
share is a crease of strength `angle / 90°` (capped at 1), corners welded by
position first so a UV or normal seam never breaks one. A texel sums the convex
creases within the band (each fading to nothing at its edge), and apart the
concave ones, each sum held to 1: so a right angle reads alike as one sharp edge,
a chamfer or a rounded bevel of many small creases, while the bevel is narrow
beside the band (a bevel wider than the band reads as the gentle curve it is).
A boundary edge is no
crease, nor is the outline of a double-sided face (two faces with opposite
normals), and a texel reads only the creases of **its own connected surface**: a
floor beside a separate crate, or a hull under a floating panel, gets no band
from the other's edges. The band is a straight-line distance in 3D, not along
the surface: inside one connected mesh a crease still reaches faces across a
gap narrower than the band (between two fins, inside a slot, across a corridor
of a level-sized mesh), so model such parts as separate surfaces or keep the gap
wider than the band.

Only the part of UV0 inside the 0..1 square is baked. **Where triangles overlap
in UV0** (a panel screwed onto a wall sharing the wall's texels, the two halves of
a mirrored model), a texel takes the **more open** of the triangles covering it,
the one a viewer sees, decided per pair of triangles: each one's ambient occlusion
is traced on every texel the two share, as the `ao` map traces it (`ao_rays`
rays) but always to the whole bounds diagonal, so `ao_distance` changes the `ao`
map and never which triangle a texel takes, and the pair's means compared. A triangle takes the texels it shares with
the first one there in index order only when its mean is more open by more than
`1 / √ao_rays` (the noise of one texel's estimate), so a region two triangles
share bakes one of them throughout, not a speckle of both; a tie, as between
two mirrored halves or the faces of a closed box (all of them face out and read
open), goes to the lower index as imported, which is not always the file's face
order: a mesh of 4096 triangles or more is reordered into clusters at import.
Every map of the bake takes that same triangle, so `world_normal`, `position`,
`id`, `curvature` and `thickness` agree with `ao` texel for texel, and the pick is
the same whether or not `ao` is asked (a bake without it still traces the shared
texels, and only those). Two limits: rays start `1e-4` of the model's bounds
diagonal off the surface, so a face closer than that in front of another (0.2 mm
on a 2 m prop, 2 cm on a 200 m level mesh) is not seen to hide it, and both read
open; and the rule holds for faces at least a texel wide, since a strip thinner
than a texel only reaches texels another face already took. Each texel `n` faces
cover costs `n` traces, so a mesh tiling UV0 many times over (a level's floor)
bakes slowly, and the call warns when the faces average more than 8 a shared
texel. Triangles that only meet along an edge do not overlap. To force a face onto
a texel, keep it from overlapping anything in UV0. A model without UV0 (its texture UVs
enclose no area), without triangles, or with a non-finite position is an error
naming the verb and the model, never a black map. The bake is deterministic: the
same model and arguments write the same bytes, however many threads ran it.

### The recipe shape

```lua
{
  resolution = 1024,        -- power-of-two canvas; sane default 1024
  -- size = {2048, 512},    -- a non-square canvas in place of resolution (see *Non-square bakes*)
  seed = 42,                -- folded into every stochastic op (default 0)
  output = "n1",            -- output node id (optional; defaults to the last node)
  -- outputs = { base_color = "n1", … },  -- slot → node id, for Texture.BakeSet
  nodes = {
    { id = "n0", op = "noise", kind = "fbm", scale = 8.0, octaves = 4 },
    { id = "n1", op = "color_ramp", inputs = {"n0"},
      stops = { { pos = 0.0, color = {0.1,0.05,0.0,1} },
                { pos = 1.0, color = {0.6,0.4,0.2,1} } } },
  },
}
```

Each node has a stable `id`, an `op` tag, the op's params as sibling fields, and an
`inputs` array of upstream node ids (in order; omit it on a generator). A node's
`inputs` must hold as many ids as its op accepts (`Texture.Ops()`' `min_inputs` to
`max_inputs`): a short or surplus list is refused before anything bakes, naming the
node — `node "mr" (mix): takes 2 to 3 inputs, but 1 given` — so a dangling wire
never bakes a silently black or flat map. Every error about one node starts the
same way, with its id and op: `node "n" (noise): unknown key "scael"; …`,
`node "inv" (invert): references unknown input "ghost"`. **Unknown keys are errors**
everywhere in a recipe — on the recipe itself, on a node, on a ramp stop: `{ op =
"noise", scael = 8 }` is refused with a message naming `scael` and the params `noise`
takes, rather than baking with the default scale. The runner evaluates the DAG
in dependency order in linear `[f32]` RGBA, then the bake encodes/packs per `slot`.
It runs only the nodes the requested outputs need, frees each image after its last
reader, and holds a grayscale image waiting for its readers as one channel, a
quarter of its RGBA size; none of that changes a baked byte.
A node `id` holds no `/` or `.`: those name a graph's inner nodes and outputs. A
recipe may also declare `params` and `inputs`, which make it a graph another recipe
instances as one node (*Graphs* below).

### Checking a recipe — `Texture.Stats` and `Texture.Preview`

You never see a recipe's intermediate maps, so **read them before you tune them**.
Both verbs evaluate the whole recipe once, every node (not only the ones the output
reads), and take each node's numbers or thumbnail as it finishes, so they cost one
bake and hold no more images than a bake does.

`Texture.Stats(recipe, [resolution])` returns, per node id, the per-channel `min`,
`max`, `mean`, `std` (population) and the exact 1st/99th percentiles `p1`/`p99`
(nearest rank: all but the outer 2% of pixels lie between them). Each is an
`{r, g, b, a}` array of linear values, as the runner works in them, before any
slot's encoding. `resolution` overrides the recipe's for speed: params are in tile
units (*Units*, below), so the numbers barely move between 128² and 2048². On a
`size` recipe it sets the longer side and keeps the aspect, as `Material.Rebake`
does (*Non-square bakes*, below).

**Read `Stats` before setting `color_ramp` stops or `map_range` bounds.** A noise
does not span 0–1: fBM is normalised by its total amplitude, so it clusters around
0.5, and the more octaves the tighter (at `lacunarity` 2, `gain` 0.5):

| `octaves` | `p1` – `p99` | `std` |
|---|---|---|
| 1 | 0.27 – 0.72 | 0.106 |
| 4 | 0.35 – 0.64 | 0.065 |
| 8 | 0.36 – 0.64 | 0.062 |

A ramp with stops at 0 and 1 over a 4-octave fBM lands nearly every pixel near its
middle colour: a flat, washed-out map. Put the stops at the input's `p1` and `p99`,
or stretch it first with `map_range { from_min = p1, from_max = p99, to_min = 0,
to_max = 1 }`.

```lua
local s = Texture.Stats({ resolution = 1024, nodes = {
  { id = "n", op = "noise", kind = "fbm", scale = 8, octaves = 4 } } }, 256)
print(s.n.p1[1], s.n.p99[1])  -- red channel: about 0.35, 0.64
```

`Texture.Preview(recipe, path, [size = 128])` writes one PNG at `path`: every node's
image shrunk to a tile whose longer side is `size`, in the recipe's aspect (a box
filter in linear), in the recipe's node order,
left to right then top to bottom, in a near-square grid of `columns` columns (unused
cells of the last row are black). No text is drawn: tile `k` (from 1) is
`order[k]`, so open the PNG and match tiles to ids. Every tile is **sRGB-encoded**,
data included, the way Blender's node previews show everything through the view
transform: a 0.5 mask shows as 188, not 128. Alpha is not shown.
`size` defaults to 128, or the recipe's longer side when that is smaller; a `size`
above that side is an error, since a tile larger than the image adds nothing.
Both verbs refuse a recipe whose `output` or `outputs` names a missing node, as the
bakes do. `Preview` makes the missing folders above `path` as `Bake` does (*The
target folder*).

```lua no-run
local p = Texture.Preview(recipe, "out/preview.png", 96)
-- p = { path = "out/preview.png", columns = 3, order = { "h", "paint", … } }
```

### The op-set (curated "Blender-lite")

The subset of Blender's texture nodes a PBR material needs; `op` is the tag string in
each node, and `category` sorts the ops into Blender's node menus.

**Ask the engine, not this page.** `Texture.Ops()` returns the live catalog — the
list below is a summary of it. Each entry has the `op` tag, its `category`
(`generator` | `color` | `vector` | `math` | `filter`), how many inputs it accepts
(`min_inputs` to `max_inputs`; a node outside that range is an error), and its
`params`. Each param has a
`name`, a `type` (`number` | `integer` | `bool` | `color` | `vec2` |
`enum` | `stops` | `path`, a project-relative file path or an `engine/…` one |
`text`, a string: an `expression` formula, a `path`'s `d`, a `text`'s lettering),
`required`, a `default` when it has one (absent when required),
`socket` (whether it takes a link to another node, *Linked params* below), and for an
`enum` the accepted `values`. Units and rounding are the ones *Tiling*
and *Units* below describe. A unit test holds the catalog to the recipe parser, so
it can't name an op or param the parser doesn't take, or a default it doesn't apply.

**Colours.** A `color` param (and a ramp stop's `color`) takes either a **linear**
RGBA array, `{0.5, 0.5, 0.5, 1}`, or an **sRGB** hex string, `"#808080"` /
`"#808080ff"`, decoded to linear when the recipe is parsed (alpha stays linear), like
Blender's hex field. They are not the same colour: the array `{0.5, 0.5, 0.5, 1}` bakes
to 188/255, a light grey, while `"#808080"` is linear ≈ 0.216 and bakes back to 128 —
so a colour picked from a reference goes in as hex. `Texture.ToJson` writes every colour
as its linear array. A malformed hex is an error naming the param.

**Seeds.** Every stochastic op (each one listed below with `seed=0`) takes an
optional integer `seed` (default 0), folded into the recipe `seed`. Two nodes
that differ only in `seed` give independent patterns — the warp's X and Y noises, dirt
and chips at the same scale — and 0 keeps the recipe seed, so a recipe without node
seeds bakes as it always did.

```lua
for _, o in ipairs(Texture.Ops()) do
  if o.op == "brick" then
    for _, p in ipairs(o.params) do print(p.name, p.type, p.default) end
  end
end  -- rows number nil / cols number nil / mortar number 0.05
```

One bullet per op, in alphabetical order; each names its `category` and the inputs it
takes (none for a generator).

A few notes hold for a whole family. The colour ops are pixel to pixel. Noise uses
only part of the range (a 4-octave fBM spans about 0.35–0.64), so a ramp fed straight
from it shows only its middle; `auto_levels` before the `color_ramp` uses the whole
ramp, whatever the input's spread. The filters wrap, so a tiling input gives a tiling
result (but for `flood_gradient` on a band that loops the tile, below); `ambient_occlusion`, `cavity` and `curvature` read the input's red as height (for a model's real edges and cavities, bake its mesh maps: `Texture.BakeMeshMaps`),
and `flood_fill` reads it as a mask, its readers the islands it found.

<!-- sorted: one bullet per op, so two branches adding ops land on different lines -->
- `ambient_occlusion {radius, depth=0.1, quality=8}` (*filter*, 1 input): height →
  occlusion by horizon search, like Substance's *Ambient Occlusion (HBAO)*: from each
  pixel it walks `quality` directions (1–64), 16 samples each out to `radius` tiles,
  and darkens by the sky the steepest rise hides; `depth` is how tall white stands, in
  tiles. Unlike `cavity`, it darkens the foot of a tall shape and the floor of a wide
  groove. Multiply it into albedo or bake it as the occlusion map. Its cost is
  `pixels × quality × 16` samples, whatever the radius: at 2048² and quality 8, about
  15 s of one core, split across cores by rows; iterate at a low `resolution`.
- `anisotropic_noise {scale, anisotropy=8, angle=0, seed=0}` (*generator*): value
  noise stretched into fibres, like Substance's *Anisotropic Noise* (Blender's *Gabor
  Texture* look): about `scale` fibres across the tile, each `anisotropy` (at least
  1) times longer than wide, running at `angle` turns (0 along `u`, 0.25 down `v`).
  Brushed metal, wood grain, fabric, scratches, at any angle, without stretching a
  noise through `mapping`. To tile, the angle **snaps** to the nearest direction of
  whole steps `(a, b)` (both at most 8) no longer than `scale / anisotropy` (a longer
  step would cut the fibres shorter than asked; the axes and diagonals always fit):
  within 3.6° of `angle` once `scale / anisotropy` is 8.1 or more, 5.7° at 6, 9.2° at
  3.2, and 22.5° (axes and diagonals only) under 2.3. Raise `scale` for a truer
  angle. On an axis (angle 0 or 0.25 snapped) a fibre is at most half a tile long,
  whatever `anisotropy` asks: one lattice cell along the whole tile would repeat
  itself into ruler-straight stripes. Cost: about 0.2 s of one core at 2048², under a one-octave `noise`.
- `auto_levels` (*color*, 1 input): stretches RGB so the input's minimum maps to 0 and
  its maximum to 1 — one range across R, G and B, so a colour keeps its hue, like
  Substance's Auto Levels; alpha untouched, a flat input unchanged.
- `blur {radius, kind="gaussian"|"box"}` (*filter*, 1 input): separable; wraps, so it
  stays tiling; `gaussian`, the default, is a round falloff with `σ = radius / 3`:
  three box passes per axis matched to that variance, each `O(n)` whatever the
  radius, so it costs about three boxes and its kernel stops a little short of
  `radius` (about 10 px for 12); under about 2.5 px it is one exact 3-tap pass, so
  even a 1-pixel blur softens; `box` is one flat window, a third of the cost, and
  leaves square artefacts on soft masks and normals.
- `brick {rows, cols, mortar=0.05, output="mask"|"random"|"bevel", seed=0}`
  (*generator*): `mortar` is the gap as a fraction of one brick, reading 0 in every
  output; `mask` is 1 on brick faces, `random` a seeded value per brick — feed a
  `color_ramp` for per-brick colour or roughness variation — and `bevel` a ramp from
  0 at the mortar to 1 on the brick's centre line, a rounded-brick height for
  `bump_to_normal`.
- `bright_contrast {bright, contrast}` (*color*, 1 input): contrast pivots at linear
  0.5, like Blender's node: right for data maps, but that is a light grey on screen,
  so for a colour map use hex ramp stops or `auto_levels` → `color_ramp`.
- `bump_to_normal {strength}` (*vector*, 1 input): height → tangent-space normal, green
  up the image (glTF's and Unity's convention).
- `cavity {radius}` (*filter*, 1 input): height → `1 − max(blur(h) − h, 0)` with a
  Gaussian blur: white on flat and raised ground, dark in crevices — multiply into
  albedo for baked occlusion, `invert` it for a dirt mask.
- `checker {tiles, color_a, color_b}` (*generator*).
- `clamp {min, max}` (*math*, 1 input).
- `color_ramp {stops, interpolation="linear"|"constant"|"ease"|"cardinal"|"b_spline"}`
  (*color*, 1 input): as Blender's ColorRamp: `constant` holds each stop's colour from
  its position up to the next stop — hard bands for toon, stylized and posterized
  looks — and `ease` is a smoothstep between stops, soft into and out of each colour
  (flat at every stop). `cardinal` is a curve **through** chosen points, as Blender's
  ColorRamp draws it: with grayscale stops, a bevel's cross-section, a tone S-curve, a
  roughness response; it can overshoot between stops. `b_spline` is smoother and
  stays **within** the stops' range, passing near them rather than through. Both
  weigh the four stops around a pixel and clamp to `[0, 1]`. They are not a Float
  Curve's (or Substance's Curve's) points copied over, which differ twice: the
  spline is uniform in its stops, so it is smooth across a stop only when the gaps
  either side are equal (at uneven ones the slope jumps by their ratio: space the
  stops evenly), and past the end stops it runs on toward copies of them at 0 and 1
  rather than holding flat (put stops at 0 and 1 to pin the ends). Each pixel finds
  its stops by binary search, so a lookup ramp of thousands of stops stays cheap.
- `combine_rgb` (*vector*, 1 to 4 inputs): grayscale inputs → R, G, B and alpha (each
  input's red); a colour channel without an input reads 0, alpha without one reads 1.
- `constant {color}` (*generator*).
- `coordinates` (*generator*): each pixel centre's position in the tile, `u` in red
  and `v` in green (blue 0, alpha 1), Blender's *Texture Coordinate*. Shape it with
  `math` (`sin`, `cos`, `atan2`, `divide`, …) and feed it to `sample_at` to remap a
  map by any per-pixel function: a perspective ground, a polar unwrap. It is a ramp,
  so it does not tile on its own.
- `curvature {radius, strength=1}` (*filter*, 1 input): height → `0.5 + strength × (h
  − mean of h on a ring radius away)`: above mid-grey on convex edges — edge wear —
  below in concave grooves — grime; `map_range` it into a hard mask.
- `directional_blur {length, angle=0}` (*filter*, 1 input): a motion blur, like
  Substance's *Directional Blur*: each pixel averages the input along a line `length`
  tiles long, centred on it and turned `angle` turns from the horizontal (0 smears
  left–right, 0.25 up–down, 0.125 along the diagonal). It wraps, so it tiles at **any**
  angle, which `mapping` cannot: brushed metal, rain streaks, scratches in several
  directions (one `directional_blur` of a `ridged` noise per direction). The samples
  are about a pixel apart, so a sub-pixel `length` still softens; `length` caps at one
  tile, and 0 passes the input through. It reads one bilinear sample per pixel of
  streak up to 64, and about `2√(length × longer side)` past that (two passes): 90
  for a one-tile streak at 2048², more above it. An estimate, not a measurement:
  roughly 10 s of one core for that streak at 2048², split across cores by rows.
- `directional_warp {strength, angle=0}` (*vector*, 2 inputs): pushes input 1 along
  `angle` (turns: 0 right, 0.25 down) by `strength × red` of input 2, in tiles, like
  Substance's *Directional Warp*: black moves nothing, white the full `strength`, and
  a negative strength pushes the other way (capped at ±16 tiles). The one-direction,
  grayscale counterpart of `warp`; wraps, so it tiles at any angle. Two reads a pixel.
- `distance {radius}` (*filter*, 1 input): mask → bevel. The input's red above 0.5 is
  inside, and each inside pixel reads its distance to the mask's edge divided by
  `radius`, clamped to 1; outside reads 0. It rounds **any** mask — a Voronoi cell, a
  thresholded noise, a stamp — the way `shape`'s `softness` and brick's `bevel` round
  their own; feed it to `bump_to_normal`. Straight, it is a chamfer; through `math`
  `func = "sqrt"` (a curve steepest at the rim and flat on top) it is the one-node
  rounded, convex edge; for a chosen profile, a `cardinal` `color_ramp` through a few
  evenly spaced points of the cross-section (uneven spacing creases at a stop). Avoid an `ease` `color_ramp` here: it is flat at the
  rim too, so the edge reads as a pillow.
- `edge_detect {width, roundness=0}` (*filter*, 1 input): mask → its outline, like
  Substance's *Edge Detect*: red above 0.5 is inside (as `distance`), and a line
  `width` tiles wide straddles every edge. `roundness` 0 is a flat-topped line, 1 a
  round bead that bevels through `bump_to_normal`: grout from tiles, panel seams,
  crack rims. A pixel the line only partly covers reads the share it covers, so a
  line thinner than a pixel at a low `resolution` fades rather than vanishing, and
  the map's mean holds across resolutions. A mask with no edge reads black.
- `expression {expr="0", r="", g="", b="", a_out="", k1=0, k2=0, k3=0, k4=0}` (*math*,
  0 to 4 inputs, exactly the ones its formulas name): each pixel from a formula,
  Substance's *Pixel Processor*: `{ op = "expression", expr = "0.5 + 0.5 * sin(tau *
  (8 * u + 0.3 * a))", inputs = {"warp"} }`. `expr` writes R, G and B (grayscale,
  alpha 1); `r`, `g` and `b` each replace it on their channel (a channel left blank
  reads `expr`, 0 by default), and `a_out` writes alpha (1 when blank). A formula
  reads `u` and `v` (the pixel centre, what `coordinates` writes), `pi`, `tau`, the
  inputs `a`, `b`, `c`, `d` in wiring order (a bare name is red; `a.r`, `a.g`, `a.b`,
  `a.a` pick a channel) and `k1`–`k4`, numbers a link or a graph param can drive. It
  has `+ - * /`, `^` (power, binding right and tighter than unary minus: `-a ^ 2` is
  `-(a ^ 2)`), parentheses, the comparisons `< <= > >= == !=` (1 or 0), and `min max
  abs floor ceil round fract mod sqrt pow exp log sin cos tan atan2 clamp mix step
  smoothstep sign` (radians, as `math`; `mod` and `step`/`smoothstep` as GLSL's). The
  functions `math` also has are `math`'s, edges included, so a formula bakes the bytes
  of its `math` chain: `x / 0` is 0, `sqrt` of a negative is 0, and `^` reads a
  negative base as 0 and raises that (`(-2) ^ 0` is 1, `(a - 0.5) ^ -1` is `inf`
  wherever `a <= 0.5`); `log` of x ≤ 0 and `mod` by 0 are 0. `exp` of a large value,
  `tan` near a pole and a negative power of 0 give `inf`, which the bake keeps: a PNG
  clamps it to white (black for `-inf`), and an op reading it may make NaN of it
  (`inf - inf`), which a PNG writes as 0. A zero's sign comes out the same on every
  platform (`min`, `max`, `clamp` and the rest compare it explicitly). The formulas
  compile when the recipe is parsed: a typo, an input named but not wired, a wired one
  never named (each refused by its letter), `c` named without `b`, or `expr` written
  beside all of `r`, `g` and `b` is refused naming the node, the field, the column and
  the fix. A formula can be a graph's `text` param (`expr = { param = "f" }`): it
  compiles when the instance passes it. A formula is at most 4096 characters and nests
  at most 64 deep. A formula of `u` and `v` tiles only when it is periodic in them
  (`sin(tau * 3 * u)` does, `u` does not), as `coordinates` says of itself. No
  sampling inside a formula: compute the coordinates here and feed them to
  `sample_at`, which filters by the footprint.
- `flood_bbox {output="size"|"center_x"|"center_y"}` (*filter*, 1 input:
  `flood_fill`'s): one flat grey per island from its bounding box, like Substance's
  *Flood Fill to BBox Size / Position*: `size` is the box's longer side in tiles,
  `center_x` / `center_y` where its centre sits, in `[0, 1)`; 0 off the islands. To
  select, scale or offset per piece. A box across the tile's edge is one box, its
  centre wrapped into the tile; on an axis an island loops round (a band across the
  tile) its size is 1 and its centre 0.5.
- `flood_fill {threshold=0.5}` (*filter*, 1 input): mask → its islands, like
  Substance's *Flood Fill*: the pixels whose red is above `threshold` (NaN is off),
  joined through their 8 neighbours and wrapping both axes, so a stone across the
  tile's edge or corner is one island (a checkerboard is one island too: its squares
  touch at the corners). Its output is what the `flood_*` readers take: alpha 1 on an
  island and 0 off it, which they relabel, so it survives any op that keeps alpha;
  RGB is a colour per island that only the preview reads (`Texture.Preview` shows
  each island tinted, the gaps black). A reader fed any other image reads its alpha
  the same way, so an opaque image is one island, the whole tile. Each `flood_*`
  node labels in one serial pass, about half a second of one core at 2048².
- `flood_gradient {angle=0, angle_jitter=0, seed=0}` (*filter*, 1 input:
  `flood_fill`'s): a 0→1 ramp across each island's bounding box, like Substance's
  *Flood Fill to Gradient*: along `angle` (turns; 0 runs left to right, 0.25 top to
  bottom), turned per island by up to ±`angle_jitter` turns; 0 off the islands.
  Tilted stones, slanted planks; a box across the tile's edge ramps as one. Each
  island's tilt is drawn like `flood_random`'s grey, so with `angle_jitter` above 0 a
  rolled mask or another resolution reshuffles the tilts; at 0 the ramps move with
  the mask. An island that loops round the tile on an axis (a band across it) ramps
  from the tile's edge and jumps back at the wrap: a ramp along a loop cannot tile.
- `flood_random {seed=0}` (*filter*, 1 input: `flood_fill`'s): one flat random grey
  per island, uniform in `[0, 1)`, 0 off the islands, like Substance's *Flood Fill to
  Random Grayscale*: per-stone colour (through a `color_ramp`), height or roughness.
  An island's grey comes from the seed and its identity: the cell of a 1/128-tile
  grid its centroid sits in, and its rank, in scan order, among the islands sharing
  that cell (densely packed specks, a ring and the stone at its centre, bands that
  loop the tile both ways), never from its number among all the islands. So every
  island draws its own grey, and adding an island in another cell leaves the others'
  greys alone. Moving the mask moves the centroids, so it reshuffles the greys, as in
  Substance. Across resolutions most islands keep their grey (about 80% of Voronoi
  stones from 128² to 1024²): one whose centroid sits near a grid line can land in
  the next cell and draw another.
- `gamma {gamma}` (*color*, 1 input).
- `gradient {kind="linear"|"linear_tiling"|"radial"}` (*generator*).
- `highpass {radius}` (*filter*, 1 input): `c − blur(c) + 0.5` per channel with a
  Gaussian of `radius` (a tile fraction, as `blur`): the detail smaller than the radius
  kept around mid-grey, the large shapes flattened, like Substance's *Highpass*. Lifts a
  detail layer off a photo or a busy noise before a normal map or roughness.
- `histogram_scan {position, contrast=0}` (*color*, 1 input): a threshold per channel,
  like Substance's *Histogram Scan*: `position` slides it from all black (0) to all
  white (1), `contrast` sets its edge from the input's own gradient (0) to a hard step
  (1); `position = 0.5` with `contrast = 0` passes the input through. It scans the
  **absolute** `[0, 1]` scale, not the input's own range (values outside it clamp
  first), so put `auto_levels` in front of a noise: a 4-octave fBM spans about
  0.35–0.64 and, straight in, bakes all black at `position = 0.25`, `contrast = 1`.
  `auto_levels` → `histogram_scan` turns a noise into a mask of a chosen coverage.
- `hue_sat_value {hue, sat, value}` (*color*, 1 input).
- `image {path, encoding="srgb"|"linear"}` (*generator*): an image file, see *Image
  files* below.
- `invert` (*color*, 1 input).
- `levels {in_low=0, in_high=1, gamma=1, out_low=0, out_high=1}` (*color*, 1 input):
  per channel, `[in_low, in_high]` → `[0, 1]` (clamped), raised to `1 / gamma`, then
  onto `[out_low, out_high]`, like Substance's *Levels*: `gamma` above 1 lifts the
  midtones and below 1 sinks them without moving the ends.
- `map_range {from_min, from_max, to_min, to_max}` (*math*, 1 input): remaps RGB
  linearly from `[from_min, from_max]` onto `[to_min, to_max]`; alpha is left as it
  is. **Unclamped**, unlike Blender's *Map Range*, whose Clamp is on by default: a
  value outside the source range lands past the target range, and stays there until
  a later op or the bake's own encoding clamps it. Equal `from_min` and `from_max`
  give `to_min` everywhere.
- `mapping {scale=[1,1], rotation=0, translation=[0,0], tiling=true}` (*vector*, 1
  input): bilinear, wrapped resample; `rotation` in turns; each transform left out is
  the identity, so `mapping {rotation = 0.25}` only turns. Each output point reads the
  input at that point turned about the centre (0.5, 0.5), scaled about it, then offset
  by `translation` (in tiles): a positive `rotation` turns the content
  counter-clockwise as the image is shown (v down), and a positive `translation` moves
  it towards −U / −V (left / up). With `tiling` the rotation
  snaps to a quarter turn (*Tiling*), so a stretched noise only ever lines up with the
  axes: `rotation = 0.125` on a `scale = {1, 12}` stretch gives vertical lines, not
  diagonal ones. For streaks at any angle, `directional_blur` a noise (or
  `directional_warp` it).
- `math {func, value=0.5}` (*math*, 1 or 2 inputs) with `func` ∈
  `add/subtract/multiply/divide/power/min/max/abs/fract/sqrt/sin/cos/atan2`: the
  right-hand side is `value`, or with a second input wired, that input's matching
  channel per pixel (`value` is then ignored, Blender's Math with both sockets
  linked). `abs`, `fract`, `sqrt`, `sin` and `cos` have no right-hand side, so they
  take exactly 1 input. The trig funcs work in **radians**, as Blender's: `sin` of a
  `coordinates` channel times `2π` is one cycle per tile, and `atan2` is the angle of
  the point (right-hand side, channel), `-π` to `π`.
- `mix {mode, factor=1}` (*color*, 2 or 3 inputs) with `mode` ∈
  `mix/add/multiply/screen/overlay/subtract/difference/lighten/darken/divide`: inputs
  `{a, b, mask}`; the result is `a` blended toward `mode(a, b)` by `factor`, and an
  optional third input `mask` makes that per pixel (`factor × mask.red`; black keeps
  `a`, white takes the full blend). `lighten` is the per-channel max and `darken` the
  min — the way to combine height fields (rivets over a panel, stones over mortar),
  where `add` overshoots; `divide` is `a / b`, and a channel of `b` at (near) 0 leaves
  `a`.
- `noise {kind="perlin"|"fbm"|"ridged"|"turbulence", scale, aspect={1,1}, octaves=1,
  lacunarity=2, gain=0.5, distortion=0, seed=0}` (*generator*): `aspect` multiplies
  `scale` across and down, each rounded on its own (*Non-square bakes*); `ridged` is `1 − |n|` squared — rock
  veins, scratches; `turbulence` is `|n|` — smoke, grime; the fBM family stacks
  `octaves`, each `lacunarity`× the frequency and `gain`× the amplitude of the last;
  `perlin` is one octave. `distortion` is Blender's Noise Texture *Distortion*: a
  domain warp built in, pushing each point by up to about that many lattice cells
  along two more tiling noises before reading it (swirled smoke, marbled stone)
  without a `warp` chain; it still tiles, and costs about 0.5 s of one core at
  2048² over the noise itself. Capped at ±1000; a NaN reads 0.
- `normal_blend {strength=1}` (*vector*, 2 inputs: base, detail): two normal maps, as
  `bump_to_normal` writes them, combined by Reoriented Normal Mapping: the base is
  turned by the detail's tilt, so scratches over a panel follow the panel's bevel.
  `strength` scales the detail's tilt, 0 leaving the base; a flat normal on either
  side returns the other. The result stays above the surface: every output texel
  whose z would be under 0.125 (blue byte 143) is lifted to that, still leaning the
  same way, so a BC5 `NormalMap` import, which rebuilds z from x and y, draws the
  normal the PNG holds. That holds whatever the detail or `strength`: a base texel
  already under 0.125 (a steep `bump_to_normal`, an imported map) is lifted too,
  even with a flat detail or `strength` 0. A texel at or above 0.125 is RNM's own.
  Never `mix` normal maps: adding or averaging their RGB flattens them.
- `path {d, fill_rule="nonzero"|"evenodd", stroke=0}` (*generator*): an outline from
  SVG path data, a mask: 1 inside, 0 outside, each edge pixel the exact share of its
  area the outline covers. `d` takes `M L H V C S Q T A Z`, absolute and relative,
  in tiles with `v` down (as `coordinates` runs: `"M .2 .5 L .6 .2 L .6 .8 Z"` is an
  arrowhead pointing left); an open subpath fills as if closed. `fill_rule` is SVG's:
  `evenodd` cuts a hole wherever one contour sits inside another, `nonzero` only
  where the inner one runs the other way. `stroke > 0` draws the outline that many
  tiles wide instead (round joins and caps, at most 1): each pixel reads its
  distance to the outline, so the stroke's edge is anti-aliased alike along lines,
  curves, joins and caps at any resolution (on a non-square bake the width is
  measured along a pixel of the sides' geometric mean); a dense stroke costs under
  a second of one core at 4096². One stamp, as `shape`: feed it
  to `tile` or `scatter`, turn it with `mapping`, bevel it with `distance` →
  `bump_to_normal`. `d` is parsed with the recipe, so a malformed one is refused
  before anything bakes, naming the node and the byte; it may be at most 64 KiB,
  flatten to at most 2¹⁸ points, and reach no point past ±4 tiles. Whole SVG files
  (groups, transforms, styles, dashes) are not read.
- `rgb_to_bw` (*math*, 1 input).
- `sample_at` (*vector*, 2 or 3 inputs): input A read at the domain point the other
  inputs name, in tile units and wrapped: with two inputs B's red is `u` and its
  green `v` (what `coordinates` writes), with three B's red is `u` and C's red is
  `v`. Each pixel is filtered by its footprint (how far the coordinates move to its
  neighbours) through a mip chain of A, trilinear, so a remap that shrinks A reads
  its average instead of aliasing. A jump in the coordinates (a `fract` wrap) is not
  taken as a footprint, so it stays sharp. `sample_at` of `coordinates` is A
  unchanged.
- `scatter {amount=32, scale=0.2, scale_jitter=0, rotation=0, rotation_jitter=0,
  value_jitter=0, spacing=0, density=1, output="stamp"|"random"|"index",
  blend="max"|"add"|"over", seed=0}` (*vector*, 1–8 inputs, each a stamp): free
  placement off any grid, Substance Designer's *Shape Splatter*: gravel, aggregate,
  pebbles on sand, leaves, debris, clumped here and bare there. Places `amount`
  stamps (a whole count, 0–65 536) at seeded points over the tile, each one of the
  inputs picked by hash (three pebble shapes in one pass), `scale` tiles across
  times `1 ± scale_jitter/2` (scale up to 1, jitter 0–1), turned `rotation` turns
  plus up to ±`rotation_jitter`/2 (0–1). Each input is read as **one stamp**, as
  `tile` reads its one. `density` (0–1) is the chance a stamp is drawn: link a mask
  to clump or clear. `density`, `scale` and `rotation` are read once per stamp at
  its centre, wrapped. `spacing` (0–1): at 0 the points are purely random (clumps
  and overlaps); toward 1 each stamp keeps away from the earlier ones, its centre at
  least `spacing ×` the smaller of `scale` (its largest, if linked) and
  `√(0.5 / amount)` from theirs, the first of 32 seeded candidates that is; a stamp
  with no such candidate is left out. `output`, `value_jitter` and `blend` mean what
  they do on `tile`, `"index"` being `(i + 1) / amount` and `over` laying the stamps
  in index order. Stamp `i`'s place and draws come from the seed and `i` alone, each
  from its own hash stream, so raising `amount` adds stamps and moves none (but
  under `"index"`, and under `spacing` once `√(0.5 / amount)` is the smaller), and
  adding a param reshuffles nothing. A NaN number reads its default, an
  out-of-range one is clamped; a stamp whose `density` or `scale` reads NaN, or
  whose scale is 0 or less, is not drawn. Tiles at any resolution. Cost follows how many
  stamps can cover a texel, not the largest stamp: each is filed in buckets of its
  own size. Measured in the dev container (release build, one core, 2048²): about
  0.35 s at the defaults, 1.6 s for 2000 turned pebbles 0.03 across, 4.4 s for
  65 536 stamps 0.01 across, 1.7 s for 500 stamps 0.1 across under `over`, and
  8.5 s for 65 536 stamps 0.01 across with `scale` linked to a map that makes a few
  dozen of them up to a tile wide (the worst measured: those few cover every texel).
- `separate_rgb {channel=0..3}` (*vector*, 1 input).
- `shape {kind="circle"|"rect"|"rounded_rect"|"line"|"polygon"|"star", size=[w,h],
  roundness=0.25, softness=0, sides=6, points=5, inner_radius=0.5,
  profile="flat"|"cone"|"paraboloid"|"hemisphere"}` (*generator*): one shape centred
  in the tile, 1 inside and 0 outside: `circle` is the ellipse filling `size`, `line`
  a horizontal stroke `w` long and `h` thick with round caps — turn it with `mapping
  {rotation = 0.25}`; `polygon` is a regular polygon of `sides` (3–64) and `star` one
  of `points` (3–64) with its inner vertices at `inner_radius` (0–1) of the outer,
  both inscribed in the ellipse of `size` with a vertex straight up (hex bolts,
  rivets, stars); `roundness` 0–1 rounds a `rounded_rect`'s corners; `softness > 0`
  ramps the edge from 0 to 1 that far inside, a bevel profile for `bump_to_normal`.
  `profile` turns any shape into a ready height stamp, Substance's *Shape* heights:
  `flat` is the mask, the others rise from 0 at the edge to 1 at the deepest point
  (the centre): `cone` straight (a cone on a circle, a pyramid on a square `rect`),
  `paraboloid` round on top, `hemisphere` a dome. On a `circle` the height follows
  the ellipse's own stretch, so an elongated one is one dome peaking at the centre;
  a non-square `rect` rises to the inside distance of its short side, so it gets a
  hip roof with a ridge along its long axis, not one peak. Feed one to `tile` →
  `bump_to_normal` for studs, rivets, bolts and pebbles; `softness` applies to `flat`
  only. A polygon or star with a NaN `size` reads 0. Cost: about 0.3 s of one core at
  2048² for a star; one larger than the tile unions its neighbours' copies (9 for
  up to 3 tiles across, about 2 s; at most 81).
- `sharpen {intensity=1, radius=0.004}` (*filter*, 1 input): an unsharp mask,
  `c + intensity × (c − blur(c))` with a Gaussian of `radius` (a tile fraction, about
  two pixels at 512²): crisps an `image` input or a blurred chain. Unclamped, so a
  hard edge overshoots until a bake to bytes clamps it.
- `slope_blur {intensity, samples=8, mode="blur"|"min"|"max"}` (*filter*, 2 inputs:
  image, slope): smears input 1 down the slopes of input 2's red, like Substance's
  *Slope Blur*: each pixel reads itself and `samples` points (1–64) beyond it along
  `intensity ×` the slope's gradient (height per tile, so a reach in tiles), uphill of
  it, and keeps their mean (`blur`), darkest (`min`) or brightest (`max`). The
  gradient is taken over 1/64 of a tile, so a hard edge (a `shape` with `softness =
  0`) reads as a slope of 64 over a band 1/64 tile wide at any resolution. Flat ground
  is left as it is; a negative intensity smears up the slopes. Erosion, chipped paint edges, grime
  running off a shape: a noise through `slope_blur` on a `shape`'s height runs down its
  sides. The reach caps at one tile. `samples + 5` reads a pixel: an estimate of
  about 1–2 s of one core at 2048² with 8 samples.
- `text {text, font="", size=0.12, align="center"|"left"|"right", line_spacing=1.2,
  tracking=0}` (*generator*): lettering, a mask: 1 inside the glyphs, 0 outside,
  anti-aliased by exact area like `path`. One stamp centred in the tile, as `shape`:
  feed it to `tile` or `scatter`, turn it with `mapping`, emboss or engrave it with
  `distance` → `bump_to_normal` (crate serials, door numbers, warning signs). `text`
  breaks lines at `\n` or `\r\n` (at most 4096 bytes and 256 lines); `size` is the font's em
  height in tiles (at most 4), `tracking` extra advance between glyphs in ems,
  `line_spacing` the distance between baselines in ems; the block runs from the first
  line's ascent to the last line's descent, its widest line sets its width, and
  `align` places each line in it. Shaped as the UI's `Text` is: kerning and
  ligatures (`fi` is one glyph). `font` is a `.ttf` / `.otf` path from the project
  root, or an `engine/…` one for a font the engine ships, read and parsed before
  anything bakes, so a missing or unreadable font is an
  error naming the node and the path; empty is the engine's default, Instrument Sans,
  compiled into the engine (a shipped game needs no file for it).
- `tile {count, aspect={1,1}, offset=0, jitter=0, rotation_jitter=0, scale_jitter=0,
  value_jitter=0, probability=1, output="stamp"|"random"|"index", blend="max"|"add"|"over",
  seed=0}` (*vector*, 1–3 inputs: the stamp, then an optional mask, then an optional
  size map): Substance Designer's *Tile Sampler* essentials. Stamps input 1 once per
  cell of a `count × aspect` grid, across and down, each rounded on its own:
  `count = 4, aspect = {1, 4}` is 4 × 16 cells, and a stamp fills its cell's shape
  (a square stamp becomes a plank). `offset` (0–1) shifts every other row by that
  share of a cell, 0.5 a running bond (shingles, staggered lugs, a bond of any
  stamp); with an offset the row count rounds to even, so the stagger closes at
  the wrap. Offsets are in cells; a turn is rigid in the tile, the stamp stretched
  to its cell's shape and then turned, so a jittered plank tilts rather than skews. Each cell is seeded from the recipe and node `seed` with
  an offset of up to ±`jitter`/2 cells, a turn of up to ±`rotation_jitter`/2 turns
  and a scale in `1 ± scale_jitter/2`, each jitter clamped to 0–1. The input is read
  as **one stamp** — the unit square, nothing outside it — so give it empty margins
  (a `shape` smaller than the tile); a stamp pushed over its cell's border is drawn
  into the neighbour cell. `output = "random"` fills each stamp with the input's red
  times its own seeded grey (per-rivet tint, per-pebble height); `"index"` with the
  red times the cell's row-major index `(i + 1) / cells`. `value_jitter` (0–2)
  multiplies each stamp by `1 ± value_jitter/2`. `probability` (0–1) is the chance a
  cell gets a stamp. Input 2, the mask: no stamp in a cell whose centre reads below
  0.5 red. Input 3, the size map: the red at the cell's centre scales that stamp
  (0–2; 0 or less draws none); to use a size map with no mask, wire a white
  `constant` as input 2. Both are read at the cell's centre, wrapped, so they don't
  vary with resolution. Placement draws never change when `probability` or
  `value_jitter` are added: each takes its own hash stream. Overlaps: `max` keeps the
  brighter value per channel, `add` sums the colours, `over` lays each stamp on the
  ones before it, premultiplied: `out = colour × alpha + out × (1 − coverage)`, in
  row-major order of the cells (row 0 first, left to right), whatever the band
  split. `over` reads a stamp's **brightness as its coverage** (its red under
  `output = "random"` or `"index"`, its brightest channel under `"stamp"`, times its
  alpha), so a soft edge stays soft over what is under it and a dark colour stamp is
  thin; output alpha is left as `max` leaves it. A NaN `probability` or
  `value_jitter` is ignored, an out-of-range one clamped. Rivets are `shape circle`
  → `tile`.
- `voronoi {scale, aspect={1,1}, output="distance"|"cells"|"f2"|"edges"|"smooth_f1",
  metric="euclidean"|"manhattan"|"chebyshev", randomness=1, smoothness=1,
  grayscale=false, seed=0}` (*generator*): `cells` is a random **colour** per cell
  unless `grayscale` makes it one gray value (a mask, a height, a per-stone tint
  amount): fed straight to albedo, colour cells speckle it;
  `f2` is the distance to the second-nearest point, `edges` is F2 − F1 — ~0 on cell
  borders: cracks, dried mud, cobble outlines; `metric` is how distance is measured:
  `euclidean` gives round cells, `manhattan` (`|dx| + |dy|`) diamond-cut ones,
  `chebyshev` (`max(|dx|, |dy|)`) blocky, straight-edged ones — stones, tiles,
  flagstones; `randomness` 0 is a regular grid, 1 full jitter. `smooth_f1` is
  Blender's *Smooth F1*: F1 with its creases rounded over `smoothness` (0–1, default
  1; the other outputs ignore it) — rounded, blobby cells for pebbles, scales and
  dried paint, and the soft minimum the hard F1 lacks; it searches two rings of
  cells, so it costs about 2 s of one core at 2048², against 0.6 s for `distance`. `smoothness`
  0 is F1; a NaN reads 0.
- `warp {strength}` (*vector*, 2 inputs): samples input 1 displaced by input 2's R/G,
  centred on 0.5 so mid-grey moves nothing; `strength` is in tile units, and red above
  0.5 reads further along +U, so the content moves towards −U (green above 0.5: −V;
  a negative `strength` reverses both); feed input 2
  a `combine_rgb` of two different noises — a grayscale one has R = G and only pushes
  along the diagonal.
- `wave {kind="bands"|"rings", frequency, profile="sine"|"saw"|"triangle",
  distortion=0, detail=2, seed=0}` (*generator*): `frequency` cycles across the tile,
  as Blender's *Wave Texture*: `saw` ramps up and drops (planks, shingles, terraces),
  `triangle` rises and falls in straight lines (corrugation, ridges). `distortion`
  pushes the phase by a tiling fBM of `detail + 1` octaves (`detail` 0–15) at the
  wave's own frequency, in radians of phase as Blender's: wood rings and marble with
  no `warp` chain. It costs about 0.85 s of one core at 2048² with `detail = 2`; 0 costs
  nothing.
  Capped at ±1000; a NaN reads 0.
- `white_noise {seed=0}` (*generator*): one uniform gray value per pixel (R = G = B).

### Linked params — a node drives a value

Blender lets any input socket take another node. A curated set of rusty's params
does the same: in place of a number, the param takes a **link**, and its value then
varies across the map.

```lua
strength = { node = "damage", min = 0, max = 0.2 }  -- min + (max − min) × damage.red
```

`min` and `max` default to 0 and 1. A link reads the linked node's **red** channel,
like every mask input; to read another channel, link a `separate_rgb` of it. The
linked node is an edge of the graph like an input: it is evaluated first, a cycle
through it is refused, and `Texture.Stats` and `Texture.Preview` show it like any
node. A link to a node that doesn't exist, a cycle through a link and a link on a
param that takes none are each refused before anything is written, the last naming
the params of that op that do link. A link to a `constant` bakes exactly like its
number.

**The params that link** (`socket = true` in `Texture.Ops()`, the list to trust):

<!-- sorted: one bullet per param, so two branches adding linkable params land on different lines -->
- `blur.radius`: read at each pixel (see below).
- `bright_contrast.bright`, `bright_contrast.contrast`: read at each pixel.
- `bump_to_normal.strength`: read at each pixel.
- `curvature.strength`: read at each pixel.
- `distance.radius`: read at each pixel.
- `expression.k1`, `expression.k2`, `expression.k3`, `expression.k4`: read at each pixel.
- `gamma.gamma`: read at each pixel.
- `histogram_scan.position`, `histogram_scan.contrast`: read at each pixel.
- `hue_sat_value.hue`, `hue_sat_value.sat`, `hue_sat_value.value`: read at each pixel.
- `noise.gain`: read at each pixel.
- `normal_blend.strength`: read at each pixel.
- `scatter.density`, `scatter.scale`, `scatter.rotation`: read once per stamp, at its centre.
- `shape.softness`: read at each pixel.
- `tile.jitter`, `tile.rotation_jitter`, `tile.scale_jitter`: read once per cell.
- `voronoi.randomness`: read once per cell.
- `warp.strength`: read at each pixel.

A param read **once per cell** (or per stamp) is read at the cell's (or stamp's) centre, wrapped, so each cell
keeps one stamp or one point and the result still tiles. A blur's radius varies
smoothly: sharp where the link is dark, soft where it is bright, each pixel averaging
its own window in constant time whatever its width. A Gaussian is still three
passes, and spreads as far as the same radius as a number. A linked box is not
rounded to a whole pixel as a number's box is (a rounded radius would step visibly
across the map), so it matches the number only at whole-pixel radii.

**What never links:** a whole count (`scale`, `octaves`, `lacunarity`, `rows`,
`cols`, `tiles`, `count`, `amount`, `frequency`). A count that changed from pixel to pixel
could not stay whole, so it would open seams or cut visibly where it stepped. Nor do
`mapping`'s params (a per-pixel translation is `warp`, and a per-pixel scale or
rotation would break the tiling), enums, colours or `size`. `mix.factor` and
`math.value` already take an image through an input.

Disorder that grows over a damaged area: tiles laid in an ordered grid on clean
ground and scattered where a damage mask is white. Mixing two `tile` ops by the mask
would double the stamps along the transition; one linked `tile` keeps one stamp per
cell.

```lua
local damaged = { resolution = 256, output = "tiles", nodes = {
  { id = "tile",   op = "shape", kind = "rounded_rect", size = {0.9, 0.9}, softness = 0.1 },
  { id = "damage", op = "noise", kind = "fbm", scale = 3, octaves = 4, seed = 5 },
  { id = "edge",   op = "map_range", from_min = 0.55, from_max = 0.65, to_min = 0, to_max = 1,
    inputs = {"damage"} },
  { id = "mask",   op = "clamp", min = 0, max = 1, inputs = {"edge"} },
  { id = "tiles",  op = "tile", count = 8, inputs = {"tile"},
    jitter          = { node = "mask", max = 0.6 },
    rotation_jitter = { node = "mask", max = 0.15 },
    scale_jitter    = { node = "mask", max = 0.3 } },
} }
local stats = Texture.Stats(damaged)  -- `mask` is listed with the rest
```

### Image files — `image`

`{ op = "image", path = "textures/crate.png", encoding = "srgb" }` starts a graph from
an existing map, like Blender's *Image Texture* node: a texture extracted from an
imported model, an earlier bake, a hand-made mask or logo
— to recolour, weather, turn into a normal map, or use as a mask.

- `path` is taken from the **project root**, as `require` takes its scripts. A file
  outside the project is read, but warns once per file in the console: it is an
  input the seed doesn't cover, and may be missing on another machine.
- A `path` that starts **`engine/`** names a file the engine ships
  (`engine/textures/…`), read from the engine's content folder wherever it is
  installed. A file inside the engine's content folder never warns, since that
  content ships beside every install; one an `engine/../…` path climbs out to
  warns, as a file outside the project does. The path is matched as stored:
  `./engine/…` and `engine//…` are the engine's too. The recipe stores the
  `engine/…` spelling, the same on every machine. The engine wins: a project
  folder named `engine/` is unreachable from a recipe.
- `encoding = "srgb"` (the default, a colour image) decodes RGB from sRGB to linear;
  `"linear"` (a mask, a height, a normal map) reads every channel as stored. Alpha is
  always as stored. 16-bit files keep their precision. A float
  file (`.hdr`, `.exr`) is linear light, read as stored under either encoding: values
  above 1 are kept, one that is not a number or is negative reads 0, and one above 65504 reads 65504. The format comes from the file's extension; a `path` whose extension names no
  image format is read by its content instead, which finds any other format but not
  a tga (a tga has no signature to go by).
- The file is resampled **bilinearly, wrapped**, to the recipe's `resolution` (or
  `size`, each axis on its own), so the recipe stays resolution-independent. A file
  already at that size reads back texel for texel.
- Its **tiling is the file's own**: a photo that doesn't tile keeps its seam (the
  wrap joins its right edge to its left). Every other op still wraps, so a seamless
  source stays seamless through the graph.
- Any format the importer reads: png, jpeg, tga, hdr, exr.
- A file that can't be read or decoded is an **error** naming the node and the path,
  never a black canvas: a missing one before anything runs, one that doesn't decode
  when its node runs. Every verb reads the files when it runs (`Texture.Bake`,
  `BakeSet`, `Stats`, `Preview`, and a material's maps via `Material.DefineAsset` /
  `Material.Rebake`), so a rebake picks up an edited source.
- A file is decoded **only when a node that reads it runs**, which an output the verb
  asked for must need, and freed after the last such node: a decoded file is RGBA
  f32, about 512 MiB at 8192 × 4096, so a graph with many large sources holds each
  only from its first reader to its last, not all of them for the whole bake.

```lua no-run
Texture.Bake({ resolution = 512, nodes = {
  { id = "logo", op = "image", path = "textures/logo.png", encoding = "linear" },
  { id = "h", op = "blur", radius = 0.01, inputs = { "logo" } },
  { id = "n", op = "bump_to_normal", strength = 0.3, inputs = { "h" } } },
}, "textures/logo_n.png", "normal")
```

### Graphs — a recipe as one node

A recipe can use another recipe as **one node**, as Substance Designer instances a
graph and Blender a node group: build "worn brick" once, then drop it into any
material with its `age`, `tint` and `mortar_width` knobs.

**The file.** A graph is a recipe saved as `<name>.graph.json` (the
`Texture.ToJson` form), anywhere in the project, named by its path from the project
root as an `image` node names its file (outside the project it is read, with a
once-per-file warning). A graph the **engine ships** is named by its `engine/…` path
(the library lives under `engine/textures/library/`), read from the engine's content
folder by the `image` node's rule, nested instances inside it included; an engine
upgrade may change one, so a material instancing it can bake differently after. The
extension is what makes it a graph: instancing any other
file is refused. Every recipe may be one; two optional fields give it an interface:

```json
{
  "resolution": 256,
  "params": {
    "age":  { "type": "number", "default": 0.3, "min": 0, "max": 1 },
    "tint": { "type": "color",  "default": "#8a4b32" }
  },
  "inputs": ["mask"],
  "nodes": [
    { "id": "mortar", "op": "brick", "rows": 8, "cols": 4 },
    { "id": "wear", "op": "noise", "kind": "fbm", "scale": 6, "gain": { "param": "age" } },
    { "id": "color", "op": "constant", "color": { "param": "tint" } },
    { "id": "out", "op": "mix", "mode": "multiply", "inputs": ["color", "mortar", "mask"] }
  ],
  "output": "out",
  "outputs": { "height": "wear" }
}
```

- **`params`**: name → `{ type, default, min?, max? }`, `type` one of `number`,
  `integer`, `bool`, `color`, `text` (`min`/`max` for the first two). Any node value
  may be the placeholder `{ param = "age" }`, a whole param (a number, a colour, an
  enum, an `image` node's path or an `expression` formula as `text`, a seed), whether
  the param takes a link or not. An instance's own `path` is the one value that takes
  none, and is refused: the graph files are read before any param has a value. A
  recipe with `params` baked on its own bakes at the defaults, and `Texture.ToJson`
  writes the placeholders back.
- **A computed value**, `{ calc = "round(tile_m / brick_w_m)" }`, goes wherever a
  placeholder does and gives a number from the graph's `number`, `integer` and `bool`
  (1 or 0) params, `pi` and `tau`, in `expression`'s operators and functions. It is
  worked out once, when the instance expands, so it can fill a whole count, which no
  link can: how a graph takes sizes in metres. A whole result fills an integer; a name
  that is no such param, or a result that is not finite, is an error naming the node
  and the key.
- **`inputs`**: an ordered list of names inner nodes read like node ids (in
  `inputs` and in links). A graph with inputs bakes only through an instance.
- **Outputs** are the recipe's own `output` (or its last node) and `outputs`. An
  output names a node, never an input.

**The instance.**

```lua no-run
{ id = "brick", op = "graph", path = "textures/brick.graph.json",
  params = { age = 0.5 }, seed = 3, inputs = { "damage" } }
```

- `params` sets any of the graph's params; the rest keep their defaults. A value of
  the wrong type, outside `min`/`max`, or naming no declared param is an error naming
  it (rusty refuses where Blender clamps). Inside a graph, an instance's `params` may
  pass the outer graph's on: `params = { age = { param = "wear" } }`.
- `inputs` wires the graph's `inputs` in order, exactly as many as it declares.
- Downstream, `brick` reads the graph's `output` and `brick.height` its named output
  `height`: in `inputs`, in a link's `node`, and in the recipe's `output`/`outputs`.
- `seed` (default 0) folds into every inner node's seed. 0 leaves them as written, so
  the instance bakes byte-identically to its nodes pasted by hand; any other seed
  changes every stochastic inner node, unseeded ones included, so two instances of
  one graph differ. The recipe `seed`, `resolution` and `size` are the outer
  recipe's; the graph's own are used only when it bakes alone.

**What is stored is the instance.** `Texture.ToJson` and a material's `maps` keep the
`op = "graph"` node, never its expansion, so editing the graph file changes every
recipe that uses it on its next bake (`Material.Rebake` included). Each verb reads the
graph files when it runs, nested ones too, and expands every instance into one flat
graph before anything is checked: inner ids become `brick/<inner id>` (nested,
`brick/wear/blur_2`), and `Texture.Stats` and `Texture.Preview` show the inner nodes
under those ids.

**Errors** name the nesting path and the file: `node "brick/wear/blur_2" (blur):
references unknown input "brick/wear/nowhere" (in textures/wear.graph.json)`. A graph
reached twice on one chain of instances is refused with the chain
(`a.graph.json → b.graph.json → a.graph.json`), instances nest at most 16 deep, and
an expansion holds at most 65 536 nodes (past that it is refused, naming the chain of
graphs it was in). Two nodes sharing an id in one recipe or one graph are refused,
an instance's id included, and every error from inside an instance names its graph
file.

**`Texture.Ops()`** lists the project's graphs after the ops, then the engine's (any
`engine/**/*.graph.json`, by its `engine/…` path), each as `op = "graph"` with its
`path`, `category = "graph"`, `min_inputs` = `max_inputs` = its input count,
its `inputs` names and its `params` (`name`, `type`, `default`, `min`, `max`). A graph
file that does not parse is left out, with a warning naming it.

### The library — `engine/textures/library/`

The engine ships thirteen tiling materials as graphs, the surfaces a shooter's levels are
mostly made of. Start from one before writing a graph: instance it, set `wear`,
`tint` and the instance `seed`, and give the material the graph's `tile_m` as its
`world_size`, so everything in it has its real size. `Texture.Ops()` lists them
(`op = "graph"`, `path = "engine/textures/library/<name>.graph.json"`).

| Graph | `tile_m` | `depth_m` is | `mark_m` | Its own sizes, in metres | `tint` | Reads as |
|---|---|---|---|---|---|---|
| `concrete_poured` | 4 | 0.015, a tie hole | 0.1 | `panel_m` 1 (twice as tall), `joints` | — | formwork panel seams and tie holes, pitting, stains, water streaks |
| `brick_wall` | 4 | 0.008, the joint | 0.1 | `brick_w_m` 0.2, `brick_h_m` 0.0667, `joint_m` 0.01, `joints` | brick clay | per-brick tone, chipped edges, recessed mortar, soot and efflorescence |
| `paving_slabs` | 4.5 | 0.005, the joint | 0.1 | `slab_m` 1.5, `joint_m` 0.008, `joints` | concrete | a sidewalk: square slabs, a broomed face, pits, stains, trodden gum |
| `stone_smooth` | 2 | 0.0005, a pore | 0.025 | `joints` (off), `block_w_m` 0.8, `block_h_m` 0.4, `joint_m` 0.006, `joint_depth_m` 0.005 | stone | sawn stone for trims and sills; with `joints`, ashlar blocks |
| `plaster_painted` | 4 | 0.001, about a crack | 0.1 | — | paint | trowel undulation, hairline cracks, paint peeling to plaster with a raised lip, scuffs |
| `paint_smooth` | 2 | 0.0002, a chip | 0.025 | — | paint | a sprayed coat for frames, doors and rails: orange peel, fine scuffs, small chips to primer |
| `metal_painted_worn` | 4 | 0.0002, a chip | 0.1 | — | paint | chips through primer to bare steel, scratches, rust blooming and running down |
| `steel_tread_plate` | 2 | 0.0015, a lug | 0.05 | `lug_pitch_m` 0.03125 | — | raised lugs at ±45°, polished tops, dirt packed round their feet, brushed grain |
| `wood_planks` | 4 | 0.004, the gap | 0.1 | `board_m` 0.125, `grain_m` 0.0003 (the grain's own depth), `joints` | wood | planks of varying length, staggered joints, grain and knots per plank, faded patches |
| `ceramic_tile` | 2 | 0.0015, the grout | 0.1 | `unit_m` 0.125, `joint_m` 0.004, `joints` | glaze | glossy tiles, per-tile tone and tilt, grimy grout, cracked and chipped tiles |
| `asphalt` | 4 | 0.0025, a stone | 0.1 | `stone_m` 0.01, the largest | — | packed aggregate in dark binder, polished stone tops, cracks and tar patches |
| `ground_sand_pebbles` | 4 | 0.01, about a pebble | 0.1 | `pebble_m` 0.035, the largest | — | packed undulating sand, clumped half-buried pebbles with sand banked against them |
| `fabric_carpet` | 2 | 0.0015, a loop | 0.1 | `loop_m` 0.006 | yarn | loop pile in the normal map, fibre fuzz in roughness, trodden patches and stains |

**The interface, all thirteen.** `wear` (0–1, default 0.3): 0 is new, 1 is derelict.
`tint` (a colour) where the table names one: the colour is in the texture.
Named outputs `normal`, `roughness`, `height` and `occlusion`, plus `metallic` on
`metal_painted_worn` and `steel_tread_plate`; the graph's own output, also named
`base_color`, is the albedo. `height` is there for a material slot that reads one.

**Sizes are metres, and nothing stretches.** A bigger `tile_m` holds more bricks, not
bigger ones:

- `tile_m` is how much surface one repeat covers: set `world_size` to the same number
  (or, on UVs in metres, `tiling` to `1 / tile_m`). A joint falls on the repeat only when
  whole units fit, so a unit is rounded to fit a whole number of times (an even number of
  rows on `brick_wall`, `wood_planks` and `stone_smooth`'s blocks): 4 m holds 20 × 60 bricks.
- **Bake at about 512 texels a metre**: 2048² for 4 m, 1024² for 2 m. A joint or a stone
  under two texels wide breaks up, so on a tight budget lower `tile_m` with the resolution.
- `depth_m` is how deep the relief is; the table names what it measures.
- `mark_m` is about how large a stain, chip or patch may be; 0 leaves them out, scratches and
  a tread plate's packed dirt too. Match it to the part: 0.1 on a wall, 0.025 on a part under
  a metre wide, 0 on a thin one (a window frame).
- `joints = false` leaves out the joints, the dirt in them (which follows `wear`, whatever
  `mark_m` is) and the tone each unit has of its own: the plain material, for a part too
  narrow to hold three units. With both left out, `wear` changes little but the grain.

Slabs that fit a sidewalk: `slab_m` = its width ÷ `round(width / 1.5)`, and `tile_m` three
of them. `Triplanar` anchors joints to the world, not to the kerb: paving that must line up
with one needs mesh UVs in metres.

`Material.ApplyStyle` ([`Material`](Material.md#texturing-a-whole-model-from-a-style-materialapplystyle))
does all of this for a model whose materials say what surface they are.

Every material is held by one test (`tests/texture_library/`): it bakes, tiles, changes
with `wear` and the seed, keeps base colour in a physically plausible range, uses its
roughness, normal and height ranges, tilts no more and is no rougher or smoother than its
real surface, and has no single mark that gives the repeat away.

`metal_painted_worn` also takes two mesh maps as `text` params, `curvature_map` and
`ao_map`: paths to maps `Texture.BakeMeshMaps` baked from a model's UV0, so its chips
follow the model's real edges and its grime the real recesses. Left out, they read
two flat engine maps (no edges, nothing occluded). A material fed baked mesh maps is
**mapped by the model's UV0** (`uv_mapping = "UV0"`, no `world_size`), unlike the
`Triplanar` example below: the maps are that one model's UV0 atlas, which a
world-space projection would tile by position and scatter its edges over the wrong
faces.

```lua no-run
local maps = Texture.BakeMeshMaps("assets/models/kolvik/generator.blend::Generator",
  { "curvature", "ao" }, "assets/textures/kolvik/generator_", 1024)
Material.DefineAsset("generator_paint", {
  uv_mapping = "UV0",                            -- the mesh maps are this model's atlas
  maps = { resolution = 1024, nodes = {
      { id = "m", op = "graph", path = "engine/textures/library/metal_painted_worn.graph.json",
        params = { wear = 0.6, tile_m = 2,           -- about the metres UV0's square covers
                   curvature_map = maps.curvature, ao_map = maps.ao } } },
    outputs = { base_color = "m", normal = "m.normal", roughness = "m.roughness",
                metallic = "m.metallic", occlusion = "m.occlusion" } },
})
```

**The large marks** (`engine/textures/library/marks/`): `wall` (soot, water runs, fading),
`ground` (dirt, spills, fading) and `metal` (film, runs, fading), each one output, `detail`, and one
param, `tile_m` (17). Neutral in relief, within 15 % of the albedo under it at a
`detail_albedo_scale` of 1. `Material.ApplyStyle` lays them over broad surfaces.

**The parts** (`engine/textures/library/parts/`) are what the materials share, each a
graph a game may instance too: `grunge` (`scale`, `warp`: a soft blotchy 0–1 field),
`edge_wear` (input `height`; `amount`, `width`, `breakup`: convex edges chipped by a
grunge), `crevice_dirt` (input `height`; `amount`, `radius`, `breakup`: dirt in the
cavities), `scratches` (`amount`, `scale`, `angle`, `zones`: fine crossing scratches, in
`zones` patches across the tile) and `joints` (`tile_m`, `cols`, `rows`, `stagger`,
`joints`: the distance to the nearest joint of a grid, in metres).
Each `amount` is 0–1, none at 0. `brick_wall` and `ceramic_tile` chip their edges
with `edge_wear` (its `amount` is their `wear`), and `grunge` breaks up all thirteen.
`metal_painted_worn` chips its own way: its edges are a model's baked
`curvature_map`, which is curvature already, not a height for `edge_wear` to take
curvature of, and it strips two layers from one field, the paint first, then the
primer down to steel.

```lua no-run
local tile = "engine/textures/library/brick_wall.graph.json"
Material.DefineAsset("alley_brick", {
  uv_mapping = "Triplanar", world_size = 4,     -- one repeat is four metres of wall, its tile_m
  maps = { resolution = 2048, nodes = {
      { id = "wall", op = "graph", path = tile, seed = 4,
        params = { wear = 0.7, tint = "#7a3f2c" } } },
    outputs = { base_color = "wall", normal = "wall.normal", roughness = "wall.roughness",
                occlusion = "wall.occlusion" } },
})
Debug.PreviewMaterial("alley_brick", "out/alley_brick.png", { mesh = "plane", repeats = 3 })
```

`make library-previews OUT=<dir>` renders every library material from the engine
checkout (the sphere, the plane with `repeats = 3`, and the plane at its real size, at `wear`
0.3 and 1);
`ONLY=<name>` renders one.

#### Skies — `engine/textures/library/skies/`

Four skies as graphs, each a 2:1 equirectangular panorama in linear radiance for
`Lighting.SetSkybox`: clouds lie on a flat layer overhead, stars are spread by direction, and
the sun or moon is a disc 0.53° across, far above 1. Instance one at `size = {4096, 2048}` and
bake it to a `.hdr` (or `.exr`) with the `base_color` slot; an 8-bit file clamps it at 1. The
light to put in the scene with each is in `Lighting.md`, *Skies from the library*.

At 4096 × 2048 the disc is 6 texels across. At 2048 × 1024 it is 3: it shows blocky, and how
bright it comes out depends on where it falls between texels. At 1024 × 512 it is one or two
texels. At its real size the moon is a small bright disc whose seas show only zoomed in.

| Graph | Reads as | Params (default) |
|---|---|---|
| `sky_morning` | low warm sun, pale haze at the horizon, thin high clouds | `sun_height` 12, `sun_azimuth` 110, `cloud_cover` 0.12, `high_cloud` 0.65, `haze` 0.65, `sun_brightness` 8000 |
| `sky_afternoon` | clear blue, scattered white clouds, a high sun | `sun_height` 55, `sun_azimuth` 220, `cloud_cover` 0.4, `high_cloud` 0.25, `haze` 0.3, `sun_brightness` 20000 |
| `sky_evening` | a sunset, lit clouds, orange to violet to blue | `sun_height` 4, `sun_azimuth` 250, `cloud_cover` 0.45, `high_cloud` 0.55, `haze` 0.4, `sun_brightness` 3000 |
| `sky_night` | a moon, stars, a faint Milky Way, a few dark clouds | `moon_height` 32, `moon_azimuth` 160, `cloud_cover` 0.42, `haze` 0.3, `moon_brightness` 6 |

Heights and azimuths are degrees; cover and haze run 0 to 1; the brightnesses are the disc's
radiance, 0 to 65504, where the plain sky is near 1. The instance `seed`
reshuffles the clouds, and at night the stars, which are the same at every bake size. The day skies keep their colours at
any sun height: moving `sun_height` moves the sun, so pick the sky for the time of
day first. A 4096 × 2048 bake takes a release build tens of seconds and about
1.5 GB of memory.

```lua no-run
local path = Texture.Bake({ size = {4096, 2048}, nodes = {
    { id = "sky", op = "graph", path = "engine/textures/library/skies/sky_evening.graph.json",
      params = { cloud_cover = 0.6 }, seed = 3 } } },
  "assets/textures/sky_evening.hdr", "base_color")
Lighting.SetSkybox(path)
```

### A sky from a place and a moment — `Texture.BakeSky`

`Texture.BakeSky(options, path)` writes the sky over a place at a moment, by day or
night, its sun, moon and planets where they really were and the clouds you ask for, as a 2:1 panorama for the
skybox. The air is computed (Rayleigh, Mie and ozone, with multiple scattering), so its colours follow the
sun's height, through the sunset and the blue hour, and a moonlit sky is the same air under the moon. It is made before the game runs, not each frame, and touches no
scene: `Lighting.ApplySky` puts it in one ([`Lighting`](Lighting.md#a-baked-sky)).

```lua no-run
local sky = Texture.BakeSky({ latitude = -22.9, longitude = -43.2,
    datetime = "2026-06-21T16:30:00-03:00", size = {4096, 2048} },
  "assets/textures/rio.hdr")
Lighting.ApplySky(sky)
```

Every option is optional, and `nil` or `{}` takes them all. An unknown one is an error that
names it. A sky with no option has a few clouds (`fair`); `weather = "clear"` has none.

| Option | Meaning | Default |
|---|---|---|
| `latitude`, `longitude` | degrees, north and east positive | `45`, `0` |
| `altitude` | metres above the sea, `-500` to `20000` | `0` |
| `datetime` | an ISO 8601 moment **with its offset** from UTC, 1800 to 2200 (`2026-06-21T18:30:00-03:00`, or `Z`); time zones and daylight saving are not looked up | `"2026-06-21T12:00:00Z"`, a summer noon, never the machine's clock |
| `weather` | a preset for the four below: `clear`, `fair`, `cloudy`, `overcast`, `rain`, `storm` or `fog` (*Weather*, below). One given by hand wins over it | `"fair"` |
| `clouds` | the share of the sky they cover: `0` has none, `1` has no hole | the preset's |
| `cloud_type` | `"cumulus"` (heaps), `"stratus"` (a low sheet), `"cirrus"` (high streaks), or a table of how much of each: `{ cumulus = 0.7, cirrus = 0.3 }` | the preset's |
| `cloud_darkness` | how thick the clouds are, so how dark underneath: `0` to `1` | the preset's |
| `haze` | how dusty or damp the air is, times a clear day's: `0` to `100` | the preset's |
| `ground` | the ground's colour, linear `{r, g, b}`, each `0` to `1`: seen under the horizon, and lighting the air from below | `{0.3, 0.3, 0.3}` |
| `sun_disc`, `moon_disc` | draw the sun, the moon; the glow round each stays | `true` |
| `stars` | how many of the whole sky's stars, the brightest first, `0` to `100000`: 9100 is what the naked eye sees. **They are made up from `seed`** (*Night*, below). `0` leaves out the planets and the Milky Way too | `9100` |
| `light_pollution` | a city's glow, `0` in the middle of the ocean to `1` over Las Vegas: a fixed dim light, warm and brightest at the horizon, that hides the faint stars; daylight drowns it | `0` |
| `gain` | what the whole bake is multiplied by, over `0` and up to `1e8`; `1` is true to scale (*Night*, below) | follows the light there is |
| `size` | `{width, height}`, always 2:1, from `{1440, 720}` to `{8192, 4096}`; any other is refused | `{8192, 4096}` |
| `seed` | as any bake's: it moves the clouds, the stars and the Milky Way's clouds, and nothing else | `0` |

**The compass:** north is **-Z**, east **+X**. A scene that wants another north turns the
sky with `Lighting.SetSkyboxRotation` and adds the same degrees to the light's yaw.

**The file** is an `.hdr` by default: a path with no ending gets one. `.exr` and `.png` go by
the path's ending, and any other is refused. A `.png` is an 8-bit sRGB copy that **clips
everything brighter than white**, so its sun lights and reflects no more than a white
cloud. The file appears whole, renamed into place once written.

**The horizon sinks with `altitude`:** 1.0° under level at 1000 m, 3.2° at 10000 m, 4.5° at 20000 m. A
body between level and that horizon is still up: it is drawn, its light is on, and that light shines a
little upward, as from a mountain top at sunset.

**One scale** holds the sky and its light: the sun above the air has an intensity of 1.5,
so a clear noon's is about 1.4 on the ground, for an exposure of 0. The sun's disc is 0.53°
across, at the brightness that adds up to that same light at any `size`, about 20000 at noon.

**Weather.** A preset is only these values:

| `weather` | `clouds` | `cloud_type` | `cloud_darkness` | `haze` |
|---|--:|---|--:|--:|
| `clear` | 0 | `cumulus` | 0.3 | 1 |
| `fair` | 0.3 | `cumulus` | 0.3 | 1 |
| `cloudy` | 0.7 | `{"cumulus": 0.7, "stratus": 0.1, "cirrus": 0.2}` | 0.5 | 1.5 |
| `overcast` | 1 | `stratus` | 0.5 | 2 |
| `rain` | 1 | `stratus` | 0.9 | 8 |
| `storm` | 1 | `{"cumulus": 0.7, "stratus": 0.3}` | 1 | 3 |
| `fog` | 1 | `stratus` | 0 | 100 |

So `{ weather = "storm", clouds = 0.6 }` is a broken storm. `rain` is the sky it falls from: drops are
[`Particles`](Particles.md)' work. `fog` is a pale, misty sky: the fog in the scene is `Graphics.SetFogColor` with the
`horizon` returned.

```lua no-run
Lighting.ApplySky(Texture.BakeSky({ weather = "cloudy", cloud_type = "stratus", seed = 3,
    datetime = "2026-10-04T18:30:00+02:00", latitude = 48.9, longitude = 2.4 },
  "assets/textures/evening.hdr"))
```

- **`clouds` is measured over the upper half of the dome**, 30° up and more. Lower down more of the sky is hidden, as you
  see the clouds' sides.
- **The sun or the moon lights them**, whichever is brighter at their height, through the air, so they turn orange at dusk,
  the high ones last; the sky lights them from above, the ground and a city from below. They cast no shadow on one another.
  On a moonless night away from a city they are dark shapes that hide the stars.
- **They dim the light returned** by what stands within 3° of the sun or the moon. Under `overcast`, `rain` and `storm` it is nearly out,
  and the `"Skybox"` ambient lights the scene. A broken sky may have a cloud over the sun: another `seed` moves it.
- **They stand over the place**, whatever its `altitude`: the lowest at 700 m over it, cirrus at 8 km. None is under the eye.

**Night.** True to scale, a full moon lights the ground at about 0.0000035, black beside any lamp.
So the bake opens like an eye: **one `gain` over the panorama, both lights and `horizon`**, 1 while
any of the sun shows, then rising smoothly until the sun is 12° under the horizon, to what the light there is
asks for: the moon's by its height and phase, a city's, the last of the twilight. The twilight's last red
band dazzles that eye: while it lasts the `gain` stays low enough that the band, and `horizon` with it, is
drawn no brighter than the sunset left it. Two bakes a minute
apart never jump, through moonrise and moonset too.

| A night | `gain` | What shows |
|---|--:|---|
| a high full moon | 15000 | the ground lit at about 0.05; the brighter stars. The moon's disc is about 1000: lower the exposure to see its seas |
| no moon, `light_pollution = 1` | 15000 | a brown glow and a few stars |
| no moon, `light_pollution = 0` | 1200000 | every star, and the Milky Way, faintly; the ground is over five times darker than under the full moon |

Everything inside one sky keeps its true ratio. Because the eye opens as the light goes, a moonless night looks about
as dim as the minutes after sunset. The dusk between is darker: with the sun some 12° under, the ground is about 25 times
dimmer than at sunset, black under the band, and it opens again as the band goes, to the night's own light or the moon's.
Give one `gain` to every bake of a set that must compare, and a larger one for the sky of a long photograph:

```lua no-run
Texture.BakeSky({ latitude = -24.6, longitude = -70.4, altitude = 2600,
    datetime = "2026-07-14T00:30:00-04:00", stars = 60000, gain = 1e7 },
  "assets/textures/atacama.hdr")
```

- **The moon** has its real size (0.53°), phase and tilt, the Earth's faint light on its dark side
  and a hint of its seas, and hides the stars behind it. It adds up to the light it casts at any `size`.
- **Venus, Mars, Jupiter and Saturn** are drawn as stars, at their place and brightness (Saturn's
  without its rings, up to one magnitude too dim).
- **The stars are not the real ones, so neither are the constellations**: `seed` makes them up, as many of
  each brightness and colour as the real sky has, the brightest at magnitude -1.46 and the faint ones crowding toward the
  Milky Way. One seed is one sky, which rises, sets and turns with the hour, the date and the place as the real one
  does. The sun, the moon, the planets and the Milky Way are where they truly are.
- **The Milky Way** lies along the galaxy's real plane, brightest toward its centre; its clouds and
  dust lanes are noise, not a map.
- **A star** has the same light at any `size`: a smaller panorama spreads it over larger texels, softer
  and not dimmer.

**It returns** a table of plain numbers and strings, so it survives a save to JSON:

| Field | What it is |
|---|---|
| `path` | the file written, with its ending |
| `light` | `"sun"`, or `"moon"` once the sun gives the ground less than the moon does: which of the two `ApplySky` takes |
| `sun`, `moon` | a table each, whatever the hour: the four fields below, and the moon's `phase` |
| `….toward` | `{x, y, z}`, a unit vector **toward** the body, as the eye sees it, below the horizon too |
| `….rotation` | `{x, y, z}`, the world Euler degrees of a directional light shining from it, as `Transform.SetRotation` takes them; once it has set, from the horizon, never from under it |
| `….color`, `….intensity` | the directional light on the ground, through the air and the clouds: `{r, g, b}` linear, its brightest channel 1; the intensity falls as the horizon covers the disc and is 0 once it has set |
| the moon's `phase` | the lit share of its face, `0` new to `1` full |
| `gain` | what the panorama, both lights and `horizon` were multiplied by |
| `horizon` | `{r, g, b}`, the sky's mean just over the horizon, clouds included, linear: a colour for the fog |

With the sun and the moon both down, both intensities are 0 and `light` is `"sun"`. At dusk the light passes
from one to the other while both are far dimmer than the sky.

**Size and cost.** For one texel per pixel at the middle of the view, a 60° vertical field of
view needs a width of about 3900 on a 720p screen and 5900 on a 1080p one, so 8192 is sharp
there and 4096 a little soft. In the game an 8192 × 4096 sky is about 43 MB of video memory
(BC6H with its mips), a 4096 × 2048 one 11 MB. A release build bakes one in seconds (8 for a
`fair` day at 8192 on four cores, up to 16 for a cloudy moonlit night), on every core, writing an `.hdr` a band of rows at a time; an `.exr` is held whole first, 400 MB
at 8192, and a `.png` 100 MB. During Play no `.meta` is written (*A bake ships at its size*,
above), so a sky baked then is drawn at the default Max Size, 2048.

### Tiling

Every periodic param is a **count of repeats per tile**, rounded at evaluation (the
field stays a number, so `4.5` is accepted — it bakes as `5`), and capped at 2²⁰
(*Units*):

| Op | Param | Rounds to |
|---|---|---|
| noise, voronoi | `scale × aspect`, per axis | nearest whole number ≥ 1, across and down on their own |
| noise (fBM family) | each octave's `scale × lacunarity^octave` | nearest whole number ≥ 1 (so a fractional `lacunarity` still tiles) |
| wave | `frequency` | nearest whole number ≥ 1 |
| anisotropic_noise | `scale`, and `scale ÷ anisotropy` along the fibres | nearest whole number ≥ 1, at most 4096, per lattice direction (at least 2 along on an axis) |
| anisotropic_noise | `angle` | the nearest tiling direction, see its bullet |
| brick | `cols` | nearest whole number ≥ 1 |
| brick | `rows` | nearest **even** number ≥ 2 (the half-brick offset must close at the wrap) |
| tile | `count × aspect`, per axis | nearest whole number ≥ 1, across and down on their own |
| tile (`offset > 0`) | `count × aspect` down | nearest **even** number ≥ 2 (the stagger must close at the wrap) |
| scatter | `amount` | nearest whole number ≥ 0 (placement is free: any count tiles) |
| checker | `tiles` | up to **even** (an odd count puts two same-colour squares together at the wrap) |
| mapping (`tiling = true`) | `scale` | nearest whole number ≥ 1 per axis |
| mapping (`tiling = true`) | `rotation` | nearest quarter turn |

`mapping { tiling = false }` honours free scale and rotation — for decals and one-off
maps that are never tiled; it opens a seam. `gradient linear` (0→1 left to right) and
`coordinates` (the same ramp on each axis) are the generators that do **not** tile —
each has a hard edge at the wrap; use one under a mask, or use `linear_tiling` (0→1→0)
for a seamless ramp. `coordinates` is meant for `sample_at`, whose output tiles when
the function of the coordinates does (`sin` and `cos` of `2π u` do). So does `expression`'s
output when its formula is periodic in `u` and `v`. `gradient radial` and
`wave rings` meet the edge mirror-symmetrically: continuous across the seam, and so
does `shape` (a shape larger than the tile is clipped at the edge, symmetrically;
a `polygon` or `star`, which an odd count leaves lopsided top to bottom, is instead
joined to its copies in the neighbouring tiles, so it tiles).
`flood_gradient` has a seam on one kind of island: one that loops round the tile on
an axis (a band across it) has no edge there, so its ramp runs from the tile's edge
and jumps back at the wrap; every other island ramps across the edge as one.
`image` tiles exactly as well as its file does. `text` and `path` wrap instead: a
glyph or contour that crosses the tile's edge carries on from the opposite edge, so
the map tiles even when the lettering is wider than the tile. A wrapped copy is the
same shape again, not another contour of it, so under `evenodd` a shape wider than
the tile never cuts a hole where it overlaps its own copy, while two different
subpaths cut each other wherever they overlap, across the seam as anywhere: moving
a subpath by whole tiles never changes the mask.

### Units

Params are in **tile units**, never pixels, so the same recipe looks the same at 256²
and 2048² (iterate at a low `resolution`, ship at a high one):

- `blur.radius` is a **fraction of the tile** — `0.01` is 1% of the texture;
  the pixel radius is `radius × resolution` (a `box` rounds it), capped at half the
  tile, and on a `size` recipe `radius × width` across and `radius × height` down. A `gaussian` reaches about `radius`, a `box` exactly its rounded radius.
- `warp.strength` is a displacement in tiles: a channel at 1.0 pushes the read
  `strength / 2` of a tile along +U (red) or +V (green), which moves the content as
  far the other way.
- `bump_to_normal.strength` scales the slope measured in tile units (height change
  across one whole tile), not per pixel. On a `size` recipe the unit is a tile of the
  **longer** side on both axes, so the same height step between neighbouring pixels
  slopes the same across and down, as on a mesh mapped at an even texel density.
- `shape.size` and `shape.softness` are in tiles (`size = [0.5, 0.5]` is half the
  tile each way); under `tile`, that is a fraction of one cell.
- `scatter.scale` is a stamp's size in tiles; `scatter.rotation` and
  `.rotation_jitter` are in turns; `scatter.spacing` is a share of the gap its
  bullet derives, in tiles. `tile.offset` is a share of one cell.
- `distance.radius` is in tiles: the distance from the edge that reads 1.
- `text.size` is an em in tiles and `text.tracking` / `.line_spacing` are in ems;
  `path.d`'s coordinates and `path.stroke` are in tiles.
- `cavity.radius` is a tile fraction like `blur.radius`; `curvature.radius` is a
  distance in tiles, sampled bilinearly (so sub-pixel radii stay smooth).
- `directional_blur.length` and `directional_warp.strength` are in tiles; `angle`
  on both is in turns, like `mapping.rotation`, but never snaps: they tile at any
  angle. `slope_blur`'s reach is `intensity ×` the slope in height per tile, in tiles.
- `ambient_occlusion.radius` and `.depth` are in tiles; `edge_detect.width` is the
  line's whole width in tiles; `highpass.radius` and `sharpen.radius` are tile
  fractions like `blur.radius`.
- `flood_gradient.angle` and `.angle_jitter` are in turns; `flood_bbox` writes its
  size and centre in tiles.
- `noise.distortion` is in lattice cells (one cell is `1 / scale` of the tile);
  `wave.distortion` in radians of phase (`2π` is one cycle); `anisotropic_noise.angle`
  in turns, like `mapping.rotation`; `shape.inner_radius` a fraction of the outer.
- Every whole count in *Tiling* (a `scale`, `frequency`, `count`, an octave's
  period) is capped at 2²⁰ = 1 048 576 per tile, far past one cell per pixel at the
  largest bake; a NaN reads 1, so `1e30`, an infinity or a NaN bakes, never panics.
- `white_noise` is the exception: its grain is one pixel by definition (on each axis).

### Non-square bakes — `size`

`size = {w, h}` bakes a `w × h` map in place of `resolution`'s square: a trim sheet
(a 2048×512 strip of mouldings and panels), a wide decal, signage, a UI strip. Each
side must be a positive power of two; any other value is refused when the recipe is
read (`size side 300 is not a positive power of two`). With `size` set,
`resolution` may be left out, and is ignored if given.

The units are **relative, as in Substance Designer**: the domain stays the unit
tile, and a non-square map samples it with more pixels along one axis, so the
pattern **stretches**. Every param keeps its meaning (a `blur.radius` of 0.01 is 1%
of each side, a `distance.radius` is in tiles of each axis), and every periodic
count stays a whole number per tile, so the map still tiles on both axes. To get
square features back, scale the counts by the aspect: on a 4:1 strip, `cols = 4 ×
rows` gives square bricks, `aspect = {4, 1}` on a `noise` or `voronoi` gives
square cells (`scale` of them down, four times that across), and `scale = {4, 1}` on
a `mapping` squares up its input. `aspect` grows the pattern itself, so a 1 × 2 m
tile at `{1, 2}` has twice the cells down with no repeat, where tiling a square map
twice would repeat it.

```lua no-run
Texture.Bake({ size = {2048, 512}, seed = 1, nodes = {
  -- 4:1, so 8 columns over 2 rows lays bricks as wide as they are tall.
  { id = "b", op = "brick", rows = 2, cols = 8, mortar = 0.04 },
  { id = "h", op = "blur", radius = 0.004, inputs = { "b" } },
  { id = "n", op = "bump_to_normal", strength = 0.4, inputs = { "h" } } },
}, "textures/trim_n.png", "normal")
```

`Material.Rebake(name, resolution)` and `Texture.Stats(recipe, resolution)` keep a
`size` recipe's aspect: both sides scale by the same power of two so the **longer**
side equals `resolution` (`{2048, 512}` at 256 becomes `{256, 64}`). A
`resolution` that isn't a power of two, or one that would shrink the shorter side
below a pixel, is an error. `Texture.Preview` tiles keep the aspect too.

**Migration (#392, #394).** Recipes written before these changes bake differently:
`blur.radius` was whole pixels (`radius = 4` at 512² is now `radius = 0.008`);
`bump_to_normal.strength` was per pixel (divide an old value by the `resolution` it was
tuned at, e.g. `4.0` at 512² → `0.0078`); fractional counts in the table above, and odd
`checker.tiles`, now round; `mapping` now resamples bilinearly and, unless
`tiling = false`, rounds its scale and snaps its rotation.

Example — a packed metallic-roughness map baked in one shot (red = metallic,
green = roughness, routed to B/G by the `metallic_roughness` slot):

```lua no-run
Texture.Bake({
  resolution = 512, seed = 1,
  nodes = {
    { id = "m", op = "voronoi", scale = 12.0, output = "distance" }, -- metallic, R
    { id = "r", op = "noise", kind = "fbm", scale = 6.0, octaves = 3, inputs = {} }, -- roughness, G
    { id = "mr", op = "combine_rgb", inputs = {"m", "r"} },          -- R=metallic, G=roughness
  },
  output = "mr",
}, "out/crate_mr.png", "metallic_roughness")
```

Example — a riveted floor plate's normal map: a bevelled rounded panel with a
jittered grid of domed rivets added on top at half height, turned into normals:

```lua no-run
Texture.Bake({
  resolution = 512, seed = 3,
  nodes = {
    { id = "panel", op = "shape", kind = "rounded_rect", size = {0.92, 0.92}, softness = 0.03 },
    { id = "dot", op = "shape", kind = "circle", size = {0.3, 0.3}, softness = 0.12 },
    { id = "rivets", op = "tile", count = 8, jitter = 0.1, inputs = {"dot"} },
    { id = "height", op = "mix", mode = "add", factor = 0.5, inputs = {"panel", "rivets"} },
    { id = "n", op = "bump_to_normal", strength = 0.4, inputs = {"height"} },
  },
  output = "n",
}, "out/plate_n.png", "normal")
```

Example — worn, grimy painted metal: curvature finds the raised edges, a noisy mask
chips the paint off them to show bare metal, and cavity darkens the grooves:

```lua no-run
Texture.Bake({
  resolution = 512, seed = 4,
  nodes = {
    { id = "h", op = "brick", rows = 4, cols = 2, mortar = 0.06 },        -- panel height
    { id = "paint", op = "constant", color = {0.20, 0.32, 0.18, 1} },
    { id = "metal", op = "constant", color = {0.55, 0.56, 0.58, 1} },
    { id = "curv", op = "curvature", radius = 0.01, strength = 3, inputs = {"h"} },
    { id = "edge", op = "map_range", from_min = 0.6, from_max = 0.7,
      to_min = 0, to_max = 1, inputs = {"curv"} },
    { id = "chips", op = "noise", kind = "fbm", scale = 8, octaves = 4 },
    { id = "wear", op = "mix", mode = "multiply", inputs = {"edge", "chips"} },
    { id = "worn", op = "mix", mode = "mix", inputs = {"paint", "metal", "wear"} },
    { id = "cav", op = "cavity", radius = 0.02, inputs = {"h"} },
    { id = "out", op = "mix", mode = "multiply", inputs = {"worn", "cav"} },
  },
  output = "out",
}, "out/panel_albedo.png", "albedo")
```

Example — cobblestones: Chebyshev Voronoi cells (blocky, straight-edged) thresholded
into a stone mask, each stone rounded by `distance`, and a fine grain laid over the
stones' normals with `normal_blend`:

```lua no-run
Texture.Bake({
  resolution = 512, seed = 2,
  nodes = {
    { id = "cells", op = "voronoi", scale = 6, output = "edges", metric = "chebyshev" },
    { id = "stones", op = "map_range", from_min = 0.06, from_max = 0.1,
      to_min = 0, to_max = 1, inputs = {"cells"} },                 -- 1 on stones, 0 in the gaps
    { id = "bevel", op = "distance", radius = 0.04, inputs = {"stones"} },
    { id = "round", op = "math", func = "sqrt", inputs = {"bevel"} }, -- a rounded edge
    { id = "n", op = "bump_to_normal", strength = 0.5, inputs = {"round"} },
    { id = "grain", op = "noise", kind = "fbm", scale = 24, octaves = 3 },
    { id = "gn", op = "bump_to_normal", strength = 0.1, inputs = {"grain"} },
    { id = "out", op = "normal_blend", strength = 0.5, inputs = {"n", "gn"} },
  },
  output = "out",
}, "out/cobblestone_n.png", "normal")
```

### Mip streaming

A texture a material draws is not always resident whole: with the running quality
preset's `texture_streaming` on (every seeded preset), the textures share the preset's
budget by what each one's largest use on screen needs, Unity's *Mipmap Streaming*. As in
Unity, a texture keeps the levels it has until the budget is short. Each frame the
renderer measures how many pixels **one repeat** of the texture covers on every visible
object (no GPU feedback): a texture needs the levels that size shows, and one drawn with
fewer grows back to them. A 1024² map whose repeat covers 40 pixels needs the 64² level
and below, whether the wall that wears it is one repeat tall or twenty, so tiling a wall is
what makes its texture cheap. Under TAA the materials sample with a mip bias, which the
need follows: upscaling from a lower render scale samples at the output's levels, and the
camera's `taa_mip_bias` adds its own (−1 keeps one level more, +1 one fewer).

A level the nearest visible part of a surface can show is not given up for the measure
being rough, so where it is unsure it keeps more, commonly one level:

- **The size of a repeat** is the mesh's UV density, measured once when it is loaded, times
  the object's scale, over the material's `tiling` (read each frame, so a script may move
  it). A mesh, or one material's part of it, that mixes densities is judged by its largest
  repeat. A face whose UVs all sit on one point or one line of the texture (a palette swatch)
  keeps every level. Under `Triplanar` a repeat is `world_size` metres over the tiling, times
  what a slope stretches it before another projection takes over: four times at the default
  `blend_sharpness`, less at a higher one. Under `Planar` it is sixteen times, since the
  sides of what wears it stretch without end. A detail map goes by its own tiling.
- **Where it is seen** is the object's nearest part: a wall that runs past the camera is
  judged by the metre beside it, and a mesh the camera stands inside keeps every level
  close up. One mesh for a whole level is always that near: split it, as for culling.
- **A material with a `shader` of its own** may stretch a texture as it likes, so its
  textures keep at least what one repeat over the whole object needs.

When there is no room, the textures farthest from needing their top levels lose them
first: those not drawn lately, a level each in turn, then those whose levels most outsize
what is drawn. Two rules keep textures from being shrunk and read back over and over:

- **A level moves only from a texture at least two levels better off** than the one that
  grows, each measured against its own need. It does not move back until the needs
  themselves change by as much, about twice the size on screen.
- **A texture's largest use stands for 120 drawn frames** (two seconds at 60 fps) after
  it. A glance away and back does not free what was looked at. The price: when the
  budget cannot hold both, a texture turned to may stay a level or two short until what
  was behind the camera has been out of view that long, then it reaches its level.

Leaving levels out is a GPU copy, in the frame; bringing them back reads them from the
import cache's copy (the `.bctex`, skipping the levels above) or the image, on a
worker thread, at most four reads at once (one per texture: a nearer target waits for
the read in flight) and two re-made a frame, so a camera cut
sharpens over a few frames rather than hitching. Only what is drawn changes: the
simulation never sees which levels are resident, so determinism is untouched.

- **The budget and the switch** are the quality preset's `texture_streaming`
  (`active`, `budget_mb`; [`Graphics`](Graphics.md), *Quality presets*), and a
  player's own choice replaces the budget (`Graphics.SetTextureBudget`;
  [`Graphics`](Graphics.md), *Texture budget*). It counts the bytes of
  every texture the renderer holds, streamed or not, as `Debug.Stats`' `texture_bytes`
  counts them. When the budget cannot be met with every streamed texture at its
  smallest, the console says so once.
- **A texture opts out** with its import setting `streamMipmaps = false`
  ([`Assets`](Assets.md)). A texture a UI image, particle, trail, line or the sky
  draws never streams, nor one uploaded twice for two kinds of slot; one already
  streamed down when it starts being drawn that way, or when streaming is turned
  off, is read back whole within a few frames. If its file can no longer be read
  that way (gone, or changed), the console says so once and it keeps its streamed
  size until the file re-loads.
- **Host memory.** A read holds its texture decoded until it is re-made, at most four
  at once; a source image (no import cache) is decoded at its full size whatever
  levels the read skips, so streaming's own peak is about four of the largest such
  decodes. Nothing else outlives a read or a shrink: on lavapipe, 180 re-reads of
  1024² images left the heap in use within 1 MiB of where it was once none was in
  flight. The GPU's driver keeps no memory per texture re-made, but NVIDIA's keeps
  about 2 MB per command buffer the renderer ever had in flight at once, so a frame's
  shrinks all go out in one. Freed, a decode goes back to the system: every renderer pins glibc's mmap
  threshold at 128 KiB (`rusty_render::return_large_frees`), which glibc otherwise
  raises to the largest block freed so far and keeps later ones in its heap. On
  lavapipe, 18 reads of three 2048² images left the heap holding 48 MiB more freed
  memory without the pin, none with it. `make bench-scenes` shows what the reads did
  (`stream.count.*`) and what the heap holds at the run's end (`heap_in_use_mb`,
  `heap_held_mb`, and `heap_idle_mb` once the GPU has finished).
- **A headless renderer** (the GPU tests, `capture`, the bakes) streams nothing, so
  an image it renders never depends on when a read came back; `make bench-scenes`
  streams as a window does, and `--set texture_streaming.active=false` measures the
  scene without it.
