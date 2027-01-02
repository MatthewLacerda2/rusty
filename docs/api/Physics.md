## `Physics`

Rigidbody control plus the spatial query surface over the live rapier world —
line casts, volume overlaps, and per-collider point queries (#311). Every query
routes through the same query pipeline the engine uses, so a script's query and
the engine's agree. Casts return
`(hit, entity_id, distance, px, py, pz, nx, ny, nz, bone, bone_name, root, material)` — the world-space
hit point and outward surface normal (#446), then the **bone** the hit struck, its
name, and the hierarchy **root** of what was hit (#464; see *Per-bone hitboxes*), then the
**physics material asset** the struck collider uses (#1878; see *Physics material assets*). Each group
is appended, so a caller that takes only the first values is unaffected. On a miss
every number after `hit` is `0` and the rest are `nil`.

| Function | Signature | Returns |
|---|---|---|
| `Physics.GetVelocity` | `(id)` | `x, y, z` |
| `Physics.SetVelocity` | `(id, vx, vy, vz)` | — |
| `Physics.GetAngularVelocity` | `(id)` | `x, y, z` (radians/sec per axis) |
| `Physics.SetAngularVelocity` | `(id, wx, wy, wz)` | — |
| `Physics.AddForce` | `(id, fx, fy, fz)` | — (continuous force, see below) |
| `Physics.AddForceAtPosition` | `(id, fx, fy, fz, px, py, pz)` | — (continuous force at a world point: moves and spins the body) |
| `Physics.AddImpulseAtPosition` | `(id, jx, jy, jz, px, py, pz)` | — (impulse in N·s at a world point — a shot hitting a ragdoll bone) |
| `Physics.SetKinematic` | `(id, is_kinematic)` | — (a kinematic body pairs only with dynamic ones: `SetKinematic(id, true)` ends its contacts with static or kinematic colliders, `OnCollisionExit`; `SetKinematic(id, false)` makes it dynamic and those pairs begin again, `OnCollisionEnter`) |
| `Physics.GetMass` | `(id)` | `number` — kilograms (`0` without a Rigidbody) |
| `Physics.SetMass` | `(id, kg)` | — (clamped to `[0.01, 1000]`, as the inspector's field is; see [Mass](#mass-and-forces-at-a-point-466)) |
| `Physics.GetUseGravity` | `(id)` | `bool` (`false` without a Rigidbody) |
| `Physics.SetUseGravity` | `(id, on)` | — (Unity `Rigidbody.useGravity`) |
| `Physics.GetDrag` | `(id)` | `number` — linear drag (`0` without a Rigidbody) |
| `Physics.SetDrag` | `(id, drag)` | — (Unity `Rigidbody.drag`; floored at `0`, a NaN or infinity is `0`; see [Drag](#drag-and-angular-drag-2062)) |
| `Physics.GetAngularDrag` | `(id)` | `number` — angular drag (`0` without a Rigidbody) |
| `Physics.SetAngularDrag` | `(id, drag)` | — (Unity `Rigidbody.angularDrag`, default `0.05`; floored at `0` the same way) |
| `Physics.IsTrigger` | `(id)` | `bool` (`false` without a Collider) |
| `Physics.SetTrigger` | `(id, on)` | — (Unity `Collider.isTrigger`: a trigger reports overlaps and blocks nothing) |
| `Physics.GetCollisionDetection` | `(id)` | `"Discrete"` \| `"Continuous"` |
| `Physics.SetCollisionDetection` | `(id, mode)` | — (`mode` is `"Discrete"` or `"Continuous"`, case-insensitive; an unknown name is an error) |
| `Physics.GetConstraints` | `(id)` | array of the frozen axes' names, `"FreezePositionX"` … `"FreezeRotationZ"` (empty when nothing is frozen, or without a Rigidbody) |
| `Physics.SetConstraints` | `(id, names)` | — (Unity `Rigidbody.constraints`: one name or an array, replacing what was frozen; an unknown name is an error; see [Frozen axes](#frozen-axes-3215)) |
| `Physics.Raycast` | `(ox, oy, oz, dx, dy, dz [, ignore_id [, layer_mask [, max_distance [, query_triggers]]]])` | `hit, entity_id, distance, px, py, pz, nx, ny, nz, bone, bone_name, root, material` |
| `Physics.SphereCast` | `(ox, oy, oz, dx, dy, dz, radius [, ignore_id [, layer_mask [, max_distance [, query_triggers]]]])` | `hit, entity_id, distance, px, py, pz, nx, ny, nz, bone, bone_name, root, material` |
| `Physics.CapsuleCast` | `(x0, y0, z0, x1, y1, z1, radius, dx, dy, dz [, ignore_id [, layer_mask [, max_distance [, query_triggers]]]])` | `hit, entity_id, distance, px, py, pz, nx, ny, nz, bone, bone_name, root, material` |
| `Physics.BoxCast` | `(cx, cy, cz, hx, hy, hz, dx, dy, dz [, rx, ry, rz [, ignore_id [, layer_mask [, max_distance [, query_triggers]]]]])` | `hit, entity_id, distance, px, py, pz, nx, ny, nz, bone, bone_name, root, material` |
| `Physics.RaycastAll` | `(ox, oy, oz, dx, dy, dz, max_distance [, layer_mask [, query_triggers]])` | array of `{id, distance, point = {x,y,z}, normal = {x,y,z}, bone, bone_name, root, material}`, nearest first |
| `Physics.SphereCastAll` | `(ox, oy, oz, dx, dy, dz, radius, max_distance [, layer_mask [, query_triggers]])` | `RaycastAll`'s array, nearest first |
| `Physics.RaycastAllNonAlloc` | `(results, ox, oy, oz, dx, dy, dz, max_distance [, layer_mask [, query_triggers]])` | hit count; `results[1..count]` refilled with `RaycastAll`'s entries |
| `Physics.RaycastThrough` | `(ox, oy, oz, dx, dy, dz, max_distance [, layer_mask [, query_triggers]])` | array of `{id, bone, bone_name, root, material, thickness, enter = {distance, point, normal}, exit = {distance, point, normal} or nil}`, nearest entry first |
| `Physics.OverlapSphere` | `(cx, cy, cz, radius [, layer_mask [, query_triggers]])` | array of entity ids |
| `Physics.OverlapBox` | `(cx, cy, cz, hx, hy, hz [, rx, ry, rz [, layer_mask [, query_triggers]]])` | array of entity ids |
| `Physics.OverlapCapsule` | `(x0, y0, z0, x1, y1, z1, radius [, layer_mask [, query_triggers]])` | array of entity ids |
| `Physics.CheckSphere` | `(cx, cy, cz, radius [, layer_mask [, query_triggers]])` | `bool` |
| `Physics.CheckBox` | `(cx, cy, cz, hx, hy, hz [, rx, ry, rz [, layer_mask [, query_triggers]]])` | `bool` |
| `Physics.CheckCapsule` | `(x0, y0, z0, x1, y1, z1, radius [, layer_mask [, query_triggers]])` | `bool` |
| `Physics.ClosestPoint` | `(id, x, y, z)` | `found, cx, cy, cz` |
| `Physics.ContainsPoint` | `(id, x, y, z)` | `bool` |
| `Physics.GetBounds` | `(id)` | `found, min_x, min_y, min_z, max_x, max_y, max_z` |
| `Physics.GetColliderShape` | `(id)` | shape table (see below), or `nil` without a collider |
| `Physics.SetColliderShape` | `(id, shape)` | — (`shape` is the same table; errors on a bad one) |
| `Physics.GetPhysicsMaterial` | `(id)` | `friction, bounciness, friction_combine, bounce_combine, sound_absorption, sound_blocking` — the values in force: the asset's when the collider names one |
| `Physics.SetPhysicsMaterial` | `(id, friction, bounciness [, friction_combine [, bounce_combine [, sound_absorption [, sound_blocking]]]])` | — (inline values; drops a shared asset the collider named) |
| `Physics.SetMaterial` | `(id, path)` | — (the collider uses the physics material asset at `path`; `nil` goes back to its inline values; errors when nothing loads from `path`) |
| `Physics.GetMaterial` | `(id)` | the asset path the collider names, as authored, or `nil` |
| `Physics.CreateMaterialAsset` | `(path [, fields])` | — (writes a new `.physmat` asset; errors when `path` exists) |
| `Physics.GetMaterialAsset` | `(path)` | `{friction, bounciness, friction_combine, bounce_combine, sound_absorption, sound_blocking}`, or `nil` when nothing loads from `path` |
| `Physics.SetMaterialAsset` | `(path, fields)` | — (rewrites the fields given; every collider using it is retuned) |
| `Physics.IgnoreLayerCollision` | `(a, b [, ignore = true])` | — (layer indices `0..31`; `false` makes the pair collide again) |
| `Physics.GetIgnoreLayerCollision` | `(a, b)` | `bool` — `true` when layers `a` and `b` don't collide |
| `Physics.GenerateHitboxes` | `(id [, { bones = {..}, min_size = n, layer = "Hitbox" }])` | `{ [bone_name] = hitbox_id, .. }`; errors without a skinned mesh |

The optional trailing `ignore_id` skips one entity in the cast — pass the shooter's
own id so a shot can't hit its source. The engine has no built-in "don't hit the
player" rule; an entity is hittable simply if it exists **and is active**.

**Inactive entities are invisible to queries (#521).** A deactivated entity
(`SetActive(false)`) is skipped by every query — `Raycast`, the shape casts, the
`Overlap*`/`Check*` family, and the engine's own hitscan pass through it, and
`ClosestPoint`/`ContainsPoint` answer as if it had no collider — and a
`CharacterController.Move` passes through it instead of being blocked. Deactivating a
Rigidbody's entity hides its whole body, compound parts included; deactivating
one part hides just that part. Like the rest of the query world, activation is
picked up at the next physics tick, so a query in the same frame as the
`SetActive` still sees the old state. Reactivating makes it hittable again.

The optional `layer_mask` is a Unity-style bitmask (one bit per layer): the query
only reports entities whose layer's bit is set, ignoring all others. Build one from
a layer name with `1 << Layers.NameToIndex("Enemy")`, or OR several together. Omit
it (or pass `nil`) to hit every layer. This is independent of the **Layer Collision
Matrix** (Scene Settings), which governs which layers physically collide.

**`max_distance` and `query_triggers` (#1720)** — Unity's `maxDistance` and
`QueryTriggerInteraction`. Any optional argument may be `nil` to take its default,
so `Physics.Raycast(ox,oy,oz, dx,dy,dz, nil, nil, 5)` is a 5 m cast with no ignore
id and no mask.

- `max_distance` on `Raycast` and the single shape casts defaults to unlimited (`math.huge`
  is the same). The cast's traversal stops there, so a short line-of-sight check
  costs a short ray, not one across the level. A negative or NaN distance hits
  nothing, on every cast that takes one, as Unity's PhysX casts reject it.
- `query_triggers` defaults to `true`: every query hits triggers, as Unity does
  with its *Queries Hit Triggers* setting on. Pass `false` to pass through them
  (a bullet through a smoke volume or a pickup zone). It takes an entity's
  `Physics.IsTrigger` flag, except on a `CharacterController`, whose capsule stays solid
  whatever its Collider says, and applies to every cast and volume query.

### Spatial queries (#311)

Every query except `GetBounds` asks the **live rapier world**, so it needs Play
mode — before Play, casts and checks miss/return `false` and overlaps are empty,
exactly like `Raycast`. Unity analogues: `Physics.OverlapSphere` / `OverlapBox` /
`OverlapCapsule` / `CheckSphere` / `CheckBox` / `CheckCapsule` / `SphereCast` /
`CapsuleCast` / `BoxCast` / `SphereCastAll`,
`Collider.ClosestPoint`, and `Collider.bounds`.

- **`SphereCast`** is a raycast with thickness — the melee-swing / thick-projectile
  query. `distance` is how far the sphere's *center* traveled before impact; the
  point is where the sphere touched the struck surface.
- **`CapsuleCast` / `BoxCast`** (#1881) sweep a capsule or a box the same way:
  *will an enemy's body fit through here?* is a capsule cast, a melee or shield
  sweep a box cast. Unity's argument order, flattened: the capsule's two sphere
  centers, its radius, then the direction; the box's center, half-extents,
  direction, then an optional orientation as Euler degrees (`rx, ry, rz`, as
  `Transform.GetRotation` returns; omit all three for none). Same trailing
  options and returns as `SphereCast`; `distance` is how far the shape moved,
  the point is the contact on the struck surface.
- **`SphereCastAll`** (#1881) is `RaycastAll` for a swept sphere: every collider
  it strikes within `max_distance`, each at its first contact, nearest first
  (ties by entity id, as `RaycastAll`, where Unity's order is undefined).
- **A shape cast that starts overlapping a collider hits it at distance `0`**,
  the single casts and `SphereCastAll` alike; its normal is the way out of the
  overlap that the physics engine finds, and its point is not a meaningful
  contact. Unity's single casts skip such a collider, and its `SphereCastAll`
  reports it with a zero point and the normal opposite the sweep; rusty keeps
  its own `SphereCast`'s rule for all of them, so a script tests `distance == 0`.
- **Bad arguments are errors** on every shape cast and volume query: a radius or
  half-extent that is negative or not finite, a non-finite position, a
  zero-length direction (where Unity returns `false`), or an orientation with
  only some of its three angles raises a Lua error naming the argument. A
  direction of any finite non-zero length is normalized, however tiny or huge. A size of `0` is valid, as in Unity: a zero radius overlaps a point
  (or a segment, for a capsule) and casts like a ray.
- **`RaycastAll`** reports *every* collider the ray crosses within `max_distance`,
  sorted by distance (equal distances by entity id, so the order is
  deterministic). Each entry is where the ray *enters* that collider; for how
  much material it crossed (wallbangs), use `RaycastThrough`.
  A ray that starts inside a collider reports it at distance `0` (zero normal).
  Like the overlaps it takes an optional `layer_mask` but no `ignore_id` — skip
  the shooter's own id while walking the list.

  ```lua no-run
  for _, h in ipairs(Physics.RaycastAll(ox,oy,oz, dx,dy,dz, 100)) do
    if h.id ~= self_id then
      Decals.Spawn(h.point.x, h.point.y, h.point.z, h.normal.x, h.normal.y, h.normal.z)
    end
  end
  ```
- **`RaycastAllNonAlloc`** (#1720, Unity's `RaycastNonAlloc`) is `RaycastAll`
  for hot paths: it writes the same entries into the caller's `results` table and
  returns how many it wrote, so a table kept across calls feeds the garbage
  collector nothing. Each slot that already holds a table is refilled in place
  (its `point` / `normal` tables too; `bone` / `bone_name` are cleared off a
  skeleton, `material` off an inline material). Slots past the count keep what they held, as in Unity, so loop to the
  count, not `#results`. Unlike Unity's fixed array, more hits than the table holds
  grow it: a Lua table has no fixed size.

  ```lua no-run
  local hits = {}                         -- kept across frames
  function Update(id)
    local n = Physics.RaycastAllNonAlloc(hits, ox,oy,oz, dx,dy,dz, 30, SHOT, false)
    for i = 1, n do Damage.ApplyPoint(hits[i], 10, dx,dy,dz) end
  end
  ```
- **`RaycastThrough`** (#830) is `RaycastAll` with exits: one entry per stretch
  of solid the ray passes through, with where it went in (`enter`), where it came
  out (`exit`) and the material between (`thickness`, metres along the ray) — what
  a wallbang or over-penetration prices its damage on. No direct Unity
  equivalent; same arguments, filtering, sort order and `id`/`bone`/`bone_name`/
  `root`/`material` fields as `RaycastAll`. Normals face out of the solid: back along the
  ray at `enter`, along it at `exit`.
  - Each exit is found against *that* collider's own shape, so overlapping or
    nested colliders pair correctly.
  - A **mesh collider** (non-convex, e.g. a building exported as one mesh) can be
    crossed several times — wall, room, wall — and lists each crossing as its
    own entry, **so the same `id` may appear more than once**. Its faces are
    paired by winding (outward-facing, as glTF exports them); walls thinner than
    0.1 mm read as a single face and are skipped.
  - A ray that **ends inside** a solid has `exit = nil`, and `thickness` runs to
    `max_distance`.
  - A ray that **starts inside** one enters at distance `0`, at the origin, with
    the normal facing back along the ray (Unity's convention for a cast that
    starts in a collider).
  - **Triggers** are listed like any collider (smoke blocks sight) by default;
    pass `query_triggers = false` when pricing bullets.

  ```lua no-run
  local power = 1.0                       -- penetration budget; game data, not engine
  for _, s in ipairs(Physics.RaycastThrough(ox,oy,oz, dx,dy,dz, 100, SHOT)) do
    if s.root ~= self_id then
      Damage.ApplyPoint(s, 30 * power, dx,dy,dz)
      power = power - s.thickness * Resistance(s.id)  -- e.g. 0.5 per metre of wood
      if power <= 0 or not s.exit then break end
    end
  end
  ```
- **`OverlapSphere` / `OverlapBox` / `OverlapCapsule`** return the ids of every
  entity whose collider intersects the volume *right now* (the grenade-radius /
  zone-check query), as a Lua array sorted ascending. `OverlapBox` takes
  half-extents (`hx, hy, hz`, Unity's `halfExtents`) and an optional
  orientation in Euler degrees (`rx, ry, rz`, #1881; omitted, the box is
  axis-aligned), so an explosion or a trigger volume can lie along a wall;
  `OverlapCapsule` spans the two sphere centers `p0`→`p1` with `radius`.
- **`CheckSphere` / `CheckBox` / `CheckCapsule`** are the boolean fast-path
  when you only need "is anything there?"; each takes its `Overlap*` sibling's
  arguments.
- **`ClosestPoint`** returns the nearest point on that entity's collider to the
  query point; a point inside the collider is its own closest point.
  `found=false` ⇒ the entity has no live collider (edit mode, or no collider) and
  the query point echoes back.
- **`ContainsPoint`** is `true` when the point is inside that entity's collider.
- **`GetBounds`** surfaces the collider's world-space AABB, current the moment a
  Transform on it or above it moves, or the collider is added or reshaped — the one
  query that also works in edit mode. `found=false` ⇒ the entity has no collider component.

`AddForce` applies a **continuous force** (Unity's `ForceMode.Force`): the velocity
change for one call is `F / mass · fixedDeltaTime`, so applying the same force each
`Update` accelerates the body smoothly rather than in dt-independent jumps. It is a
no-op on kinematic bodies. For an instantaneous velocity change, set the velocity
directly with `SetVelocity`.

**Angular velocity** (Unity: `Rigidbody.angularVelocity`) is the other half of a
body's motion state — how fast, and about which axis, it spins, in radians/sec per
axis. `GetAngularVelocity` reads the value rapier integrated this tick (read the
tumble of a knocked prop, or check "is this still rotating?"); `SetAngularVelocity`
injects a spin between ticks (spawn a prop already rotating). Like `SetVelocity` it
takes effect on **dynamic** bodies; on a kinematic/static body it has no solver
effect (rapier drives their motion from the transform), matching Unity.

**Collision detection** (Unity: `Rigidbody.collisionDetectionMode`) chooses how a
body's contacts are found each fixed tick:

- **`"Discrete"`** (the default for every body class) tests overlap at the tick's
  poses, plus one safety net: a dynamic body moving fast enough to tunnel is
  still swept against **static** geometry (rapier does this for every fast body),
  so a bullet never passes through a static wall. Cheap and correct for slow or
  large bodies. Unity's `Continuous`.
- **`"Continuous"`** extends that sweep to **moving** bodies (kinematic and
  dynamic): the body's motion is swept from its previous pose to its new pose
  within the tick and stopped at the time of impact. This is what prevents
  **tunnelling** through moving things — a fast, small body (a bullet, a thrown
  prop) crossing a door, a platform or another prop entirely between two ticks.
  A 100 m/s projectile moves ~1.6 m per 60 Hz tick, so a moving body thinner than
  that is passed straight through under Discrete. Unity's `ContinuousDynamic`.

Sweeping costs more, so flag only what is important or fast-moving for its size and
leave everything else Discrete. A kinematic body is a pure mover, so Continuous
only helps rapier account for its fast motion against dynamic bodies; it never stops
it at a wall. Walls stop a character only through `CharacterController.Move`. The mode is honoured at body build and re-applied
on the next step after the Rigidbody changes, so flipping it mid-play takes effect immediately.

A rigidbody's **`use_gravity`** flag (authored in the inspector / serialized in the
scene) controls whether a body is pulled by the world's gravity (Unity:
`Rigidbody.useGravity`). On a **dynamic** body, `false` exempts it from gravity
(rapier `gravity_scale = 0`) while still letting it move under velocity and
collisions. A **kinematic** body ignores it, as in Unity: it is a pure mover that
goes exactly where its `Transform` says — it neither falls nor collides-and-slides
against walls (#451). A walking character that should be blocked, step up stairs
and know it is grounded uses a [`CharacterController`](CharacterController.md),
and its script applies gravity itself. An entity with a collider but **no
rigidbody** is likewise a kinematic mover. The flag is honoured at body build and
re-applied on the next step after the Rigidbody changes, so toggling it at runtime takes effect.

### Layer collision matrix (#827)

Unity's `Physics.IgnoreLayerCollision`: the script side of the **Layer Collision
Matrix** in Scene Settings (see [Layers](Layers.md)). The matrix is symmetric, so
`(a, b)` and `(b, a)` are the same cell, and `a == b` is a layer against itself. The
change applies **immediately**, as in Unity: live colliders pick it up before the next
physics step and a `CharacterController` on its next move. It saves with the scene.
Queries ignore the matrix — a cast's `layer_mask` decides what it hits. An index
outside `0..31` is a script error.

```lua
-- Gibs and shell casings never block the player.
Layers.SetName(9, "Debris")   -- or name them in Scene Settings
Layers.SetName(10, "Player")
local debris = Layers.NameToIndex("Debris")
Physics.IgnoreLayerCollision(debris, Layers.NameToIndex("Player"))
Physics.IgnoreLayerCollision(debris, debris)
```

### Collider shape and physics material (#447)

A collider's **shape** is a table with a `kind` and that kind's extents — what
`GetColliderShape` returns and `SetColliderShape` takes:

| `kind` | Fields |
|---|---|
| `"Box"` | `x, y, z` — full size |
| `"Sphere"` | `radius` |
| `"Cylinder"` | `radius, height` (along local Y) |
| `"Capsule"` | `radius, height, axis` — `axis` is `"X"`, `"Y"` (default) or `"Z"`, case-insensitive |
| `"Mesh"` | `convex` (default `false`), `mesh` — the collision mesh it builds from (below), `nil` for the entity's own `Mesh` |

**Cylinder** is the barrel, can and gas-tank shape (Unity has no cylinder
collider and gives a barrel a convex `MeshCollider`). Lying down, its curved
side touches the world as a 64-facet hull, so a pushed barrel rolls a few turns,
losing a little speed on each facet, and comes to rest; standing up, its flat
cap is the exact circle, so it stands still. Only a cylinder on a dynamic
Rigidbody rolls this way: on a static or kinematic body (a pillar, a moving
platform) the side stays the exact, smooth cylinder. Raycasts, overlaps and
shape casts see the exact cylinder.

**Capsule** (Unity: `CapsuleCollider`) is the character and limb shape: a
cylinder capped by two hemispheres. As in Unity, `height` is the **full**
end-to-end length, caps included, so a `radius = 0.5, height = 2` capsule stands
2 m tall and rests with its centre 1 m above the floor; a height under
`2 * radius` is a sphere. World scale bakes in Unity's way — the length scales
with the axis' scale, the radius with the larger of the other two. As in Unity,
a capsule scaled wider than it is long can't follow its drawn Capsule exactly:
the mesh's tube pokes out of the collider. Every extent
must be `> 0`. The shape is read when the body is built (entering Play, or a
hierarchy change); `SetColliderShape` refreshes the bounds (`GetBounds`)
immediately. The collider gizmo (`Editor.SetGizmo("Colliders", …)`, a game
screenshot's `gizmos`) draws the shape as it is now, so in Play it shows a
`SetColliderShape` before the body collides with it.

**Mesh** (Unity: `MeshCollider`) with `convex = true` is one convex hull of the
mesh, on any body. A **concave** one (`convex = false`) depends on its body: on a
static or kinematic body it is the exact triangle mesh; on a dynamic Rigidbody,
where a triangle mesh has only surfaces (an object driven inside it falls
through), it is split into convex pieces (V-HACD), which simulate as one solid
with the mass spread over its volume and keep its hollows open (a bowl holds
what lands in it). Unity refuses that case and asks for *Convex*; rusty splits it
instead (#1886). The split is made once per mesh, at the mesh's own scale, and
the body's scale is applied to the pieces (#1940), as Unity's PhysX scales a
cooked mesh: a stretched or mirrored prop gets the stretched pieces, not a fresh
split of the stretched shape, and a scaled copy costs nothing. A split takes a
few hundred milliseconds for a prop, so the editor (or any `dev` build) writes it
into the model's hull sidecar (`<model>.hulls`, beside its cached glTF in
`assets/generated/imported/`, shipped by an export) on entering Play and on Stop:
the next launch, and the shipped game, read it at import and split nothing. A
changed model misses its old entries and is split again, and a sidecar made by
another engine's splitter (a physics library upgrade) is ignored and rewritten. The body's collider is rebuilt when the body changes type in Play
(`SetKinematic`, a Rigidbody added to a static mesh). A mesh too
flat or too degenerate to split stays a triangle mesh, with one console warning
naming the entity.
`RaycastThrough` reads the pieces as one solid.

**Collision mesh** (#1960, Unity's `MeshCollider.sharedMesh`, Unreal's `UCX_`
meshes): a Mesh collider can build from another mesh than the one drawn, usually
a low-poly copy (a Decimate modifier in Blender), so a 15k-triangle chair
collides as a 500-triangle one. Set it from script with
`Physics.SetColliderShape(id, { kind = "Mesh", convex = false, mesh = "Chair_col" })`:
`mesh` is a `path::sub_object` reference, or a bare sub-object of the model the
entity's `Mesh` comes from (or, with the `Mesh` removed, the model of the copy its
collider kept). Without `mesh` the shape builds from the entity's `Mesh`; an
entity whose `Mesh` was removed builds from the copy its collider kept
(`Scene.RemoveComponent`), and with neither the call is an error and changes
nothing. A model gives it per sub-object in its `.meta` sidecar, where an entry of
`colliders` is either the bare kind (`"Chair": "TriMesh"`, its own mesh) or the
kind with its mesh (`"Chair": { "kind": "TriMesh", "mesh": "Chair_col" }`; a
`mesh` naming the entry's own sub-object means its own mesh, and entries that
name each other are read as their own, warned once). The model
inspector's sub-object row and `Assets.SetModelImportSettings`' `colliders`
(`Assets.md`) write it. The collision sub-object is imported for its geometry and
never drawn: spawning the whole model makes no entity for it. Its vertices are
read in the collider's own local space, so it shares its render object's origin.
Physics, the navmesh bake and the collider gizmo all read the collision mesh, and
a concave one on a dynamic body is split as above. Adding or removing the entity's
`Mesh` leaves it in place, as Unity's `sharedMesh` stays when the MeshFilter
changes. A name the model lacks (or one given for a `Mesh` that comes from no
model, or a sub-object that stops loading, on a scene load or a re-import) is
said once in the console and kept with no triangles: the
collider builds from its entity's `Mesh` meanwhile, and from the collision mesh
again once the model has it. `GetColliderShape`'s `mesh` is that reference, `nil`
when there is none.

The **physics material** (Unity: `PhysicMaterial`) sets how a collider grips
and bounces:

- **`friction`** (`>= 0`, default `0.5`): `0` is ice, `1` is rubber on concrete.
- **`bounciness`** (`0`–`1`, default `0`): `0` absorbs an impact, `1` rebounds at
  full speed. A ball dropped from `h` rebounds to about `bounciness² · h`.
- **`friction_combine` / `bounce_combine`** — how two touching colliders'
  values combine: `"Average"` (default), `"Minimum"`, `"Multiply"` or
  `"Maximum"` (case-insensitive; an unknown name is an error). When the two colliders disagree, the later mode in that list wins
  (Unity's priority): a `Maximum`-bounce grenade still bounces off an `Average`
  wall, and a `Minimum`-friction ice floor stays slippery under any boot.
- **`sound_absorption`** (`0`–`1`, default `0.25`) — how much of a sound that meets the
  surface it takes: bare concrete about `0.05`, a curtain about `0.6`. Only
  `Audio.BakePaths()` reads it, for
  [how each room rings](Audio.md#rooms-that-ring-by-themselves), so a change asks for a new
  bake.
- **`sound_blocking`** (`0`–`1`, default `1`) — how much of a sound behind it a wall holds
  back: concrete `1`, wood about `0.5`, glass about `0.25`, `0` lets every sound through.
  With the wall's thickness it sets the [muffle](Audio.md#occlusion), heard at the next cast
  with no bake, and how far through the wall an enemy that hears by
  [`"Paths"`](AIPerception.md#hearing-radius-or-paths) hears a noise.
  A static collider set to `0`, or back from it, does ask for a new one: at `0` the bake does not read it, its absorption neither. Absorption is what does not echo, blocking what does not pass; neither sets
  the other, so a curtain is `0.6` and nearly `0`, bare concrete `0.05` and `1`. A collider
  has one material, so a building that is one mesh has one value for all its walls, each
  still by its own thickness.

`SetPhysicsMaterial` clamps the coefficients into range, errors on a
non-finite one or an unknown mode name, treats an omitted mode as
`"Average"` and keeps the collider's `sound_absorption` and `sound_blocking` when they are left out. Unlike the shape, a material edit reaches the solver on the next
physics step, mid-play included. These values are stored **inline** on the
collider; a family of colliders that should share them names one asset instead
(below), and `SetPhysicsMaterial` on such a collider gives it its own values
again, as Unity's `Collider.material` instances the shared one.

### Physics material assets (#1878)

Unity's `PhysicMaterial` asset: a small JSON file in the project holding the
five fields above (any missing field reads as its default, a value out of range
is clamped), by convention under `assets/materials/` with the extension
`.physmat`. A collider names one by its project path (`SetMaterial`, or the
**Asset** field of the inspector's Collider card, or `Component.Set(id,
"Collider", {material_asset = path})`) and then takes its values instead of its
inline ones. All three refuse a path no asset loads from, and store the path in
one form (trimmed, no leading `./`), so every spelling of one
file names one material. Setting the inline values through `Component.Set`
(`material = {…}`) keeps the asset; only `SetPhysicsMaterial` drops it. Unity's
behaviour throughout:

- **One edit retunes every user.** `SetMaterialAsset` (or editing the values on
  any card that names the asset) rewrites the file, and every collider naming
  it takes the new values on the next physics step, in edit mode and during
  Play. A change made to the file outside the engine is picked up the same way
  while the editor watches the project. The inspector writes the file when a
  drag on a value ends, not on every frame of it.
- **Every hit names its material.** `Raycast` and the single shape casts return the asset's
  path as their 13th value; `RaycastAll`, `RaycastAllNonAlloc`, `SphereCastAll` and each crossing
  of `RaycastThrough` carry it as `material`; a collision callback's `contact`
  names the other collider's as `contact.material` (Unity's
  `hit.collider.sharedMaterial`). It is `nil` for a collider with inline values.
- **A missing asset is not an error.** A path that no longer loads (the file
  deleted, renamed or unreadable) gives the collider the default material, warns
  once in the console, and its hits name no material; saving the scene keeps the
  path as authored, so putting the file back restores it. `GetMaterial` returns
  the authored path either way.
- **One material per collider.** A mesh collider whose mesh has several render
  materials still has one physics material.

The engine stores **no penetration power**: as in Unity, how much a bullet loses
in each material is game data, a Lua table keyed by the asset path and read with
`RaycastThrough`'s `thickness`:

```lua no-run
local WOOD, CONCRETE = "assets/materials/wood.physmat", "assets/materials/concrete.physmat"
-- Once, when authoring:
Physics.CreateMaterialAsset(WOOD, { friction = 0.6 })
Physics.CreateMaterialAsset(CONCRETE, { friction = 0.9 })
Physics.SetMaterial(door_id, WOOD)
-- Per shot: damage lost per metre crossed, by material.
local RESIST = { [WOOD] = 1.0, [CONCRETE] = 2.5 }
local damage = 100
for _, s in ipairs(Physics.RaycastThrough(ox,oy,oz, dx,dy,dz, 100, SHOT, false)) do
  if s.root ~= self_id then
    hurt(s.root, damage)                                  -- the game's own damage call
    damage = damage * math.max(0, 1 - s.thickness * (RESIST[s.material] or 4))
    if damage <= 0 or not s.exit then break end
  end
end
```

0.5 m of wood then 1 m of concrete leave a 100-damage shot `100 · 0.5 · 0`: the
concrete stops it. The same table keys impact decals, particles and sounds.

### Colliders and the parent hierarchy (#445)

Physics works in **world space**; a `Transform` is local to its parent. Every
collider is placed at its entity's world pose (its local pose composed through
all its parents), and a collider's world scale is baked into its shape — so a
collider on a child of a parent at `(10, 0, 0)` with local `(1, 0, 0)` sits at
world `x = 11`. Unity semantics:

- **Compound colliders.** A collider on an entity **without** its own Rigidbody
  joins the **nearest ancestor that has a Rigidbody**: it becomes an extra
  collider on that ancestor's body, at its pose relative to the ancestor. The
  whole compound moves, collides and rests as one body — how a multi-part prop
  or a character's per-bone hitboxes are built. Moving a part's `Transform`
  (script, animator) moves its collider on the body. With no Rigidbody ancestor
  the entity is its own body, as before (static, or an implicit kinematic body).
  A `CharacterController` counts as a body here too: colliders under it ride its
  capsule's body.
- **Hits name the part.** `Raycast`, the shape casts, the overlaps, `ClosestPoint`,
  `ContainsPoint`, trigger and collision events report the entity that **owns the collider**
  that was hit, never the body's root — so a script can tell a head hit from a
  torso hit. A deactivated part's collider stops generating contacts, trigger and
  collision events and is skipped by every query.
- **A child with its own Rigidbody** is its own body. A **dynamic** one is
  driven by physics: its world pose is what the solver says, and a moving parent
  does **not** carry it — each physics step writes the body's world pose back
  into the child's *local* `Transform`, relative to wherever the parent now is
  (after its parent moves `+10` on x, the child's local x drops by 10).
  A **kinematic** one is transform-driven, so it follows its parent like any
  other child. Static bodies are never written back.
- **Hierarchy changes apply on the next physics step.** Reparenting, adding or
  removing a Collider or Rigidbody, or activating/deactivating a collider
  rebuilds just the affected bodies at the start of the next fixed tick.

### Per-bone hitboxes (#464)

A skinned character's damage model is per body part: a head, a chest, limbs.
`Physics.GenerateHitboxes(id)` (or **Generate Hitboxes** on the inspector's Mesh
card) fits one collider per bone of `id`'s skinned mesh and returns
`{ bone_name = hitbox_id }`:

- **Fitted from the skin.** Each vertex belongs to the bone it is weighted to
  most. A bone's hitbox is the box around its vertices in the bone's own frame:
  a **capsule** along the longest side, or a **box** when the cross-section is
  flat (a chest, a pelvis, a hand). A bone spanning less than `min_size` (model
  units, so metres under a Blender export's 0.01 `Armature` too; default `0.08`) — a finger, an eye, a twist bone — hands its vertices to
  its parent, so the hand's hitbox covers the fingers. `bones = {"head", ..}`
  limits generation to those bones (the others fold into their nearest listed
  ancestor). Same skin, same hitboxes: regenerating refits the existing ones in
  place (each keeps its physics material) and removes those that no longer qualify. In Play that removal waits for
  the tick's destroy phase, as `Scene.DestroyEntity` does, so a script under a
  dropped hitbox gets its `OnDisable`/`OnDestroy` (#1298). Until then the
  hitbox lookups skip it, as they skip one under a bone a `Scene.DestroyEntity`
  queued (a `Ragdoll.Build` or `GenerateHitboxes` in the same tick sees no
  hitbox for that bone), but its entity is still readable and physics queries
  (`Raycast` and the rest) still hit its collider until the destroy phase.
- **On a child of the bone.** Each hitbox is an ordinary entity named `Hitbox`
  under its bone, carrying a plain `Collider`, so it stays hand-tweakable
  (`SetColliderShape`, `Transform.*`). Bones are rebuilt from the model on load,
  but a child of a bone is saved and re-attached to its bone by name, so the
  hitboxes survive save/load and a re-exported model.
- **On the `Hitbox` layer.** The layer (`layer = ".."` to choose another) is
  created on first use in a free slot, with every Collision Matrix cell off:
  hitboxes never push, block or trigger anything — a `CharacterController`
  walks through them — and only answer queries. An existing layer of that name
  keeps the matrix the project gave it.
- **They follow the animation.** The Animator moves the bone, the bone carries
  the hitbox. After the tick's last bone writer (`LateUpdate`), every collider
  under a bone is moved to its bone's pose for queries, so a cast in the next
  `Update` hits the pose that was on screen.

**Hits name the bone and the character.** `Raycast` and the single shape casts return the
struck `bone` (the hit entity itself when it is a bone, else its nearest bone
ancestor; `nil` off a skeleton), its `bone_name` (the glTF joint name) and `root`, the top of the hit entity's hierarchy
(Unity's `Transform.root`: the character). `RaycastAll`, `SphereCastAll` and `RaycastThrough`
entries carry `bone`, `bone_name` and `root`.

**Convention: the capsule moves, the hitboxes take the shots.** Put the
character's movement capsule (its `CharacterController` or collider) on a layer
the shot's `layer_mask` leaves out, and the hitbox layer in it:

```lua no-run
local SHOT = (1 << Layers.NameToIndex("Default")) | (1 << Layers.NameToIndex("Hitbox"))
local hit, id, dist, px, py, pz, nx, ny, nz, bone, part, root =
  Physics.Raycast(ox, oy, oz, dx, dy, dz, self_id, SHOT)
if hit and bone then  -- reaches the character's OnTakeDamage; event.hit.bone_name is "head", "spine", ...
  Damage.ApplyPoint({ id = id, point = { x = px, y = py, z = pz }, bone = bone, bone_name = part,
    root = root }, part == "head" and 4 or 1, dx, dy, dz)  -- multipliers are game-side Lua
end
```

A hitbox under a dynamic `Rigidbody` joins its body as a compound part and
takes a share of its mass; a character driven by a `CharacterController`
(kinematic) is unaffected. **Ragdolls** (#466) turn the hitboxes into jointed
bodies: see [`Ragdoll`](Ragdoll.md). A ragdolled hitbox moves to the `Ragdoll`
layer, so a shot that should hit corpses adds that layer to its mask.

### Mass, and forces at a point (#466)

A Rigidbody's **mass** (kilograms, default `1`) is its body's mass, whatever the
size of its colliders (Unity's `Rigidbody.mass`): it is spread over the body's
solid colliders in proportion to their volume (a trigger carries none), which
also sets the body's centre of mass and inertia. `Physics.SetMass(id, kg)` sets
it (`GetMass` reads it back), and changing it during Play takes effect on the
next step. So do `SetKinematic` and an entity's layer: the body
switches class in place (keeping its joints, and its contacts with dynamic bodies), and a collider follows
its layer's Collision Matrix row.

### Drag and angular drag (#2062)

A Rigidbody's **drag** (default `0`) and **angular drag** (default `0.05`) are
Unity's `Rigidbody.drag` and `angularDrag`: each tick the body's linear velocity
is scaled by `1 / (1 + dt · drag)` and its spin by `1 / (1 + dt · angularDrag)`.
Drag gives a falling body a terminal speed and slows debris in the air; the
default angular drag is what brings a ball or a round prop rolling on the floor to rest,
where `0` lets it roll for good. (A `Cylinder` collider rolling on its side is the
exception today: the physics engine feeds it energy faster than the default drag
takes it out, #2071, so give a barrel a box collider until that is fixed.) Both are floored at `0`, saved with the scene, shown in
the inspector's Rigidbody card, and a change in Play takes effect on the next
step. `Component.Set(id, "RigidBody", { drag =, angular_drag = })` writes them
too.

```lua with=crate:RigidBody
Physics.SetDrag(crate, 0.5)
Physics.SetAngularDrag(crate, -1)                 -- floored at 0
assert(Physics.GetDrag(crate) == 0.5 and Physics.GetAngularDrag(crate) == 0)
Component.Set(crate, "RigidBody", { angular_drag = 0.05 })
```

### Frozen axes (#3215)

A Rigidbody's position and rotation can each be frozen on X, Y and Z (Unity's
`Rigidbody.constraints`): a pillar that must stay upright, a crate that slides on one
plane, a turnstile that turns on one axis. The names are Unity's: `"FreezePositionX"`,
`"FreezePositionY"`, `"FreezePositionZ"`, `"FreezeRotationX"`, `"FreezeRotationY"`,
`"FreezeRotationZ"`, and the groups `"FreezePosition"`, `"FreezeRotation"`, `"FreezeAll"`
and `"None"`, case-insensitive.

```lua with=crate:RigidBody
Physics.SetConstraints(crate, { "FreezeRotationX", "FreezeRotationZ" })   -- stays upright
assert(#Physics.GetConstraints(crate) == 2)
Physics.SetConstraints(crate, "None")
Component.Set(crate, "RigidBody", { freeze_position = { false, true, false } })   -- x, y, z
assert(Physics.GetConstraints(crate)[1] == "FreezePositionY")
```

- **The axes are the world's**, for position and rotation alike. Freezing on the body's own
  axes would differ only for a tilted body with some, not all, of its rotation frozen.
- **Forces, impulses, contacts and joints do not move a body along a frozen axis**, and a
  velocity written along one reads back `0` after the step. What is held is the body's
  centre of mass: one that is off the entity's origin still lets the origin swing around it
  while the body turns.
- **The Transform does move it.** `Transform.SetPosition` lands along the frozen axes and
  `Transform.SetRotation` when any rotation axis is frozen (a player with its rotation frozen
  is turned by its script). Everywhere else the simulation owns a dynamic body's pose, and
  only `Transform.Teleport` moves it. A skinned model's bone is the exception: its Transform
  is the Animator's.
- A body frozen on all six acts as an immovable one, but stays dynamic: a
  `CharacterController` does not step up onto it, as onto no dynamic body.
- A kinematic body goes where its Transform says, frozen or not.
- A joint whose anchor a frozen body cannot reach stays stretched, and settles.

The locks are saved with the scene, shown as six boxes on the inspector's Rigidbody card, and
a change in Play wakes the body and takes effect on the next step.

`AddImpulseAtPosition(id, jx, jy, jz, px, py, pz)` applies an impulse (N·s) at a
world point — Unity's `AddForceAtPosition(…, ForceMode.Impulse)`. It changes the
body's velocity by `J / mass` and its angular velocity by the torque
`(point − centre of mass) × J` through the body's inertia, so a push off-centre
spins it. `AddForceAtPosition` is the continuous-force version (`F · fixedDeltaTime`
per call, like `AddForce`). Both are no-ops on a kinematic body or without a
Rigidbody; outside Play only the linear part applies. Pass the hit point a
`Raycast` returned:

```lua no-run
local hit, _, _, px, py, pz, _, _, _, bone, _, root = Physics.Raycast(ox, oy, oz, dx, dy, dz, me, SHOT)
if hit and bone then
  Ragdoll.Enable(root)                                   -- first: Enable sets each body's velocity
  Physics.AddImpulseAtPosition(bone, dx * 80, dy * 80, dz * 80, px, py, pz)
end
```

### When rapier panics, and when Play starts paused (#1797, #1795)

- **A panic inside rapier's pipeline doesn't end the game.** In a shipped
  (release) build the engine throws the rapier world away and builds it again from
  the scene at once, as a scene load does, and the game keeps running. The console
  logs one error naming the play frame and the panic's message; a cause that stays
  in the scene panics every step, and each one after the first collapses into one
  counted line (`Physics: rapier panicked again (…) (×N)`). That step reports no
  physics events. The rebuild keeps each joint's rest pose and limits, and the
  pairs that were touching or overlapping, so the next step fires `Enter` and
  `Exit` from a real comparison: a pair still touching doesn't enter again, and
  one that separated exits. Sleep and solver warm-starting start over. A debug
  build (and every test) still panics, so the bug is seen rather than hidden. The
  sync before the step and joint breaking run outside the catch.
- **Play starting paused** (`Time.SetTimeScale(0)` before the first step): until
  the first step with time in it, a paused frame runs no simulation and no
  contact detection. It still pushes the scene into physics and writes the bodies
  back, so `Physics.Raycast` and the overlap queries see the scene. A pair touching
  from the start fires its `Enter` on the first unpaused step, once. The joints
  stay as Play built them, so the game steps exactly as one that never paused.
