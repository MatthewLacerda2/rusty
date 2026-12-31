# {name}

{name} is a game built on the **rusty** engine; this folder is its rusty project.

The engine's rules and API come from the `rusty` MCP: read `rusty://game-guide.md`
first, then `rusty://scripting-api.md` before writing Lua. The engine checkout this
project was made with is `{engine}`; its `docs/` folder holds the same guides. If the
MCP server fails to start, or the editor is older than the engine, build both in the
checkout: `cd {engine} && cargo build --features dev --bin session-mcp --bin rusty`.

**Engine findings are filed, not fixed.** An engine bug or a missing capability
becomes an issue on `MatthewLacerda2/rusty` (the `agent` label, and a `Kind:` line as
the game guide says), and the game carries on. Never edit the engine from a game
session.

**Start a wall, floor or ground from the engine's material library**
(`engine/textures/library/`, listed by `Texture.Ops()`): set its `wear`, `tint` and
`seed`, and its `tile_m` as `world_size` (but `uv_mapping = "UV0"` and no
`world_size` when it reads a model's baked mesh maps). Write a new graph only when no
library material is near.

**A model brings its materials' names only.** Define a material of each name
(`Material.DefineAsset`), or use the call below.

**Texture a whole model with one call** when its materials name their surfaces (glTF `extras`):
`Material.ApplyStyle(model, "engine/materials/lived_in.style.json")`, or this game's own copy of
that file. What it cannot place is drawn white and named in the console
(`docs/api/Material.md`). Texture by hand only what no style covers.

**Look at a material before it goes into a level.** Read `Texture.Stats` before
tuning a ramp, then render the material with `Debug.PreviewMaterial` on the mesh that
matches its use (`{ mesh = "plane", repeats = 3 }` for a wall or floor, the sphere or
cube for a prop) and open the PNG. Pass `repeats` to see it tile; leave it out to see
its real scale.

**A large world streams in pieces.** Cut a scene with `Editor.SplitScene(path, cell)`,
then in Play `Streaming.Open` its `*.world.json` and set `Streaming.SetRange` (load,
unload) in metres. Point `Streaming.SetSource` at the player on a later step, once the
base has loaded. The player must be in the base or spawned at run time: a player with
a `Collider` is cut into a piece by the split. Pieces the source is not near are
absent, so a script must not assume one exists; `docs/api/Streaming.md` has the rules.
So that the far world is not a hole, run `Editor.BakeStandIns` on the `*.world.json` after
every cut or change to a piece: each absent piece is then drawn as a simplified stand-in.
Only objects marked Static (`Scene.SetStatic`) are in it, so mark the level before the cut.

**A wood of far trees is pictures.** `Editor.BakeImpostor(tree, "oak")` draws a tree from eight
sides and adds the picture as its `LODGroup`'s last level, a few triangles that every copy
shares: bake one of each kind, save it as a prefab, and place the prefab. Bake again after a
change to the tree. Before that, `Editor.BakeRayMesh(tree, "oak")` gives it a simple hidden shape, so
it shades and tints what is near it in ray-traced light and reflections, which pass through leaves.

**Bounced light: bake it, or let the surface cache run.** Bake (`Lightmapping.Bake`) a level
that fits a bake and whose lights and walls stay put: it costs almost nothing to draw. Use the
surface cache (`Graphics.SetSurfaceCacheActive(true)`) for a world too big to bake, or where lamps,
doors and the sun change in play: it follows them, at 2 to 5 ms of GPU time (measured at 1080p on
an RTX 2060) and about 100 MB. Both can share a scene: a lightmapped surface keeps its page. The
cache lights opaque surfaces only, to about 120 m, so particles, glass and fog still want light
probes or a fitting ambient, and a wall must be 10 cm thick or more, a box and not a plane, or light
leaks through it. `docs/api/Graphics.md`, *Surface cache global illumination*, has its levels.

This file is the game's: the engine wrote it once and never touches it again.

## This game
