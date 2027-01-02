## `Mesh`

Two things live here: **meshes made from data** in a script (#2059, Unity's `Mesh`
class and `MeshFilter.sharedMesh`), and the per-renderer settings of an entity's
`MeshComponent` (#1714, Unity's *Mesh Renderer*).

| Function | Arguments | Returns |
|---|---|---|
| `Mesh.Create` | `(name, { positions, indices, normals?, uvs? })` | — defines or replaces the scene mesh `name`; a Lua error on bad data |
| `Mesh.DeleteAsset` | `(name [, { force = true }])` | an array of the entity ids it took the mesh off (empty when none); see *Deleting a scene mesh* below |
| `Mesh.GetAsset` | `(name)` | the mesh's data, in the table form `Create` takes; `nil` when there is none |
| `Mesh.GetForceMeshLod` | `(id)` | the generated level it is held to (*Level of detail*, below); `-1` = none |
| `Mesh.GetMaxDrawDistance` | `(id)` | the distance in metres past which a camera stops drawing it; `0` = unlimited |
| `Mesh.GetMeshLodBias` | `(id)` | what the preset's `mesh_lod_threshold` is multiplied by for it; `1` until set |
| `Mesh.GetMinScreenSize` | `(id)` | the screen-relative height (`0..1`) under which a camera stops drawing it; `0` = off |
| `Mesh.GetRayMesh` | `(id)` | the name you gave of the mesh rays hit in its place (*Ray mesh*, below), or `"None"`; `nil` with none, as for a plant given its shape by the engine, and without a Mesh |
| `Mesh.GetRayMeshColor` | `(id)` | its base colour, `r, g, b` (linear; `1, 1, 1` until set and without a Mesh) |
| `Mesh.GetSharedMesh` | `(id)` | what the entity's Mesh draws: a primitive's name (`"Box"`), a scene mesh's name, or a model reference (`path::sub_object`); `nil` without a Mesh |
| `Mesh.HasAsset` | `(name)` | whether the scene defines a mesh `name` |
| `Mesh.SetForceMeshLod` | `(id, level)` | — held to `[-1, 7]`; a whole number |
| `Mesh.SetMaxDrawDistance` | `(id, metres)` | — negative, NaN or infinite is `0` |
| `Mesh.SetMeshLodBias` | `(id, bias)` | — never below `0`; NaN or infinite is `1` |
| `Mesh.SetMinScreenSize` | `(id, height)` | — held to `[0, 1]`; NaN or infinite is `0` |
| `Mesh.SetRayMesh` | `(id, name?)` | — rays hit `name` in its place: a primitive (`"Sphere"`), a scene mesh or a model's `path::sub_object`; `"None"` keeps a plant out of the rays; `nil` or `""` sets nothing, and a plant takes the engine's shape |
| `Mesh.SetRayMeshColor` | `(id, r, g, b)` | — linear, each channel held to `[0, 1]`; a NaN or infinite one changes nothing |
| `Mesh.SetSharedMesh` | `(id, name)` | — the entity draws scene mesh `name` or the primitive `name` (adding a Mesh when it has none); a Lua error for an unknown name |

### Meshes made from data

`Mesh.Create(name, data)` puts a mesh in the open scene's **mesh library**, beside
its material library ([`Material.DefineAsset`](Material.md)); `Mesh.SetSharedMesh`
makes an entity draw it. That is how a game cuts an object in two, deforms a
surface, builds debris or a level piece from code. A drawn scene mesh is a mesh like
any other: lit, taking the entity's [`Material`](Material.md), casting and receiving
shadows ([`Light`](Light.md#cast-shadows)), culled like the rest.

- **The data is flat, 0-based arrays.** `positions` is x,y,z triples, `indices`
  lists triangles (three per face, counter-clockwise seen from the front, numbered
  from 0), `normals` (x,y,z triples) and `uvs` (u,v pairs) are optional and, when
  given, one per vertex. A vertex has no colour: that is the
  material's. Normals left out are computed, area-weighted (Unity's
  `RecalculateNormals`): a vertex shared by two faces gets a smooth normal, so give
  a hard edge its own vertices. UVs left out are all zero. Tangents are built from
  the UVs (MikkTSpace) as for every mesh, with a normal map's green up the image (v runs
  down it); there is no lightmap UV, so a static
  scene mesh reads light probes, not a baked lightmap. Bounds are always the
  vertices'.
- **Refusals are Lua errors**, naming the verb and the reason: a count that is not a
  whole number of triples (or pairs, or triangles), an index that is negative, not
  a whole number or past the last vertex, normals or UVs not one per vertex, a NaN
  or infinite value, and more than **1,048,576 vertices** or **6,291,456 indices**
  (2^20 vertices, two triangles each: past it a runaway loop fails with a message
  instead of allocating gigabytes). A refused call changes nothing. An empty mesh
  is allowed and draws nothing.
- **Names.** A name is not empty, holds no `::` (a model reference's separator)
  and is not a primitive's (`Box`, `Sphere`, `Plane`, `Cylinder`, `Capsule`, the
  lights), since `SetSharedMesh` reads that as the primitive, nor `None`, which
  `SetRayMesh` reads as no mesh.
- **Replacing is shared.** `Mesh.Create` on an existing name replaces it, and
  every entity drawing it redraws (Unity's shared mesh edited in place). The
  geometry is built once per change and they share one GPU upload, not one per
  frame or per entity; `SetSharedMesh` onto an existing mesh builds nothing and
  leaves the other entities drawing it untouched.
- **Saved with the scene.** In edit mode the library is saved in the scene file
  (`meshes`, left out while empty) and an entity saves only the name it draws.
  A loaded file is held to the same rules as `Create`: an entry with bad
  data or a bad name (an index past the last vertex, normals or UVs not one per
  vertex, a primitive's name) is dropped with a console warning naming it, and
  the entities drawing it draw nothing, as for a missing model. In Play, a
  mesh made or replaced is Play state: Stop puts the edit-mode library back. A
  `DontDestroyOnLoad` entity carries the mesh it draws into a loaded scene, unless
  that scene defines one of the same name, which it then draws.
- **Not in a prefab.** A scene mesh lives in its scene only, so saving or applying
  a prefab whose entities draw one is refused with the entity's name.
- **Colliders.** A [`Mesh` collider](Physics.md) on the entity (convex or not)
  builds from the scene mesh as from any Mesh, and follows a replace: in edit
  mode its box refits, and in Play the collider's shape is rebuilt in place on
  the next physics step (once per replace, not per frame), so a crate resting on
  a plank that is halved falls. That holds for a collider keeping a copy of a
  removed Mesh too. A collider that stops building from a scene mesh (the mesh
  deleted, the entity pointed at a primitive, the mesh replaced with an empty one)
  never keeps the old triangles: it is rebuilt from what the entity has now, and
  with nothing to build from it has no shape until it has triangles again. The
  simulation reads only this CPU data, never the GPU.
- **A prefab instance** whose part was pointed at a scene mesh (an override)
  keeps drawing it when the instance is rebuilt from its source.
- `SetSharedMesh` switches an entity between a primitive and a scene mesh; it keeps
  the Mesh's own settings (shadows, culling, level of detail, Scale In Lightmap, the ray mesh). A model's sub-mesh
  is placed with [`Scene.Instantiate`](Scene.md), not here.

```lua
-- A quad on the ground, then a tetrahedron with computed normals.
Mesh.Create("quad", {
  positions = { 0,0,0,  1,0,0,  1,0,-1,  0,0,-1 },
  indices   = { 0,1,2,  0,2,3 },
  uvs       = { 0,0,  1,0,  1,1,  0,1 },
})
local floor = Scene.CreateEntity("Floor")
Mesh.SetSharedMesh(floor, "quad")

Mesh.Create("tetra", {
  positions = { 0,0,0,  1,0,0,  0,0,-1,  0,1,0 },
  indices   = { 0,2,1,  0,1,3,  1,2,3,  2,0,3 },
})
local rock = Scene.CreateEntity("Rock", "Box")
Mesh.SetSharedMesh(rock, "tetra")
print(Mesh.GetSharedMesh(rock), #Mesh.GetAsset("tetra").positions) --> tetra 12
```

#### Deleting a scene mesh

`Mesh.DeleteAsset(name)` takes a mesh out of the library, by the rules
[`Material.DeleteAsset`](Material.md#deleting-a-material-asset) keeps. Its **users**
are the entities whose Mesh draws it and the Mesh colliders keeping a copy of it.
A mesh still in use is **refused**: the error names every user (`entity 3
"Plank"`, with `(instance of prefabs/crate.prefab)` for a prefab instance's
entity), and nothing changes. With `{ force = true }` each user lets go of it: an
entity drawing it loses its Mesh (Unity's *Mesh Filter* left with no mesh draws
nothing), a collider's kept copy is dropped, and the console warns which. A Mesh
collider left with nothing to build from has an empty box (a pick or a box query
no longer finds it) and, in Play, no shape. An
absent `name` is an error. The renderer frees the mesh's GPU buffers on its next
frame, so a game that makes one mesh per gib lets each go when the gib is gone.

```lua
Mesh.Create("gib", { positions = { 0,0,0, 1,0,0, 0,1,0 }, indices = { 0,1,2 } })
local gib = Scene.CreateEntity("Gib")
Mesh.SetSharedMesh(gib, "gib")
-- Mesh.DeleteAsset("gib") would refuse: the entity draws it.
local freed = Mesh.DeleteAsset("gib", { force = true })
print(#freed, Mesh.HasAsset("gib")) --> 1 false
```

### Ray mesh

Ray-traced light and reflections (the surface cache and SSR's *Mixed* tracing, [`Graphics`](Graphics.md))
hit no `Cutout` or `Transparent` material, no skinned mesh and none whose vertices move. A **ray mesh**
is a simple shape they hit in the mesh's place. Unreal's *Fallback Mesh* is the nearest thing; Unity has none.

**A plant has one with nothing set**, so a wood darkens and tints what is near it. A plant is a mesh most
of whose area bends in the wind (a surface shader with `plant_sway`) or is leaves: a `Cutout` material that
bends, or lets light through (`transmission` over 0). Ivy on a house is not most of it, and a chain-link fence
is no leaf: neither gets a shape.

- **The shape** is the one [`Editor.BakeRayMesh`](Editor.md#a-shape-for-rays-to-hit) makes, of the one mesh: a
  round crown of 80 triangles at 0.85 of the leaves' size, with a 12-triangle trunk when the same mesh holds the
  wood, in the leaves' average colour. Every copy of the mesh shares it, whatever it wears. It stands still, at
  every distance, and a mesh's leaves and trunk drawn as two meshes have a shape each.
- **Made by the engine**, when something first traces rays and again after the mesh or a material changes, on
  a thread: until it is ready rays pass the plant. Scene files hold nothing of it, and a later start reads it
  back (`cache/pipelines/plants/`).
- **In an `LODGroup`** only the finest level's meshes have one, and none do once any of the group's meshes
  names a ray mesh or `"None"`.
- **Yours wins:** `Mesh.SetRayMesh(id, "oak_shape")` is hit in its place, and `Mesh.SetRayMesh(id, "None")`
  leaves the plant out. Outside an `LODGroup` each mesh of a tree is its own: name one shape for the whole
  tree on one of them and `"None"` on the others. On a mesh that is no plant `"None"` changes nothing.
- Grass ([`GrassRenderer`](GrassRenderer.md)) has none, nor has a skinned mesh.

What you name yourself:

```lua
local tree = Scene.CreateEntity("Tree", "Sphere")
Mesh.SetRayMesh(tree, "Sphere")
Mesh.SetRayMeshColor(tree, 0.08, 0.2, 0.04)
print(Mesh.GetRayMesh(tree)) --> Sphere
```

- **Never drawn.** No camera, shadow map or bake sees it; only the rays above do. On screen the tree
  is as before, and a baked lightmap or probe still reads the mesh itself.
- **It replaces the whole mesh for rays**, its opaque materials included. An object of several meshes
  needs one on one of them only: the others are hit as before. While its name
  finds no triangles (a missing model is a console warning), rays treat the mesh as they always did, and a plant is not given the engine's shape.
- **It stands in the entity's space**, follows its transform, layer, Static and active state, comes and
  goes with a streamed piece, and stands still while the wind bends the leaves. A skinned mesh's
  stays at the entity's origin, whatever the pose. A `ShadowsOnly` mesh's
  only shadows what the other rays hit.
- **It is solid**, seen from outside only: a ray that starts inside it, at a leaf, passes out. Model it a
  little smaller than the crown, for the light that passes between the leaves; a trunk and a blob or
  two are enough, and every copy shares the one shape. [`Editor.BakeRayMesh`](Editor.md#a-shape-for-rays-to-hit)
  makes one.
- **Its look** is the one colour, all diffuse: no maps, shine or
  glow. The directional lights and the light probes around it light it, or the scene's ambient where no
  probes are baked: a lightmapped mesh's too, and never by the mesh's lightmap. Bake probes where the
  ambient is far from what the place shows, as in a dark hall.
- The scene and its prefabs save the name and the colour (`ray_mesh`, `ray_mesh_color` to
  [`Component`](Component.md)). A scene mesh named here is in use: `Mesh.DeleteAsset` refuses it, and a
  prefab cannot hold it.

### Level of detail

An imported mesh has simpler copies of its triangles, its **generated levels**
([`Assets`](Assets.md#generate-mesh-lods)), and each camera draws the simplest it cannot tell from the
full mesh, by the preset's `mesh_lod_threshold` ([`Graphics`](Graphics.md#quality-presets)). Two fields of
Unity's *Mesh Renderer* change that for one object:

- **Force Mesh LOD** (`force_mesh_lod`, Unity's `forceMeshLod`) holds it to one level, in every camera and in its
  shadow: `0` is the full mesh, `1` the first simpler copy, a number past the last one the last, and `-1`, the
  default, leaves the pick to each camera. It wins over the threshold, `0` (off) included.
- **Mesh LOD Bias** (`mesh_lod_bias`, for Unity's `meshLodSelectionBias`) multiplies the threshold for it: `2` lets it
  stray twice as far on screen, `0.5` half as far, `0` draws it in full. Unity's adds to the level instead.

Neither does anything to a mesh with no generated levels (a primitive, one made in a script, one whose
shader moves its vertices). Light bakes, reflection probes, rays and physics read the full mesh whatever
they say. An [`LODGroup`](LODGroup.md) still picks which mesh is shown. Without a Mesh the getters return the
defaults and the setters do nothing. They are saved with the scene and its prefabs when set, `Component.Set` takes
them, and the Inspector's Mesh card shows them. `Camera.SetViewMode(id, "LodLevel")` ([`Camera`](Camera.md)) colours each object by its level.

```lua
local statue = Scene.FindEntityByName("Statue")
if statue then
  Mesh.SetMeshLodBias(statue, 0.5)  -- a hero prop: finer than the rest
  Mesh.SetForceMeshLod(statue, 2)   -- look at its second level
  Mesh.SetForceMeshLod(statue, -1)  -- and back
end
```

### Small-object cull

The **small-object cull** settings are per renderer too: a prop that is
too far away, or too small on screen, is not drawn. A 20 cm can on a shelf across
a 50 m hall covers a few pixels: drawing it costs a draw, its shadow and its
lighting, and shows nothing. Both settings are off by default, so a scene that sets
neither draws exactly what it drew before.

Without a Mesh, getters return `0` and setters do nothing. The same fields are
`max_draw_distance` and `min_screen_size` to `Component.Get` / `Component.Set(id,
"Mesh", { … })` ([`Component`](Component.md)), the Inspector's Mesh card shows them,
and the scene and its prefabs save them when set.

**Max Draw Distance** is Unreal's: measured from the camera to the centre of the
mesh's world bounds. **Min Screen Size** is the measure Unity's `LODGroup` picks
levels by ([`LODGroup`](LODGroup.md)), and so the same value as its *Culled*
share: the mesh's size over the height the view spans at that distance,
`size / (2 · distance · tan(fov / 2))`; an orthographic camera measures
`size / (2 · half-height)` at any distance. The size is fixed per mesh, as a
group's is: the largest extent of its local bounds times its transform's largest
axis scale, so rotating it never changes the verdict (a skinned mesh is sized by
its bind pose, not by the pose it is animated into). A mesh past either is culled;
with both set, whichever culls first.

- **Per camera, per frame.** Each camera measures from itself: the main view, a
  stacked camera, a render-texture camera. Whether a mesh was culled is the
  renderer's and is not readable from scripts: the simulation never depends on it.
  A culled mesh still collides, animates and runs its scripts.
- **Shadows go with the prop, as the main camera sees it.** Shadow maps are drawn
  once per frame, measured from the **main (base) camera**, never the light: a prop
  that camera culls casts nothing, and one it draws keeps its shadow, so the shadow
  never pops on its own. Another camera (a stacked one, a render-texture CCTV
  screen) has its own verdict for the prop but shares those shadows, so it can
  show a prop the main camera culled, with no shadow under it. A Static
  mesh with either setting is kept in the sun's cached cascades while the main
  camera shows it, and the patch it stands in is drawn again on the frame that
  camera's verdict changes. A lamp's cached atlas tiles never hold it: there it
  casts every frame. Turning a setting on or off re-bakes both. A `ShadowsOnly` mesh (no camera draws it,
  [`Light`](Light.md#cast-shadows)) is measured the same way for its shadow.
- **LODGroup.** A level its group hides is skipped before this test; a level the
  group shows is still culled by its own renderer's settings, whichever culls
  first. When any renderer of a group sets either, **every** renderer of that
  group casts at the level the main camera shows, Static or not: other Static
  groups are baked at LOD0 only, so a group split between the two would leave
  a level with no shadow, or with two.
- **Bakes see everything.** Light-probe, reflection-probe and lightmap captures
  cull nothing by these settings: a probe on the far side of a prop still sees it.
- **The cost.** The test runs only on meshes the frustum kept: a branch with both
  settings off, a distance and a division with one on, nothing for what the
  frustum culled. A culled mesh is never drawn, in a camera view or a shadow map,
  but a shadow pass still gathers it each frame to test it (its material runs
  and one entry per run; a skinned one uploads no bone palette), except a Static
  one under the sun, tested by a distance when the camera moves. A prop pops in
  and out at the threshold; there is no fade.

`Debug.Stats()` counts it per frame ([`Debug`](Debug.md)): `cull_tested`,
`culled_entities` and `size_culled_entities` over the camera views, and
`shadow_cull_tested`, `shadow_frustum_culled` and `shadow_size_culled` over the
shadow views.

```lua
-- A can on a shelf: gone past 30 m, or under 2% of the screen.
local can = Scene.CreateEntity("Can", "Cylinder")
Mesh.SetMaxDrawDistance(can, 30)
Mesh.SetMinScreenSize(can, 0.02)
print(Mesh.GetMaxDrawDistance(can)) --> 30.0
```

The values are stored as 32-bit floats, so `Mesh.GetMinScreenSize(can)` reads back
`0.019999999552965`, not `0.02`: compare with a tolerance, never with `==`.
