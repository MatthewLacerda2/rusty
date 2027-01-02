## `Assets`

**A model brings vertices and triangles, UVs, its rig, weights and clips, and names; what it looks
like is a material's job.** Its colours, factors and textures are not imported: each material slot
holds the material's name and wears the project's material of that name
([`Material`](Material.md#material-slots), *Material slots*). Cameras and lights are not
imported either.

The project's importable assets — the "see what I can place" half of authoring.
`Assets.Manifest()` (alias `Assets.List()`) walks the open project's `assets/` folder, imports
every model file (`.gltf`/`.glb`/`.obj`/`.fbx`/`.blend`; an `.fbx` or a `.blend` is read through the glTF it
is converted to and cached in `assets/generated/imported/`, which the walk skips), and returns a structured catalogue of the
addressable sub-objects inside each file plus their footprint (so the agent can lay
things out without overlap) and material count. Unlike the rest of the surface,
this returns a Lua **table** (not a scalar triple): the result is nested data.

Each `subObject`'s `reference` is the canonical `path::sub_object` string and
round-trips with `AssetRef` / `import_sub_mesh`, so it can be handed straight to the
mesh-instantiation path to place exactly what the manifest names. A sub-object name
may hold `::` (the reference splits on its first `::`); a file whose path holds `::`
can't be referenced, so it is skipped with a warning naming why (rusty's rule; see
`Scene.Instantiate` in [`Scene`](Scene.md)). Files that fail to import are skipped; a missing root yields an empty list. Output is deterministic
(files sorted by path, sub-objects in source order). During Play nothing is converted
(#1253), so an `.fbx` or a `.blend` is listed from its last import: the one made as Play began, or
before a source changed during Play. An exported project (`make export`, #1267)
has the cache but not the sources, so it lists no `.fbx` or `.blend`; instancing
one by its source path still works.

| Function | Signature | Returns |
|---|---|---|
| `Assets.Manifest` | `()` | array of asset tables (see shape below) |
| `Assets.List` | `()` | alias for `Assets.Manifest` |
| `Assets.Refresh` | `()` | `{ converted = { wavPath, ... }, skipped = { { path, reason }, ... }, compressed, failed = { path, ... } }` — imports what arrived (below); models and images wait for Stop |
| `Assets.GetLightmapUVSettings` | `(path)` | `{ generate, hardAngle, packMargin }` — a model's Generate Lightmap UVs setting (below) |
| `Assets.SetLightmapUVSettings` | `(path, { generate?, hardAngle?, packMargin? })` | how many of the scene's meshes it re-imported |
| `Assets.GetModelImportSettings` | `(path)` | `{ scaleFactor, colliders, generateMeshLods }` — a model's Scale Factor, its sub-objects' mesh colliders and its Generate Mesh LODs box (below) |
| `Assets.SetModelImportSettings` | `(path, { scaleFactor?, colliders?, generateMeshLods? })` | how many of the scene's meshes it re-imported |
| `Assets.GetHumanoid` | `(path)` | `{ bones = { Hips = name, ... }, clipsFrom = { path, ... }, problems = { text, ... } }` — a model's humanoid map, resolved (below) |
| `Assets.SetHumanoid` | `(path, { bones?, clipsFrom? })` | how many of the scene's meshes took new clips |
| `Assets.GetTextureImportSettings` | `(path)` | `{ wrapMode, filterMode, generateMipmaps, textureType, sRGB, compression, maxSize, maxSizeChosen, streamMipmaps }` — an image's import settings (below) |
| `Assets.SetTextureImportSettings` | `(path, { wrapMode?, filterMode?, generateMipmaps?, textureType?, sRGB?, compression?, maxSize?, maxSizeChosen?, streamMipmaps? })` | nothing |

Returned shape (Lua, 1-indexed arrays):

```lua
{
  {
    path = "assets/models/crates.glb",
    materialCount = 2,            -- materials in the file's shared table
    subObjects = {
      {
        id = "Sedan",
        reference = "assets/models/crates.glb::Sedan",  -- round-trips with AssetRef
        materialCount = 1,         -- distinct materials its runs use (0 when none)
        size = { x = 4.2, y = 1.5, z = 1.8 },            -- AABB extent (max - min)
        min  = { x = -2.1, y = 0.0, z = -0.9 },          -- absent if the mesh is empty
        max  = { x =  2.1, y = 1.5, z =  0.9 },
      },
    },
  },
}
```

### `Assets.Refresh`

Unity's `AssetDatabase.Refresh()`: import whatever arrived in the project's `assets/` tree since
the last look. Today that is audio: every `.mp3` anywhere under `assets/` is decoded
once, its encoder delay and padding trimmed, written as a 16-bit PCM `.wav` beside it
(same name, same channels and sample rate), and the `.mp3` is removed, so a built game
carries WAV, never MP3. OGG is never converted. The same refresh runs whenever a project
is opened to author it (the editor, an agent session, a `play` run, `make export`) and
whenever the editor's window regains focus; the shipped player, which boots read-only,
never runs it. An `.mp3` with a damaged packet is kept, not converted (`skipped`, reason
`damaged: …`), so the source is never lost. `make export` fails on an `.mp3` the refresh can't convert, and warns of one
left because a `.wav` of its name already exists (that `.wav` ships; no `.mp3` does). It
also fails on a shipped scene whose lightmaps are missing or out of date
(`docs/api/Lighting.md`, *Exporting checks every scene it ships*). Each
conversion is logged; call it yourself after writing or copying an `.mp3` into the project.

It also brings every converted model (`.fbx`, `.blend`) up to date, imports every
model so what its import derives (the tangents it lacks, the generated lightmap UVs,
the clusters of a big mesh, its [levels of detail](#generate-mesh-lods)) is kept in the import cache (`<path>.cooked.glb`, read
by every later load instead of computed again, made again when the model or a
setting that shapes it changes; each model is read as a load reads it, so a cooked
file a load would refuse is made again and one it takes is left as it is, never
cooked; a model outside the open project keeps none), and makes every image's compressed copy current (see `compression`, below), returning how many images
it compressed in `compressed`; each model or image that fails (it does not decode,
say) is warned of in the console and listed in `failed` by path, and such an image
draws uncompressed. It waits for them, on any build, and writes the import cache into
the project (a first run on a large project encodes for minutes): the way to import
from a script or a session in edit mode. `make import PROJECT=<dir>` does the models and
images (not the audio) from the command line, and stops on a model that fails before
compressing any image. A headless `play` or `bench-scenes` run never
compresses an image itself, so on a project the editor never opened it draws them
uncompressed until this has run. During Play it still imports audio, as Unity's
`AssetDatabase.Refresh` imports in Play, but converts no model and compresses no
image (`compressed` is `0`, `failed` empty): they wait for Stop.

An MP3 is left in place, and listed in `skipped` with the reason, when its `.wav`
sibling already exists (a refresh never overwrites a file) or when it does not decode
(a file still being copied in; the next refresh retries it). An `AudioSource` or
`PlayAt` that still names `foo.mp3` after conversion plays `foo.wav`.

```lua no-run
local r = Assets.Refresh()
for _, wav in ipairs(r.converted) do print("imported " .. wav) end
for _, s in ipairs(r.skipped) do print(s.path .. ": " .. s.reason) end
```

### Model import settings

Unity's model-import **Scale Factor** (#1398), and the model inspector's *Scale Factor*
drag: one uniform scale, stored per model in the `<file>.meta` sidecar (default `1`), that
the importer applies to the model's data itself — its vertices, its skeleton's bind pose
and its animations' translation keys. Everything downstream sees the scaled model: the
mesh, its mesh collider, a nav bake, the lightmap unwrap, `Assets.Manifest()`'s footprint
and the bone GameObjects. Use it for a model authored at the wrong unit (centimetres, say);
an `.fbx` file's own unit is already converted on import, so this is the per-model
override on top. It is not the entity's `Transform` scale, which stays `1`.

`SetModelImportSettings` changes only the keys it is given (an unknown key, or an unknown key inside a `colliders` entry, is an error that writes nothing), writes the sidecar, and
re-imports every mesh in the open scene instanced from that model, a skinned one with its
bones moved to the scaled rest pose (a bone moved off its rest pose keeps its pose) — the
same verb the inspector's drag runs. `scaleFactor` must be finite: a NaN or infinite one
changes nothing, and one at or below `0.0001` is floored there. A factor the sidecar
already holds (or none given) changes nothing either: no write, no re-import.

An LODGroup over those meshes has its `size` scaled with them, as a convenience for the
open scene: a size still at its LOD0 meshes' extent follows the new extent, one set by
hand is scaled by as much. The size is an authored, saved value, as Unity's LODGroup
size is, so another scene's groups keep theirs (Unity's *Recalculate Bounds* is the
manual step there too).

A whole model already spawned (`Scene.Instantiate(modelPath)`, one child per node) is a
linked instance of the model (#1637), so it is rebuilt from the scaled import: its parts'
offsets scale with the meshes, in the open scene at once and in every other scene when it
loads, and a part moved by hand keeps its own place (an override). A changed source file
reaches it the same way.

`colliders` (#1960) is the model inspector's sub-object rows: `{ [subObject] = { kind,
mesh } }`, `kind` `"TriMesh"` (the default) or `"Convex"`, and `mesh` the sub-object of
the same file whose geometry builds the collider, `nil` for its own (`Physics.md`,
*Collision mesh*). A sub-object with no entry gets no collider. `SetModelImportSettings`
changes only the sub-objects it names (`[subObject] = false` removes one's collider) and
writes the sidecar once every key it was given has validated, so a failing call writes
nothing. Like the inspector's rows, `colliders` takes effect at the next spawn of the
model, not on what the scene already holds, except that a call that also changes
`scaleFactor` rebuilds the scene's whole-model instances at once, with the new
colliders. A `mesh` naming its own sub-object means its own mesh; an unknown `kind` is
an error, and so are collision meshes that would name each other (`"A"` built from `B`
and `B` from `A`), since neither would be drawn. A hand-edited sidecar holding such a
loop reads each of them as its own mesh, with one console warning.

```lua no-run
Assets.SetModelImportSettings("project/models/crate_cm.glb", { scaleFactor = 0.01 })
print(Assets.GetModelImportSettings("project/models/crate_cm.glb").scaleFactor)  -- 0.0099999997764826: an f32
```

### Models made to break

A vase or a crate that breaks is one file holding the whole and its pieces, told apart by
their **object names** (in Blender, the names in the Outliner):

| Object name | What it is |
|---|---|
| `Vase` | the whole model |
| `Vase_BREAK0`, `Vase_BREAK1`, … | what it breaks into, each **modelled in place**: where it sits inside the whole |

In Blender: model `Vase`, cut a copy of it into closed, convex parts (the bundled *Cell
Fracture* extension does it), leave each part where it is, name the parts `Vase_BREAK0`,
`Vase_BREAK1`, …, and export them together with `Vase`, or import the `.blend` itself. A
part may sit beside `Vase` or be parented to it. The numbers need only be digits; `_break`
works too, and so does Blender's duplicate suffix (the pieces of `Vase.001` are
`Vase_BREAK0.001`, …). The rule reads the object's name in every format the importer takes,
as `_LOD<n>` is read.

It imports as one `Vase`, the whole with its mesh, material slots and a collider (a
convex one, on the finest level of detail, unless the import settings give it another),
and one child for each piece, **inactive**, with its own mesh and material slots, a convex
collider and a `Rigidbody` whose mass is the piece's share, by volume, of the default
body's mass (1 kg split by the pieces' volumes, no piece under 0.01 kg). Placing the model (`Scene.Instantiate(path)`,
`Scene.Instantiate(path .. "::Vase")`, the editor, a prefab) brings the pieces; a reference
to one piece (`path .. "::Vase_BREAK0"`) brings that piece alone.

- The whole may have levels of detail (`Vase_LOD0`, `Vase_LOD1` beside `Vase_BREAK0`):
  the pieces then hang from the `LODGroup`. A name with both (`Vase_LOD1_BREAK0`) is not
  supported: the console says so and it imports as a plain object.
- Changing the model's Scale Factor moves a placed whole's pieces with it: in the open scene
  at once, and in a scene or `.prefab` saved at another factor when it is next loaded.
- Pieces with no whole import as separate objects, and the console names what is missing.
- A piece's volume is read from its triangles, so model each one closed.

The whole carries a [`Breakable`](Breakable.md) from import, so a hit breaks it with nothing
scripted; an instance or a scene that takes the component off keeps it off.

`tools/breaker/break.py`, in the engine's repository, makes such a model (a `.glb`) from a
box, sphere or cylinder, or from a closed convex `.obj`, `.glb` or `.gltf`, the same bytes
for the same `--seed`; an open or concave model is refused with the reason:

```text
python3 tools/breaker/break.py cylinder -o vase.glb --name Vase --radius 0.15 --height 0.45 --pieces 10
```

### Humanoid retargeting

Godot 4's `BoneMap` and Unity's Humanoid avatar, in a simpler form (#1747): rigs of
different heights and proportions with the same humanoid layout share one set of
clips. Each model's `<file>.meta` sidecar may carry a `humanoid` entry:

- `bones` — the canonical humanoid bones (Unity's names: `Hips`, `Spine`, `Chest`,
  `UpperChest`, `Neck`, `Head`, `Left`/`Right` + `Shoulder`, `UpperArm`, `LowerArm`,
  `Hand`, `UpperLeg`, `LowerLeg`, `Foot`, `Toes`) mapped to the model's own bone names.
  A bone it doesn't name is guessed from common spellings (`mixamorig:LeftUpLeg`,
  `thigh.L`, `forearm_r`, `LeftHand`); what neither finds is left unmapped, and the
  import says so once in the console (a required bone missing, an explicit name not in
  the skeleton).
- `clipsFrom` — model files (project-relative, as references are) whose clips are
  retargeted onto this model when it imports and added to its clips, in order. A clip
  whose name the model already has (its own, or an earlier source's) is skipped with a
  warning; a source that can't be read or has no animated skeleton is warned of.

A source lends from its first skinned mesh with clips. A **rig-only** source, an animated
armature with no skinned mesh (Mixamo's *Without Skin* FBX, one per clip), lends too, as
Unity's model importer reads animation from a rig-only FBX: its skeleton is every node
under the topmost nodes its clips key, at their rest pose, and its own sidecar's `bones`
(or the guess, `mixamorig:` names included) maps it. One whose map shares no humanoid bone
with the target lends nothing, said once in the console with its file. A borrowed clip
whose name is a **generic take**, exactly `mixamo.com`, `Take 001` or Blender's default
`Animation` (case counts), is named after its source file's stem, as Unity names a take:
so `run.fbx` and `jump.fbx`, both `mixamo.com` inside, lend `run` and `jump`, and neither
is skipped as a repeat. A source's other clip names, and the model's own clips, keep theirs.

```lua no-run
-- Two Mixamo "Without Skin" downloads, each one take named "mixamo.com".
Assets.SetHumanoid("assets/models/robot.glb", {
  clipsFrom = { "assets/anims/run.fbx", "assets/anims/jump.fbx" },
})
-- The robot now has its own clips, then "run" and "jump".
```

The retarget happens once per import and is cached with it, so a borrowed clip is an
ordinary clip of the model: blend trees, layers, avatar masks, IK and root motion see it
like any other, and a clip on its own rig is never touched. Rotations transfer in
rest-relative space (Godot's rest-fixer composition): each bone's turn away from its rest
is given to the mapped bone, so differing bone axes and rest poses carry the motion. Both
rigs are read in their **body frame**: model space (an `Armature` node's rotation and
scale undone, so a Blender export that is Z-up and in centimetres reads like a native
glTF), turned so the body faces +Z (from where its left leg, arm or shoulder sits against
the right one), as Unity's Humanoid normalises. So rigs exported differently, or facing
opposite ways, take the same walk forward. Translations are dropped (the target's bone
lengths hold) except the hips', whose offset from rest is scaled by the target over source
hip height (each rig's hips above its model origin), so a 20 % taller rig's feet stay on
the ground and its hips travel 20 % farther. Scale keys are dropped. A borrowed clip keeps
its source's duration, so wrap, phase and events land where they do on the source; a
source none of whose humanoid bones maps onto the target lends no clip, said once in the
console.

Not handled:
- fingers, twist bones, and A-pose vs T-pose correction beyond the rest-relative transfer;
- a turn on a source bone the map leaves out (an animated `Spine2` when only `Spine` and
  `Chest` are mapped);
- travel keyed on a joint **above** the source's hips (a UE-style `root -> pelvis`): only
  the hips' offset is carried, so the clip plays in place on every rig that borrows it.
  The import says so in the console; key the travel on the hips instead;
- a chain of borrowing: a source's own borrowed clips do not pass on, so with B borrowing
  from A and C from B, C gets B's own clips and not A's. Name A in C's `clipsFrom` too.

**Cost.** The retarget runs once per import, and the clip it makes is sampled by the same
code as an own clip, so playing it costs per tick what an own clip of that size costs.
What it holds is not shared: like an own clip, every skinned mesh instanced from the
model holds its own copy of the model's clips (each `Mesh` clones them), so 40 clips on
100 enemies are 100 copies. And each borrowing model imports its source in full (the
source's whole file, not only its clips) when it imports, as `Assets.Manifest` does on
each call, with the warnings again each time; a rig-only source's file is read once more
for its skeleton. Measured in release on a primitive 11-bone rig (#1747),
40 clips of 30 keys a bone: retargeting all 40 takes about 0.2 ms; one copy of them holds
about 280 KB of keys, so 100 enemies hold about 27 MB, and cloning them into 100 meshes
takes about 12 ms. A 22-bone humanoid is about twice each.

A mask or `Animator.SetRootBone` names the **target** rig's bones: the clip is keyed on
them. A source rig's bone name there is simply not in the skeleton (a mask ignores it,
`SetRootBone` warns). Root motion reads the target's root bone, so it follows the
scaled hips when that bone is the mapped `Hips`; a root bone above the hips that the
map doesn't cover is not driven by a borrowed clip. On a Z-up Blender export (an
`Armature` node turned and scaled above the mesh) root motion is measured in the
model's Y-up space, so own and borrowed clips travel in metres alike (#1822).

An explicit `bones` entry takes its joint from whichever bone a guess gave it to: that
bone is guessed again over the joints left, and the problem list says so (`'leg.L'` named
`LeftUpperLeg` frees the shin guess for `shin.L`). Two entries naming one joint are a
problem too.

`GetHumanoid` returns the map as resolved on the model's first skinned mesh (overrides
and guesses together), the sources, and what resolving found wrong. `SetHumanoid`
changes only the keys it is given, and refuses any other key by name (a `GetHumanoid` table's `problems` is accepted and ignored): each `bones` entry sets its canonical bone (`""`
unmaps it, `false` returns it to the guess), and `clipsFrom` replaces the list. It
writes the sidecar and gives every skinned mesh in the open scene whose clips it shapes
(instanced from that model, or from a model borrowing from it) its re-imported clips;
its bones and rig are left as they are. Editing the sidecar by hand works too: the next
import reads it. A source model re-written while the scene is open (a re-export, a
re-conversion) re-imports the models borrowing from it as well, as its own instances do.

```lua no-run
Assets.SetHumanoid("assets/models/brute.glb", {
  clipsFrom = { "assets/models/grunt.glb" },
  bones = { Hips = "pelvis_main" },
})
print(Assets.GetHumanoid("assets/models/brute.glb").bones.LeftFoot)
```

### What a mesh's glTF carries in

Positions, normals, tangents (generated when absent, in the same handedness as a file's own:
see `Material.SetNormalMap`), the first UV set for textures, the
second (`TEXCOORD_1`) for lightmaps, and the first set of joints and weights. Further UV and joint
sets are not read, nor are vertex colours (`COLOR_0`) and shape keys (morph targets): a colour is a
material's job ([`Material`](Material.md)). A `.blend`'s mesh with shape keys comes in as its basis
shape, its modifiers applied, whatever the keys are set to.

### What a material's `extras` says

A `.gltf` or `.glb` material may say what it is, in glTF's `extras`
([`Material.GetSurfaces`](Material.md#what-each-slot-is-and-how-big-its-parts-are) reads it):

```json
{"name": "CityGen_facade_brick", "extras": {"surface": "brick", "part_m": 0.06}}
```

- `surface`: a name of letters, digits, `_` and `-`, up to 64 of them. The engine keeps
  any such name; what it looks like is the game's choice, made in a style file
  ([`Material.ApplyStyle`](Material.md#texturing-a-whole-model-from-a-style-materialapplystyle)).
- `part_m`: the real width of the material's parts in metres, above 0. Write it only
  where the mesh misleads (a railing drawn as one sheet, a pipe).

Other keys are not read. A value that does not fit is left out, with one console warning
naming the file and the material; the model still imports. Neither a `.blend`'s nor an
`.fbx`'s custom properties are carried: export a `.glb` for these
(Blender's glTF exporter, *Include → Custom Properties*).

### Generate Mesh LODs

Unity 6.2's model-import checkbox of the same name, and the model inspector's **Generate Mesh
LODs** box: the importer makes up to 7 simpler copies of each mesh's triangles, over the same
vertices, each about half the last. `SetModelImportSettings(path, { generateMeshLods = false })`
turns it off for a model and re-imports its meshes in the open scene, a skinned one with its rig
and its pose left as they are. It is on for every model, stored in the `<file>.meta` sidecar.

**Each camera draws an object at the simplest level it cannot tell from the full mesh**: the last
one whose distance from the full mesh covers no more than the quality preset's
`mesh_lod_threshold` in pixels on its screen ([`Graphics`](Graphics.md#quality-presets)).
Shadows, rays and reflection probe captures use the full mesh.

- Each level knows how far, in metres, the full mesh strays from it. Normals, UVs and, on a
  skinned mesh, its joints steer which triangles go, so a hard edge, a UV seam and the loops
  of an elbow are kept; they are not in that distance.
  So a flat mesh, whose levels all lie at 0, is held to its triangles' size instead: a level counts
  as at least a twentieth of its mean edge away.
- **A polished surface is held to more**: each level also knows how far it turns the mesh's normals,
  and on a material with a `roughness` under `0.2` that may move a reflection by no more than the
  threshold either, at any distance. So a curved mirror or chrome mostly draws in full. A roughness
  map is not read: the material's own number decides.
- A mesh whose shader moves its vertices (wind, waves) draws in full, and so does one whose bounds
  a camera stands in.
- An [`LODGroup`](LODGroup.md) picks which mesh is shown, and this its level.
- A mesh under 256 triangles gets none. The list ends before a level of fewer than 64
  triangles, or one that saves less than a fifth.
- **A separate part keeps its shape or goes whole.** Parts are what shares no vertex position, and
  none is thinned into a spike. Where thinning alone cannot halve the triangles (a row of seats, a
  façade's window frames, foliage), the level leaves out whole parts, and a part left out stays out
  of every coarser level. The ones whose loss shows least go first: a stud on a wall long before a
  post standing free.
- **What a missing part counts as, in the level's distance:** how far any of its surface lies from
  what is left, the middle of a pane in its frame too, and never less than half the width it
  showed, so a poster flat on a wall goes when it is about two thresholds wide on screen. Many
  small parts close together (leaves) do thin out as they go: turn the box off for a model
  that must keep its density.
- On a skinned mesh that is measured in the bind pose, and only to parts moved by the same bone: a
  part alone on its bone is never left out.
- A mesh a script or the editor builds gets none.
- Physics, navigation, sound, rays, light bakes and picking read the full mesh, so the box
  puts no bake out of date.

### Generate Lightmap UVs

Unity's model-import checkbox of the same name (#831), and the model inspector's
**Generate Lightmap UVs** box: the importer unwraps a non-overlapping second UV set, so
a mesh exported without one (no glTF `TEXCOORD_1`) still gets a lightmap from
[`Lighting.BakeLightmaps()`](Lighting.md#lightmaps). It is stored per model in the
`<file>.meta` sidecar, off by default as in Unity. When on, the generated unwrap
**replaces** an authored `TEXCOORD_1`; when off, an authored one is used as-is.

- `generate` — the checkbox.
- `hardAngle` — degrees, 0–180, default `88`: faces meeting at a sharper angle than this
  are split into separate charts (Unity's *Hard Angle*).
- `packMargin` — texels between charts, 1–64, default `4`, measured at the bake's default
  `texelsPerUnit` (8), so it holds whatever the mesh's size; a bake at a higher
  resolution gets proportionally more (Unity's *Pack Margin*).

`SetLightmapUVSettings` changes only the keys it is given (each clamped to its range), and an unknown key is an error naming the known ones, with nothing written,
writes the sidecar, and re-imports every mesh in the open scene instanced from that
model, so the change shows at once — the same verb the inspector's box runs. A file
with no sidecar yet gets one. Skinned meshes are never unwrapped (they are never
lightmapped). The unwrap is deterministic: the same mesh and settings always give the
same UVs, so a bake stays byte-identical across machines. It is made once, at the
first import, and kept in the import cache's cooked file with the rest of what the
import derives (`Assets.Refresh`, above); a load that reads it gets the same UVs a
fresh unwrap gives, so a baked lightmap still fits.

```lua no-run
Assets.SetLightmapUVSettings("project/levels/warehouse.glb", { generate = true })
print(Assets.GetLightmapUVSettings("project/levels/warehouse.glb").hardAngle)  -- 88
Lighting.BakeLightmaps()
```

### Texture import settings

Unity's Texture Import Settings (#1323), and the image inspector's **Texture Import
Settings** card: how a texture is sampled, compressed and sized, stored per image in its `<file>.meta`
sidecar. Each material map (albedo, metallic, roughness, normal, emissive, a
shader's `mask`) samples through its own texture's settings, and so do particle and
ribbon textures. A UI Image takes its texture's filter and mips but always clamps,
as Unity imports a UI sprite, so its edge never bleeds the opposite side into its
border (a `Point` image draws crisp pixel art). An image is a `.png`, `.tga`, `.jpg`/`.jpeg`,
or a float image (`.hdr`, `.exr`: *HDR images*, below). Decals do not: a decal's maps are copied into the one decal atlas, which
always builds a full mip chain and samples every decal through one trilinear,
clamped sampler.

- `wrapMode` — how UVs outside 0–1 read it: `"Repeat"` (tile, the default),
  `"Clamp"` (stretch the edge texels) or `"Mirror"` (tile, flipping every other copy).
  Unity's `MirrorOnce` is left out: the GPU layer has no such mode.
- `filterMode` — `"Point"` (nearest texel, pixelated), `"Bilinear"` (smooth within a
  mip, snapping between mips) or `"Trilinear"` (smooth between mips too, and
  anisotropic; the default).
- `generateMipmaps` — upload a full mip chain (on by default, as in Unity). Off, only
  the full-size image is uploaded, so a tiled surface far away shimmers.

- `textureType` — what the texels hold (#1574), Unity's *Texture Type*; it picks the
  compressed format, so the import can make it before anything draws:

  | type | format | for |
  |---|---|---|
  | `"Default"` | BC7 (a byte a texel), alpha kept, mips averaged in linear light (raw with `sRGB` off) | colour, packed data (glTF's occlusion-roughness-metallic, with `sRGB` off) |
  | `"NormalMap"` | BC5 (a byte a texel): x and y; the shader rebuilds z. A 16-bit file (`Texture.Bake`'s `normal16`) is never compressed: it uploads as half floats (`Rgba16Float`, eight bytes a texel) holding x, y and z signed, where half floats are finest near flat: up to a tilt of about 3.5° (a slope of 1/16) they keep every step the file holds (0.0017°); x and y then step coarser as they grow, 2^-12 below 0.5 and 2^-11 above it, which turns the normal by 0.014° at a tilt of 15°, 0.040° at 45°, 0.056° at 60° and 0.16° at 80°, where 8 bits (and BC5) step every 0.45° near flat | tangent-space normal maps |
  | `"Default"`, a float image | BC6H (a byte a texel): linear RGB in half floats, no alpha, mips averaged in linear light; `sRGB` changes nothing | radiance above 1: an emissive map, a panorama |
  | `"SingleChannel"` | BC4 (half a byte): red only | roughness, metallic, masks, height maps |

  Assigning a `"Default"` image to a material's normal slot (`Material.SetNormalMap`,
  a material document, a maps recipe, the inspector) sets it to `"NormalMap"` and
  says so in the console, Unity's *Fix now* done for you; never during Play. One
  assigned to its height slot (`Material.SetHeightMap`, and the same paths) or as
  a detail mask (`Material.SetDetailMask`) is set to `"SingleChannel"` the same
  way, since the parallax march and the detail layer read its red. A
  `"Default"` texture is sampled as sRGB colour in a colour slot and raw in a data
  slot. A texture drawn in a slot its type cannot serve (a normal map as albedo, a
  single-channel map as colour) is uploaded uncompressed for that use, with one
  console warning, so it never loses a channel. A 16-bit file stays 16-bit only as a
  `"NormalMap"`: a `"Default"` one in a normal slot (assigned during Play, before
  its type is fixed) reads at 8 bits, as every `"Default"` texture does. A 16-bit
  normal map reaches every normal slot at 16 bits, even when another slot (a detail
  map, read at 8 bits) loaded the file first.
- `sRGB` — Unity's *sRGB (Color Texture)*, read for a `"Default"` texture only (the
  inspector shows it then): on (the default), its texels are sRGB colour, mips and
  a `maxSize` downscale average in linear light; off, they are data stored raw (a
  packed metallic/roughness map), averaged and sampled as stored even in a colour
  slot. Assigning a `"Default"` image to a material's metallic or roughness slot
  (`Material.SetMetallicMap`/`SetRoughnessMap`, a material document, a maps recipe,
  the inspector, a model's import) turns it off and says so in the console; never
  during Play. `"NormalMap"` and `"SingleChannel"` are always data.
- `compression` — how it is block-compressed on the GPU (#1574), Unity's
  *Compression*: `"None"` (RGBA8, four bytes a texel; a float image as half floats, eight), `"Normal"` (the default) or
  `"HighQuality"`, which encodes BC7 and BC6H slower and closer to the source. Unity's
  `Normal` picks BC1 (half a byte) for an opaque colour map; rusty does not, because
  the pure-Rust BC1 encoders flatten a block of two contrasting colours (red beside
  blue) to one. The blocks and every mip are made at import, never at a draw, into
  the project's import cache (`assets/generated/imported/<path>.bctex`; a
  `"NormalMap"` copy also keeps how much each mip level's normals spread, which BC5's
  two channels cannot, for the renderer's specular AA, #1702), and made
  again only when the image, its type, `sRGB`, compression, max size or mipmaps, or
  the encoder change. A copy whose image is gone, or is a 16-bit normal map, is
  deleted by the next refresh (#1694). A baked lightmap page (a file in a scene's `<scene>.lightmaps/` folder) is
  not imported at all: the bake writes the page the renderer loads. The editor makes them in the background when an image is added,
  its settings change or the project opens (the console says each one); entering
  Play waits for any still stale, as it waits for models; an export makes and ships
  them. The standalone player and the `play` harness never encode on their own:
  they play from the copies the editor, an export or `Assets.Refresh()` (in edit
  mode) made. An image that fails to import is warned of and draws, and ships,
  uncompressed. Until its copy is made, a texture draws
  uncompressed. Encoding BC7 is slow, a few seconds for a 2048² map spread over
  every core (half of them in the editor's background, so it stays responsive), so a project's first import of many large maps takes minutes, once. An
  image whose (fitted) sides are not multiples of 4 is uploaded uncompressed, as
  Unity leaves it; a downscale to `maxSize` rounds its sides to multiples of 4. On a
  GPU without BC compression every texture uploads uncompressed, with one console
  warning. `Debug.Stats().texture_bytes` is what the textures take on the GPU.
- `maxSize` — the longest side it is uploaded at (#1574), Unity's *Max Size*: one of
  32, 64, 128, 256, 512, 1024, 2048 (the default), 4096 or 8192. A larger image is
  downscaled at import, its aspect kept (colour in linear light); the file on disk
  is never changed. A UI image still measures its slices and tiling in the source
  image's pixels. Another number is an error naming the list; a sidecar holding one
  is warned of once and read as 2048. A file larger than its Max Size is warned
  of once on import, naming both sizes (the image inspector shows them too).
- `maxSizeChosen` — whether the developer chose `maxSize`. A texture bake moves a
  Max Size the engine chose to fit its own size, and never a chosen one
  (`Texture.md`, *A bake ships at its size*). It becomes `true` when the inspector's
  Max Size or a `maxSize` given here changes the value; a `maxSize` equal to the
  stored one changes nothing, so a get-edit-set round-trip keeps the choice as it
  was. A value different from the stored one sets it outright, `false` handing Max
  Size back to the engine; the value a Get table carries back changes nothing, so
  get → `s.maxSize = 1024` → set keeps 1024 as the developer's. The inspector's Max
  Size row says who holds it (*chosen* or *follows bakes*), and its *Follow bakes*
  button hands a chosen one back. In
  the `.meta` it is `"max_size_chosen": true`, written only when true; a Max Size
  edited into the `.meta` by hand is the engine's (a bake moves it) unless that
  key is there too.
- `streamMipmaps` — Unity's *Stream Mipmap Levels*: on (the default), a material's
  texture may keep only the mip levels its use on screen needs while the running
  quality preset streams textures ([`Texture`](Texture.md), *Mip streaming*); off,
  it stays resident with every level. Turn it off for a texture read without a mesh
  whose fine levels must always be there (a lookup table, a map a shader samples by
  hand). The inspector shows it under *Generate Mipmaps*. In the `.meta` it is
  `"stream_mipmaps": false`, written only when off. A texture a UI image, a
  particle, a trail, a line or the sky also draws never streams, whatever this says.

**HDR images.** A `.hdr` (Radiance RGBE) or `.exr` (OpenEXR, half or full float) file
holds linear radiance, as in Unity, so a texel may be far above 1. `Texture.Bake` writes one
([`Texture`](Texture.md), *A float bake*). As it is read, a
texel that is not a number or is negative becomes 0, and one above 65504 (a half
float's largest, infinity included) becomes 65504; alpha is dropped. Every texture
slot takes one, an emissive map at its full range (`Material.SetEmissiveMap`), and it
is imported, sized by `maxSize`, streamed and shipped like any other image. As a
`"NormalMap"` it is kept as half floats like a 16-bit one, its values read as 0–1;
as a `"SingleChannel"` map, and in a decal or a `GrassRenderer`'s maps, it is read at 8 bits, clamped at 1
(a `"SingleChannel"` or `"NormalMap"` one that no block format fits, in a colour slot say, as half floats clamped at 1).
While a static material wears one, the maps that traced rays read (SSR's `"Mixed"`, the surface cache) take twice the memory.
A lightmap bake lights with the map's unclamped average. An `.exr` needs R, G and B channels
(one holding a single grey channel is refused), and DWAA/DWAB compression is not read.
A file whose decoded floats pass 512 MB (twelve bytes a texel, sixteen with alpha: a
16384×8192 panorama does) is refused. A file refused or damaged is named in the console,
listed in `Assets.Refresh`'s `failed`, and draws as a missing texture does. As a skybox,
one is drawn, reflected and lights the scene (the `"Skybox"` ambient) at its unclamped values, a sun disc
capped in the ambient alone ([`Lighting`](Lighting.md), *Environment*).

`SetTextureImportSettings` changes only the keys it is given, writes the sidecar (a
file with none gets one), and the texture is re-uploaded with the new settings on the
next frame — the same verb the inspector's card runs. An unknown key or mode name is an
error naming the known ones (a misspelled key is refused, never dropped), and a refused call writes nothing.

```lua no-run
Assets.SetTextureImportSettings("project/textures/pixel_font.png", { filterMode = "Point", compression = "None" })
Assets.SetTextureImportSettings("project/textures/floor_albedo.png", { compression = "HighQuality", maxSize = 1024 })
Assets.SetTextureImportSettings("project/textures/floor_rough.png", { textureType = "SingleChannel" })
print(Assets.GetTextureImportSettings("project/textures/pixel_font.png").wrapMode)  -- Repeat
```
