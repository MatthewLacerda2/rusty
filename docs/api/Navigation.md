## `Navigation`

The navmesh is **Recast's polygon mesh** (*The polygon mesh*, below), which every query and
agent reads, as Detour does. The bake builds it through a **layered grid** (the
compact-heightfield half of Recast): every XZ cell holds a list of walkable **spans**, each a
floor height plus the open space above it, so stacked floors, a catwalk over a corridor and a
bridge over a road are all walkable at once, and paths climb stairs and ramps from one floor
to the next in real `y`. The spans exist only while a bake or a tile rebuild runs: what the
navmesh keeps, in memory and in its file, is the polygons, so its size follows the level's
shape, not its area.

The cells are held in **tiles** (Recast's and Unity's tiled navmesh): squares of
`TileSize` (default `32` m, 128 by 128 cells at the default spacing) on the world lattice,
keyed by where they sit in the world, not by the bounds. Only a tile holding a polygon exists,
so memory follows the level's geometry, not its bounding box. Each tile is baked, saved and
rebuilt on its own, so a border is invisible to an agent: the spans and links are exactly those
one tile over the whole level would give, and the polygons of neighbouring tiles join through
portals where their border edges overlap (a path may differ a little, as the polygons are cut). A map
that grows adds tiles and rebuilds none of the rest. The path search's node budget (`MAX_SEARCH_NODES`) is per request: a very long route
across a large map can still come back partial.

