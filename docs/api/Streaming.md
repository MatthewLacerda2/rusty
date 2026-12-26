## `Streaming`

Load a large world a piece at a time, as a source walks through it (#2501, `crates/script/src/api/streaming.rs`,
the streamer in `crates/scene/src/streaming/`). It is Unity's additive scene loading driven by
distance instead of by hand. The world is cut into **pieces** (one scene file per grid cell, with
its own box in space) and a **base** that is always loaded; `Streaming` keeps the pieces near a
source loaded and drops the far ones. Make the cut with [`Editor.SplitScene`](Editor.md#splitting-a-scene-for-streaming),
which writes the base, the pieces and a `*.world.json` manifest beside the scene.

```lua no-run
Streaming.Open("scenes/city.world.json")          -- queues the base; it enters the World at the end of this step
Streaming.SetRange(40, 60)                        -- load within 40 m of a piece, unload past 60 m
-- on a later step, once the base is in the World:
Streaming.SetSource(Scene.FindEntityByName("Player"))
```

- **Set the source after the base has loaded.** `Open` only queues the base, which enters the
  World at the end of the step. A source set on the line after `Open` finds the old scene: a
  `Player` missing there raises `no entity (nil id)`, and one the old scene holds is dropped
  when the base loads, so nothing streams and no message says so. Set it from a later step, once
  `Scene.FindEntityByName` finds it with its `Collider` (see the next point).
- **The source must be in the base, spawned at run time, or survive the load.** `Editor.SplitScene`
  writes an object with its own `Mesh` or `Collider` into a piece, so a player with a capsule
  `Collider` is not in the base. But a child with no bounds of its own (a `Camera`, a `Light`) goes
  to the base, which then holds the player as a pivot: the same name and transform, no `Collider`
  and no script. `Scene.FindEntityByName` finds that pivot and `SetSource` accepts it, yet it never
  moves, so check the source has its `Collider` before setting it. Put the source in the base,
  spawn it with `Scene.Instantiate`, or keep it with `Scene.DontDestroyOnLoad` so it survives the
  base's load (a source set before the base loads holds only that way).
- **Play only.** Every call but a refusal needs a Play: `Open` refuses outside it, with
  `the world streamer runs only in Play`. Stop closes the streamer, as another `"Single"` load does.
- **A piece is a box, not a cell.** A piece counts as near when the distance from the source to
  the piece's box is within the range (0 inside the box), so a deck over a street is not near
  it. The box is the one the manifest records, the union of the piece's objects' bounds.
- **Two ranges, not one.** A piece **loads** once the source comes within the load range and
  **unloads** only once it goes beyond the unload range. Between the two it keeps whatever state
  it had, so a source pacing at the edge loads a piece once, not on every step. `SetRange`
  refuses `unload <= load`, a negative number and NaN, each with a message that names the values.
- **A loading piece is absent.** A piece is listed by `GetLoaded` only once it has loaded and
  is in the World. Its entities do not exist until then, so a script that needs one waits for
  it to appear, rather than assuming the piece is there because the source is near it.
  Until then its stand-in, if it has one, is what is drawn.
- **What stands for an absent piece is its stand-in**, if one is baked: see
  [*Stand-ins*](#stand-ins).
- **Its navmesh follows it, a tile a tick.** A piece joins with its colliders and scripts at
  once; the navmesh over it is rebuilt on worker threads over the next ticks. One tile (32 m by
  default) starts a tick, the nearest to the source first, and each lands 16 ticks after it
  starts: a 64 m piece takes 26 to 36, more when several joined together. So
  a path asked in a piece's `Start` may not find that floor yet: ask again on a later tick, or
  check with `Navigation.SamplePosition`. A path held across a tile that lands is planned again.
- **The base is the active scene.** It loads as a `"Single"` load and stays. Pieces are added to
  the World beside it, and the base is never unloaded by the streamer, so anything in it is
  always present. Scenes loaded with `Scene.Load(..., "Additive")` are not the streamer's and are
  never unloaded by it.
- **Nothing streams until a range is set.** A world opened with no `SetRange` (or no
  `SetSource`) loads only its base.
- **A source that goes away holds the World as it is.** Destroying the source entity stops
  nothing: what is loaded stays until another source is set with `SetSource`.
- **A stacked pair loads by level.** A source on a deck above a street loads the deck's piece
  and not the street's piece beneath it, since the distance is measured in 3D.

### Stand-ins

A piece may have a **stand-in**: one simplified mesh with one small atlas, beside the piece's
scene and listed in the manifest (`stand_in`), one level of Unreal's HLOD.
[`Editor.BakeStandIns`](Editor.md#baking-stand-ins) makes them: a world cut by
`Editor.SplitScene` has none until it is baked. A stand-in is drawn
exactly while its piece is not in the World, so the far city is not a hole: it goes on the tick
the piece appears and is back on the tick it unloads, whoever loaded or unloaded it. A piece with
no stand-in is absent, as before.

- **The switch cross-fades** over half a second of game time, as an `LODGroup`'s does: the
  stand-in and the piece's objects share the pixels in a screen-door pattern (a paused game holds
  it). It is drawing only: `GetLoaded`, scripts and physics see the switch on its tick. For the
  fade, a piece that unloaded is still drawn from what the renderer kept of it, without moving;
  it casts no shadow then (an arriving piece's shadows are whole at once), and its skinned
  meshes go at once. An `LODGroup` in it is drawn at one level, with no cross-fade of its own,
  and its lightmaps stay bound until the fade is over, as long as they fit in the lightmap
  arrays beside the loaded scenes' (`Lighting.md`, the caps); if not, it fades out without them.
  There is no fade where no frame was drawn
  in the half second before the switch, after a floating-origin shift, in a bake capture, or for
  a piece that draws no mesh; a texture or shader file re-written mid-fade ends it.
- **It is only a picture.** It is no entity: scripts, saves, physics, raycasts and the navmesh
  never see it, and `GetLoaded` does not list it. It follows the floating origin.
- **It is lit live, and simply:** by the directional lights, and by the scene's ambient (or, on a
  camera that runs it, the surface cache's light: [`Graphics`](Graphics.md)), plus the
  glow of its own emission; then fogged. A live sun's shadows fall on it within the shadow
  distance. A `Baked` sun lights it once a bake holds that sun, with no shadows: those are in the
  pieces' lightmaps. Four directional lights at most, the live ones first. It takes no lightmap,
  no light probe, no reflection and **no point, spot or area light**. So a piece whose look comes from baked lamps goes dark at a distance but for
  what glows: give the lamps' own meshes an emission.
- **It casts no shadow**, and it is in no light bake or probe bake. Decals skip it, and so do SSAO and
  SSIL's bounce but on a camera that runs the surface cache.
- **A camera draws it as an object on the `Default` layer**: a viewmodel camera whose culling
  mask leaves that layer out draws none.
- **Every stand-in is held from `Open` until the world closes** (`Close`, Stop, another
  `"Single"` load), so they cost memory by the world and not by the range. `Debug.Stats()`
  counts the ones drawn as `stand_ins`.
- **In a window they are read off the frame**, so for the first moments after `Open` some may not
  show yet; a headless run reads them in its first drawn frame. A file that is not a whole
  stand-in is one console warning naming it, and its piece has none.

| Function | Signature | Returns |
|---|---|---|
| `Streaming.Open` | `(manifest)` | — opens the world: queues its base. The manifest path is absolute or relative to the project root; the pieces are read relative to the manifest. Refuses outside Play, when a world is already open, or when the manifest cannot be read |
| `Streaming.SetSource` | `(id)` | — the entity the pieces stream around. Refuses when no world is open, or the id is no entity |
| `Streaming.SetRange` | `(load, unload)` | — the two ranges in metres, see above. Refuses when no world is open, and a value that is negative, NaN, or an unload range not greater than the load range |
| `Streaming.GetLoaded` | `()` | the scene paths of the pieces now loaded, sorted. Refuses when no world is open |
| `Streaming.Close` | `()` | — unloads every piece the streamer loaded and leaves the base and every other scene. Refuses when no world is open |

**Close, then open again.** `Close` returns the streamer to nothing open, so a second
`Streaming.Open` may follow it. Pieces the streamer loaded are unloaded, and a piece still
loading when `Close` runs is cancelled, not loaded late.

```lua no-run
Streaming.Close()                 -- every piece it loaded is gone; the base and others stay
print(#Streaming.GetLoaded())     -- refused: no world is open
```
