## `LODGroup`

Read and tune an entity's `LodGroupComponent` (#472, `crates/script/src/api/lod_group.rs`) —
Unity's `LODGroup`. It sits on a parent entity and lists its **levels of detail**,
finest first. Each level names the entities that render it (its **renderers**,
usually the group's children) and the **screen height** down to which it is shown:
the fraction of the viewport's height (`0..1`) the group's **size** covers at its
distance from the camera. Level `i` shows while that fraction is at least its
threshold; below the last level's threshold the whole group is culled. With levels
at `0.5`, `0.2` and `0.02`, LOD0 draws while the prop fills half the screen or
more, LOD1 down to a fifth, LOD2 down to 2%, and nothing smaller. Set the last
threshold to `0` to never cull.

- Levels are indexed from **0** (`LOD0` is the finest), matching the `_LOD0`
  naming. Thresholds never increase from one level to the next: a setter that would
  break the order is clamped to the neighbouring level's value.
- **Size** is in metres, before the entity's scale (the largest axis scale
  multiplies it). The distance is measured to the group entity's origin.
- An entity listed in no level is never hidden by the group; one listed in two
  levels is shown whenever either is.
- **Which level is shown is decided by the renderer, per camera, each frame, and is
  not readable from scripts** — the simulation never depends on it (determinism).
  Stacked cameras each pick their own level. Shadows follow the main camera's
  choice; static casters are baked at LOD0 (the bake is cached across frames) unless
  the group has a small-object cull (below), and the light probes see the
  finest level with a static mesh ([`Probe`](Probe.md)). The lightmaps' rays meet every
  static level but a coarser one that receives light from the probes. `Debug.Stats()` reports how
  many renderers a frame hid as `lod_hidden_entities`.
- The mesh of the level shown is then drawn at one of its own generated levels, when its model's
  import made any ([`Assets`](Assets.md#generate-mesh-lods)), and so is its shadow. [`Mesh`](Mesh.md#level-of-detail)
  holds a renderer to one of them.
- A renderer's own small-object cull ([`Mesh`](Mesh.md): max draw distance, min
  screen size, measured the same way) still applies to the level shown, whichever
  culls first. When any renderer of the group sets one, the whole group
  casts at the level the main camera shows. Static ones still cost the sun's shadows
  nothing while they stand still at one level: the cached cascades hold them, and only the
  patch around one that changes level is drawn again.

**Fading between levels** (Unity's *Fade Mode*). With `SetFadeMode(id, "CrossFade")` a level
does not swap for the next at once: over the last part of its range both are drawn, each
keeping the pixels the other drops, in a dithered pattern. The default, `"None"`, swaps.

- A level's **fade width** is Unity's *Fade Transition Width*: the share (`0..1`, default
  `0.1`) of the level's range of screen heights over which it fades out, ending at its
  threshold. The range runs up to the finer level's threshold, and to `1` for LOD0: with
  thresholds `0.5` and `0.1`, a width of `0.25` on LOD0 fades it from `0.625` down to `0.5`,
  and on LOD1 from `0.2` down to `0.1`. Above the band one level is drawn, as with fading off.
- The **last level fades to nothing** the same way, above its threshold. One at `0` is never
  culled, so it never fades.
- **Turn TAA on with it** ([`Graphics`](Graphics.md), *TAA*): the pattern then moves every
  frame and the history blends it into a smooth fade. Without TAA it stays visible, as in Unity.
  A `Transparent` level fades as smoothly: inside the band TAA ignores its material's
  `reactive` ([`Material`](Material.md)), so one that moves fast there can trail. A translucent
  that is not fading and overlaps it keeps its own reactivity, and the pattern shows through it
  unless that one stands still.
- **It costs both levels inside the band**, in the view and in the shadows, so keep widths
  small where many groups stand at one distance. The band goes by distance, not time: a
  camera that stops inside it goes on drawing both.
- A renderer both levels list is drawn whole. A shadow that follows the camera's levels
  fades with its caster, and casts every frame inside the band; one baked at LOD0 stays so. Reflection probe captures and light bakes
  never fade: they take the one level its threshold picks.

**A picture as the last level.** Far away a whole tree can be one flat picture of itself:
[`Editor.BakeImpostor`](Editor.md#a-far-picture-of-an-object) draws it from eight sides and
adds the picture as the group's coarsest level.

**Importing LODs.** A glTF whose objects are named `Crate_LOD0`, `Crate_LOD1`, … (the
Unity / Blender convention, case-insensitive; the glTF **node** name — Blender's
object name — or else the mesh name) is one prop at several levels. Instantiating
the whole file (the editor's *Instantiate into Scene*, or `Scene.Instantiate` of the
bare path, which spawn the file as a root with one child per glTF node) groups the
sibling nodes named `Crate_LOD<n>` (by node name only) into one entity named `Crate`
carrying an `LODGroup` where its first member node sits, with one child per level,
each named after its node and at its own node's offset; Blender's Alt+D copies
(`Crate_LOD0.001`, `Crate_LOD1.001`) form a second group, `Crate.001`;
`Scene.Instantiate("props.glb::Crate")` spawns just that set. The levels start at
`0.5`, `0.25`, … with the coarsest shown down to 1%, and the size is LOD0's largest
extent. The renderer references follow the group through prefab save / stamp.

Getters return a neutral default (`0`, `nil`, an empty table) without an LODGroup or
for an out-of-range level; setters are then no-ops. Add or remove one with
`Scene.AddComponent(id, "LODGroup")` / `RemoveComponent` (a fresh group has two
empty levels at `0.5` and `0.01`).

| Function | Signature | Returns |
|---|---|---|
| `LODGroup.GetSize` / `SetSize` | `(id)` / `(id, metres)` | the group's size (≥ 0.001) |
| `LODGroup.GetLevelCount` | `(id)` | how many levels |
| `LODGroup.GetLevelHeight` / `SetLevelHeight` | `(id, level)` / `(id, level, fraction)` | the level's screen-height threshold (`0..1`, kept between its neighbours'); `nil` out of range |
| `LODGroup.GetRenderers` / `SetRenderers` | `(id, level)` / `(id, level, {ids})` | the entity ids that render the level |
| `LODGroup.GetFadeMode` / `SetFadeMode` | `(id)` / `(id, mode)` | `"None"` (default) or `"CrossFade"`; `nil` without an LODGroup. An unknown name raises |
| `LODGroup.GetLevelFadeWidth` / `SetLevelFadeWidth` | `(id, level)` / `(id, level, width)` | the share of the level's range it fades out over (`0..1`, default `0.1`); `nil` out of range |
| `LODGroup.AddLevel` | `(id)` | appends a coarser, empty level at half the last threshold; returns its index |
| `LODGroup.RemoveLevel` | `(id, level)` | — (its renderers are no longer managed) |

```lua no-run
-- A crate that swaps to a box past a few metres and disappears when tiny.
local crate = Scene.Instantiate("assets/props.glb::Crate")
LODGroup.SetLevelHeight(crate, 0, 0.4)
LODGroup.SetLevelHeight(crate, 1, 0.02)
LODGroup.SetFadeMode(crate, "CrossFade") -- no pop at either switch, with TAA on

-- Build one by hand over two children.
Scene.AddComponent(tree, "LODGroup")
LODGroup.SetSize(tree, 6)
LODGroup.SetRenderers(tree, 0, { treeHigh })
LODGroup.SetRenderers(tree, 1, { treeCard })
```