The bake reads the **real geometry** of every active, static, non-trigger collider: the
same shapes physics collides with (rotated boxes, ramps, spheres, capsules, convex hulls
and triangle meshes), rasterised into each cell column. A ramp bakes as a slope, not a
plateau at its highest point: each span also keeps the plane of the surface across its
cell, so a `NavMeshAgent` on a ramp stands on the slope under its feet and climbs it
smoothly, not in one-cell steps. An agent stands on its polygon's detail mesh, and where that
strays more than `STAND_TOLERANCE` (1 cm) from the surface it was built on (a ramp's foot, a
pool's rim), on that cell's exact surface, which the polygon keeps (Unity's height mesh, kept
only where the detail mesh is off). **Where there is no collider there is no navmesh**: no
implicit ground past the level's edge, and an empty scene bakes nothing (as in Unity).
Carving `NavMeshObstacle`s cut their footprint out of it (see `NavMeshObstacle`),
`NavMeshModifierVolume`s give parts of it a navigation area with its own cost (below), a
`NavMeshModifier` changes how one object's colliders bake (below), and
off-mesh links join what walking can't (below).

### Keeping the navmesh current (#456)

In Play the navmesh follows the scene **every tick**, rebaking **only what changed**. Each
tick compares the static colliders (shape and world pose; added, removed, moved, resized,
toggled static or active, and the area a `NavMeshModifier` bakes them as), the carving
obstacles, the area modifier volumes and the authored off-mesh links against
what the last bake read; a link change re-snaps the links without rebaking any floor. A
change dirties the cells its old and new footprints cover; the tiles those cells (plus the
agent-radius erosion's reach around them) touch are
**rebuilt from the colliders**: their spans are rasterised for the rebuild and dropped once
the polygons exist (Recast's rebuild, without Detour's tile cache). The result is exactly the
navmesh a full bake of the scene would give. Every tile touched is rebuilt in that tick, so the
cost follows their number: a door inside one tile rebuilds one, a door within the agent's
radius of a border two, by a tile's corner four. **A streamed piece is the exception** ([`Streaming`](Streaming.md)): the
tiles it brings or takes start one a tick, the nearest to the streaming source first, and are
built on worker threads. A tile lands 16 ticks after it starts, never sooner, so a replay
matches; only a tile still being built by then makes its tick wait. Until a tile lands, queries read what stood there: nothing over a piece
that joined, the old polygons over one that left. A door or any other change in such a piece still
lands in its own tick, and brings the waiting tiles it touches with it. A scene a script loads with `Scene.Load(path, "Additive")` is rebuilt at once, whatever its size.
An agent re-plans only when its path crosses a
rebaked cell, and a path search held across ticks carries on unless a tile it reached came
out different, so a door opening and closing every few ticks never starves a search
elsewhere. A tick where no static entity changed skips the static colliders (the
World's change log says so, #1707) and costs one pass over the obstacles, modifier volumes
and links; a moving dynamic body never costs the static pass. So geometry can move every
frame (a door swinging shut) and agents see it the same tick. Wherever a scene gets its
navmesh as a whole (loading the game, the player or the harness; Play's first frame; a
play-mode `Scene.Load`; Stop) it starts from the scene's **saved navmesh** when it has one
that still matches (below), and bakes in full when not, once; a change of the bake
settings (spacing and `TileSize` included) bakes in full too. A change of the **bounds**
alone (geometry placed past the level's edge, or `SetBounds`) keeps every tile: only the
cells the bounds newly cover, and a band along each edge that moved, are baked, and every
agent re-plans, since each cell's grid coordinates moved with the bounds' corner. A `Scene.LoadAsync` with no saved
navmesh bakes it in the background with the rest of the scene and restores that bake at
the swap, when the scene it swapped in still matches it.

### The saved navmesh (#1887)

A full bake can be **saved beside the scene**, as `<scene>.navmesh` (Unity's baked
`NavMeshData`), one record per tile: the generated off-mesh links leaving it, its polygons
with their detail mesh and height cells (no span), and a **fingerprint of what that tile
read** (the static colliders' world triangles, the carving obstacles and the modifier
volumes within its erosion's and links' reach, the bake settings bar the area costs and
the bounds, the spacing and tile size, and the part of the tile and its reach that lies inside the bounds, so a
bounds edge moving through that reach rebakes the tile). It holds
no entity id and no order: a load that renumbers the level's entities (a
`DontDestroyOnLoad` survivor already holding one of its ids) keeps the file current. When a
scene loads or Play starts, every tile whose fingerprint still matches is used as is and
**only the others are rebuilt** from the colliders, each grown by the erosion's reach (the agent
radius), so the tiles that reach crosses into, normally a stale tile's neighbours, are
rebuilt with it: a file that matches the whole scene means no bake runs, so a shipped game
pays no bake on a level load, and a level edited in one corner rebakes that corner's tiles
and their neighbours alone, under grown bounds too. The per-tick rebake then carries on from it
exactly as from a bake. A file with no tile still current, another spacing or tile size, or
a truncated or malformed file is ignored with one console warning, and Play bakes in full,
as with no file: never a crash and never a half-loaded navmesh. Area costs are read at
search time, so changing one keeps the file.

`Navigation.Bake()` (and the editor's **Bake Navigation** button, under the scene's
Navmesh section) bakes in full and, in a dev build in edit mode, keeps the result on the
scene and writes the file. A scene save writes the navmesh the scene holds to its own path,
so *Save As* carries it along and a scene baked before its first save gets its file on that
save; a save never bakes. Generate Lighting does not bake the navmesh: the two are
independent, as in Unity. Re-run `Navigation.Bake()` after editing the level: the file is
only a head start, and a stale one costs the changed tiles' bake on load, plus their neighbours' within the erosion's reach, nothing more. A save rewrites
the file only when the scene baked since it last read or wrote it (or the path is new, a
*Save As*): a Dust2-sized navmesh is tens of MB. It is the rule every bake file beside a
scene follows ([`Lighting`](Lighting.md#bake-files-and-the-scene-save)): a save never
writes back a navmesh it only loaded over a newer one another process baked, restores
one removed outside the engine, and replaces the navmesh of a scene it saves over without
having loaded it (File ▸ New or `Scene.New()`, then a save over a baked scene).
The **Bake Navigation** button is live on the open scene's card only, as Generate
Lighting's is, so it never writes the open scene's navmesh beside another scene.

To see the baked navmesh, turn on the Scene view's **NavMesh** gizmo (or
`Editor.SetGizmo("NavMesh", true)`, [`Editor.md`](Editor.md)): translucent cyan over the
baked polygons, each on its detail mesh, as Unity draws it. The tiles an edit-mode
rebake has touched show the polygons last built until they are built again (*The
polygon mesh*, below).

### The polygon mesh

A bake also builds **Recast's polygon mesh**, tile by tile, from the walkable spans: the
spans split into regions (Recast's monotone partition: one run per row, so no region has a
hole), each region's outline simplified to within 1.3 cells, cut into convex polygons of at
most six corners, with a **detail mesh** that follows the ground inside each polygon (stairs,
ramps, uneven floors) to within half a cell's side, and a bounds tree to find the polygon
nearest a point. A tile reads only its own spans: where a walkable area crosses a tile's border, both tiles
cut that border at the same 4 m lattice and follow its height to within a quarter step, and the
stretches where the two edges overlap at heights within a step are the portals that join them,
so every stretch of border an agent can step across joins. A polygon's detail mesh samples only the
spans of its own region, so a bridge's polygon follows the deck, not the road under it. The
polygons are saved in `<scene>.navmesh` and drawn by the gizmo, and **every query and agent
reads them** (*Paths and queries*, below). A rebake rebuilds only the tiles it touched, never the rest (tiles join by
overlapping portals, so a neighbour is not rebuilt); a tile whose polygons come out the same is no
change to a search that reached it. In Play (a carving obstacle settling, a static object
moved) that happens in the same tick, so no query meets a stale tile; only a streamed piece's
tiles wait their turn (*Keeping the navmesh current*, above). In edit mode the
touched tiles are rebuilt on the first frame that changes nothing, so dragging an object
rebuilds its tiles once, when the drag stops; until then a query there reads the polygons
last built. Saving the navmesh bakes it in full.

| Function | Signature | Returns / Effect |
|---|---|---|
| `Navigation.Bake` | `()` | bakes the navmesh in full now; in a dev build in edit mode also saves it beside the scene, returning `true` when `<scene>.navmesh` was written (`false`: an unsaved scene, whose first save writes it, Play, or a ship build); in edit mode refused with several scenes loaded (*Authoring several scenes* in `Scene.md`) |
| `Navigation.GetBakeReport` *(dev-only)* | `()` | the report the last `Navigation.Bake()` that wrote `<scene>.navmesh` wrote beside it, as a table (below); `nil` when the scene is unsaved or never baked |

A bake that writes `<scene>.navmesh` also writes **`<scene>.bake/navmesh.json`** (#1980):
the common fields every bake report opens with ([`Lighting.md`](Lighting.md), *Bake
reports*), then `grid` (`{ min, max, cellSize, width, height, tileSide }`, `min`/`max` as
`[x, z]`, `tileSide` in cells), `spans` (how many the bake made; it keeps none), `tiles`
(how many hold a polygon), `polygons` (`{ count, fileBytes }`: the polygon mesh, *The polygon mesh* above, and the bytes it takes in `<scene>.navmesh`), `areas` (`{ area, name, spans, squareMetres }` per nav area with any
span), `islands`, `offMeshLinks` (`{ generated = { drop, jump }, authored }`) and
`colliders` (`{ count, triangles, heaviest }`: the colliders the bake read, heaviest
first, at most 20, each `{ entity, name, triangles }`). An **island** is a walking area:
polygons joined through their edges and portals, counted in the spans under them (spans under no polygon, such
as a column too small to make one, count as one more island); `islands` is
`{ count, unreachable, list }`, the list
largest first (at most 256), each `{ spans, squareMetres, min, max, centre, reachable }`
(`min`/`max` the box over its cells' outer edges, `centre` the mean of its spans).
One is reachable when an actor can get to it: the main floor, wherever an agent or
character controller starts, and what an off-mesh link leads to (the light-probe
placement's floor, *Light and reflection probes* in `Lighting.md`). A wall top is an
unreachable island too; a small unreachable floor is usually a bug. The bake's own stages
run in the sim, which reads no clock: `stages` holds `bake` and `write`.

Every query resolves the start and the target to polygons with one rule: **the polygon
below the point, favouring the floor under a character's feet** — of the polygons whose
outline holds the point, the highest whose surface is at most `MaxStep` above it, else the
lowest above it. A chest-height target therefore means the floor under it, not the one
overhead. A point over no polygon (a wall, a hole) uses the nearest one, up to 5 cells
(`GridSpacing`) away.

### Paths and queries (#458)

Paths are found as Detour finds them: **A\* over the polygons**, then **corners by the
funnel** (Detour's `findStraightPath`), so a path across an open room is one straight run
(two corners: start and end) and a path round a wall turns only at a corner of the eroded
mesh. Before the funnel, the corridor is shortened where a straight walk between two of its
corners stays on the mesh and costs no more, each stretch weighed by its area cost, than the
stretch of corridor it replaces (Detour's `optimizePathVisibility`), since A\* enters each
polygon at one point; so a path never cuts through a costly area A\* went round. A corridor
that takes an off-mesh link is not shortened: its path is the funnel's alone. The funnel never leaves
the corridor, so the path keeps the agent-radius clearance the bake eroded off every wall. A move costs its straight length times the area
cost of the polygon it crosses, each polygon entered on its edge where the way on bends
least (Detour's costs, portal to portal); `Flood` and the EQS path tests measure the same
way. A path is a table:

```lua ignore
{ status = "complete" | "partial" | "invalid",
  corners = { {x=, y=, z=}, ... },   -- start first, end last; y is the floor height
  length = n }                       -- world units along the corners
```

- **`complete`** — the path reaches the target. Its ends are the query points themselves
  (on their floors) when they stand over the navmesh.
- **`partial`** — the target is unreachable (another island, a sealed room); the path ends
  on the reachable point nearest to it, as Unity's `PathPartial`. A search gives up after
  65 536 polygons expanded (Detour's `maxNodes`), and after 4 096 toward a target on an
  island no walk or off-mesh link reaches: then the path ends on the nearest point that
  many expansions found, headed toward the target. Either way an unreachable target costs
  a bounded amount.
- **`invalid`** — the start or the target has no navmesh within 5 cells; no corners.

`SamplePosition` and `Raycast` answer on the navmesh, not physics: *walkable*, not
*solid*. Every query is synchronous and deterministic. Agents plan their own paths
through a time-sliced queue instead (`NavMeshAgent`, *Following a path*), whose budget
is the one knob below.

| Function | Signature | Returns |
|---|---|---|
| `Navigation.GetNextPathStep` | `(cx, cy, cz, tx, ty, tz)` | the next corner `x, y, z` of the path (its `y` is that floor's height); with no path, the target itself |
| `Navigation.CalculatePath` | `(fx, fy, fz, tx, ty, tz [, areaMask])` | a path table (above); with `areaMask`, the path enters only those areas (see *Areas and costs*) |
| `Navigation.SetPathfindingIterationsPerFrame` / `GetPathfindingIterationsPerFrame` | `(n)` / `()` | the polygons the agents' path queue expands each tick (Unity's `NavMesh.pathfindingIterationsPerFrame`; at least `1`, default `100`, Unity's). Higher answers agents sooner and costs more per tick; it is the engine's, not the scene's, survives a rebake, and goes back to the default when Play starts and on Stop (a play-mode change reverts) |
| `Navigation.GetPathLength` | `(path)` | the length along a path table's `corners` (the same number as its `length`) |
| `Navigation.SamplePosition` | `(x, y, z, maxDistance [, areaMask])` | `found, x, y, z` — the walkable point nearest the given one (3D distance) within `maxDistance`, on a floor whose area `areaMask` allows; `false, 0, 0, 0` when there is none |
| `Navigation.Raycast` | `(fx, fy, fz, tx, ty, tz [, areaMask])` | `hit, x, y, z` — walks the navmesh straight from the start toward the end; `hit` is `true` when a wall, ledge, eroded edge, a step taller than `MaxStep` or a floor outside `areaMask` stops it, and `x, y, z` is where it stopped (the end point when clear), on the floor it reached |

`Raycast` follows ramps and stairs, so a clear walk can end on another floor; the
returned `y` says which. Its start must stand on the navmesh: from off it the walk is
blocked at once, at the start (Unity's rule). `SamplePosition` with `maxDistance` of a
few metres is the usual way to turn a picked point (a callout, a click) into one an
agent can reach.

### Off-mesh links (#462)

**Off-mesh links** join floors that walking can't: a drop off a ledge, a jump onto
a box or across a gap, a ladder. Each end lands on the polygon under it. A path can cross
them (see `NavMeshAgent`, *Off-mesh links*, for what an agent does on one); a crossed link
is one leg of the path, and the funnel never pulls a straight run across a link. Two sources:

- **Authored** `OffMeshLink` components (see `OffMeshLink`).
- **Generated** at bake time along every **ledge** (a span with a cardinal neighbour it
  can't walk to), looking straight out for the nearest floor it could land on. Each kind
  is off until its setting is above `0` (Unity's "Drop Height" and "Jump Distance"):
  - a **drop** (`DropHeight`): a floor more than `MaxStep` and at most `DropHeight` lower,
    just past the edge (within the agent-radius margins both sides of it, plus two cells);
  - a **jump**: up onto a floor at most `JumpHeight` higher in that same reach, or across
    a gap at most `JumpDistance` wide beyond it, landing at most `DropHeight` lower. A
    level jump needs a real gap on the way, so floor merely trimmed around a wall end is
    never jumped.

  Both ends need `AgentHeight` of room above the higher floor, and every column crossed
  must be open there; walls stop the scan. Generated links are **one-way** (a drop is
  never climbed back up; the far side generates its own jump back when one fits), and are
  thinned to one per `LinkSpacing` (default `2`) along an edge. The incremental rebake
  regenerates the links near a change, matching a full bake exactly.

`GetOffMeshLinks` lists every link in the navmesh (the generated ones by source cell, then
the authored ones by entity id) — the way to see where agents can drop and jump. A link
table is:

```lua ignore
{ type = "manual" | "drop" | "jump",
  startPos = {x=, y=, z=}, endPos = {x=, y=, z=},  -- snapped onto the navmesh
  owner = id | nil,                                -- the OffMeshLink's entity
  bidirectional = bool }                           -- GetOffMeshLinks only
```

| Function | Signature | Returns / Effect |
|---|---|---|
| `Navigation.GetOffMeshLinks` | `()` | a list of link tables, every link in the navmesh |
| `Navigation.GetDropHeight` / `SetDropHeight` | `()` / `(metres)` | the highest generated drop (`0`: none) + re-bakes |
| `Navigation.GetJumpDistance` / `SetJumpDistance` | `()` / `(metres)` | the widest gap a generated jump crosses (`0`: none) + re-bakes |
| `Navigation.GetJumpHeight` / `SetJumpHeight` | `()` / `(metres)` | the highest ledge a generated jump climbs (`0`: none) + re-bakes |
| `Navigation.GetLinkSpacing` / `SetLinkSpacing` | `()` / `(metres)` | one generated link per this much edge + re-bakes |

### Areas and costs (#460)

Every walkable floor and every off-mesh link has a **navigation area**, an id `0`–`31`
(Unity's NavMesh areas). The scene's **area table** names each area and gives it a
**cost**: a path pays `distance × cost` across it, so agents prefer cheap areas and cross
a costly one only when nothing cheaper gets there — "same navmesh, different costs". An
agent's **area mask** (`NavMeshAgent.SetAreaMask`, and the optional `areaMask` on the
queries above; bit `i` = area `i`, `-1` = every area) says which areas it may enter at
all. Two areas are built in: **`Walkable`** (`0`, every floor's area by default) and
**`NotWalkable`** (`1`, which removes the floor a modifier volume covers). Areas are
assigned by `NavMeshModifier`s on objects and `NavMeshModifierVolume` boxes at bake time
(a volume's area wins over an object's), and by `OffMeshLink.SetArea` (generated links
are `Walkable`).

#### Per-object modifiers: `NavMeshModifier` (#1959)

Unity's `NavMeshModifier`: a component on an object that changes how the bake reads its
colliders (and, by default, its children's), following their own geometry, so there is
no box to size and it moves with the object. Its fields, set through the
[`NavMeshModifier`](NavMeshModifier.md) namespace or
[`Component.Set`](Component.md) and shown in the inspector (Add Component › NavMesh
Modifier):

| Field | Default | Effect |
|---|---|---|
| `active` | `true` | an inactive modifier changes nothing, and shields nothing below it |
| `override_area` | `nil` | the area id the object's floors bake as; `1` (`NotWalkable`) gives it no floor at all |
| `ignore_from_build` | `false` | the object's colliders are left out of the bake entirely |
| `apply_to_children` | `true` | the modifier covers the object's descendants too |

- **Furniture wants `override_area = 1`.** A table, a sofa or a bar counter then has no
  walkable top, but it stays solid geometry: the floor under it still lacks the agent's
  headroom, and agents walk around it. This holds for a low sofa seat too: an
  overridden top keeps its own area even within `max_step` of the floor it rests on,
  where the bake would otherwise merge the two into one walkable surface.
- **`ignore_from_build` removes the object**, as in Unity: it neither has a floor nor
  blocks one, so the floor under a table is walkable. Use it for clutter agents walk
  through (a hanging lamp, a decal), not for an obstacle.
- The modifier that covers a collider is the **nearest** active one, on its own object or,
  with `apply_to_children`, on an ancestor: a child's own modifier wins over its parent's.
- Adding, removing or changing one rebakes only the cells of the colliders it covers.

```lua with=table:NavMeshModifier
Component.Set(table, "NavMeshModifier", { override_area = 1 })  -- no walking on the table
```

- Costs are at least `1` (lower values clamp up), so the search stays optimal.
- A move pays the cost of the polygon it crosses, a polygon holding one area: the bake cuts
  polygons where the area changes.
- The funnel never leaves the polygons A\* chose, so a path never crosses a floor the mask
  excludes, and a path that went around the mud stays out of it.
- A query's start floor is exempt from the mask, so an agent standing in a forbidden area
  can still walk out; a target in one gives a `partial` path.
- **Costs are read at search time, never baked.** `SetAreaCost` takes effect on the very
  next query, rebakes nothing, and makes every agent ask for a new path on its next tick
  (a cost change anywhere may change any path), answered through the agents' path queue. Area *assignments* (moving a volume) rebake only
  the cells involved.

The table serializes with the scene (`nav_settings.areas`) and is editable from the scene
inspector's **Navmesh** section (editor↔API parity).

| Function | Signature | Returns / Effect |
|---|---|---|
| `Navigation.GetAreaFromName` | `(name)` | the area's id, or `-1` when no area has that name (case-sensitive) |
| `Navigation.DefineArea` | `(name [, cost])` | the id of a new area (cost default `1`), or of the existing one re-costed; errors on an empty name, a non-finite cost, or a full table (32 areas) |
| `Navigation.GetAreaCost` | `(name)` | the area's cost, or `nil` when undefined |
| `Navigation.SetAreaCost` | `(name, cost)` | sets the cost (clamped to at least `1`); no rebake, agents re-plan; errors on an unknown area or a non-finite cost |
| `Navigation.GetAreas` | `()` | a list of `{index =, name =, cost =}`, one per area in id order |

```lua with=molotovZone,bot
local fire = Navigation.DefineArea("Fire", 1)
NavMeshModifierVolume.SetArea(molotovZone, fire)   -- where the fire is
Navigation.SetAreaCost("Fire", 50)                 -- burning: avoid unless trapped
NavMeshAgent.SetAreaMask(bot, -1 ~ (1 << fire))    -- this bot never walks into it
```

### Per-scene bake settings (#276)

The bake tunables are authored **per scene** (Unity's per-scene navmesh bake
settings) and serialize with it. Every setter writes `scene.nav_settings` and
**re-bakes** the navmesh, so the change takes effect at once — the same effect as the
scene inspector's **Navmesh** section (editor↔API parity). `AgentRadius` **erodes the
walkable surface** at bake time (#277, the standard Recast/Unity meaning): the surface is
pulled back off every wall — and off the world edge — by the radius, so passages narrower
than ~`2 * radius` close up and paths keep clearance instead of hugging geometry. A radius
of `0` is an exact no-op (the surface hugs geometry as before). `AgentHeight` **drops
low-headroom spans** at bake time (#278, the radius's vertical companion): a span whose
open space up to the next solid above is below the height is not walkable, so the agent
can't path under a low overhang or through a crawlspace, and a move between two spans
needs that height in the gap they share. The floor *above* an overhang stays walkable.
`MaxSlope` decides which surfaces are walkable at all: a triangle steeper than it is
not a floor. It is not held between neighbouring cells: a step between two floors is
limited by `MaxStep` alone (Recast's climb height), so a stair or a curb joins the same way
at every `GridSpacing` (#2001).

| Function | Signature | Returns / Effect |
|---|---|---|
| `Navigation.GetAgentRadius` | `()` | agent radius (world units) |
| `Navigation.SetAgentRadius` | `(radius)` | writes `nav_settings.agent_radius` + re-bakes (erodes walkable surface by radius) |
| `Navigation.GetAgentHeight` | `()` | agent height (world units) |
| `Navigation.SetAgentHeight` | `(height)` | writes `nav_settings.agent_height` + re-bakes (drops spans with less open space above than the height) |
| `Navigation.GetMaxSlope` | `()` | max walkable grade (rise per unit travelled) |
| `Navigation.SetMaxSlope` | `(slope)` | writes `nav_settings.max_slope` + re-bakes |
| `Navigation.GetMaxStep` | `()` | max step height between spans in adjacent cells; `0.3` by default (#2001), the default `CharacterController` step offset, so a default bot is never routed over a ledge its controller can't climb |
| `Navigation.SetMaxStep` | `(step)` | writes `nav_settings.max_step` + re-bakes |
| `Navigation.GetGridSpacing` | `()` | grid cell size (world units); `0.25` by default (#1887), half the default agent radius |
| `Navigation.SetGridSpacing` | `(spacing)` | writes `nav_settings.grid_spacing` + re-bakes (re-shapes the grid) |
| `Navigation.GetTileSize` | `()` | the stored `nav_settings.tile_size` (world units), as `SetTileSize` wrote it; `32` by default (Unity's and Recast's tile size). The bake rounds it to a whole number of cells, at least 16 (Unity's floor) and at most 1,024 (Unity's ceiling: every tile stores a cell start per column, so a larger side would cost memory a small level never uses); a size that is not a positive number bakes at the default |
| `Navigation.SetTileSize` | `(size)` | writes `nav_settings.tile_size` + re-bakes in full; the spans, links and paths are the same at every size, only what is baked, saved and rebaked together changes |

### Navmesh bounds (#452)

The grid covers an XZ rectangle resolved from the scene **on every bake**. By default it
is the extent of the static geometry the bake reads (active, static, non-trigger
colliders' world AABBs), grown by `2.0` plus the agent radius on every side so the radius erosion never
eats the ground around the outermost geometry. An **empty scene** (no static geometry)
bakes over a default `±20` box, which holds no spans since there is nothing to stand on. A scene can instead **author** its bounds (Unity's nav
volume): they serialize in `nav_settings.bounds` and are editable from the scene
inspector's **Navmesh** section (editor↔API parity). Either way the bounds snap outward to
multiples of `GridSpacing`, so cell centres stay on a fixed world lattice. Anything outside
the bounds is unnavigable. The bake visits only the tiles geometry touches, so empty space
inside large bounds costs next to nothing.

| Function | Signature | Returns / Effect |
|---|---|---|
| `Navigation.GetBounds` | `()` | `minX, maxX, minZ, maxZ, authored` — the bounds the last bake used (snapped), and whether they were authored |
| `Navigation.SetBounds` | `(minX, maxX, minZ, maxZ)` | writes `nav_settings.bounds` + re-bakes; errors unless finite with `min < max`. Given in World space; stored in authored space, so the box moves with the level across a floating-origin shift (`Scene.GetOrigin`) |
| `Navigation.ClearBounds` | `()` | clears the authored bounds (back to derived from geometry) + re-bakes |
