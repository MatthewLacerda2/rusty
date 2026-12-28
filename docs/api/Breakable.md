## `Breakable`

A whole that a hit cuts into pieces: a vase, a crate, a window. Unity has no such
component (projects swap in a fractured prefab), so the threshold is **Unreal's** (Geometry
Collections' *Damage Threshold*). A [model made to break](Assets.md) carries one from
import. By hand, add it with `Scene.AddComponent(id, "Breakable")` to a whole whose
**pieces** are its direct children that are inactive and have a `Rigidbody` (give each a
convex collider). An active child stays under the whole.

| Function | Signature | Returns |
|---|---|---|
| `Breakable.Break` | `(id [, { point = {x, y, z} }])` — breaks it now, whatever its thresholds; `point` is where it is struck, the pieces' centre without one | `true` when it broke; `false` when it was broken already, is inactive or being destroyed, has no `Breakable`, or has no pieces (logged once, naming the entity) |
| `Breakable.IsBroken` | `(id)` | whether it has broken |
| `Breakable.GetDamageThreshold` / `SetDamageThreshold` | `(id)` / `(id, damage)` | the damage of **one** hit that breaks it (default `1`). Smaller hits leave no trace: the engine keeps no health ([`Damage`](Damage.md)) |
| `Breakable.GetImpactThreshold` / `SetImpactThreshold` | `(id)` / `(id, impulse)` | the impulse of a collision that breaks it, N·s, as `contact.impulse` reads (default `0`: never) |
| `Breakable.GetImpulse` / `SetImpulse` | `(id)` / `(id, impulse)` | how hard the pieces are pushed out from the point struck, N·s (default `2`) |
| `Breakable.GetLifetime` / `SetLifetime` | `(id)` / `(id, seconds)` | how long a piece stays (default `10`; `0` keeps it) |

Getters return `0` or `false` without a `Breakable`; setters are then no-ops. A negative,
NaN or infinite value is `0`.

### What breaks it

- **A `Damage.*` call** on it, or on anything beneath it, of `damage_threshold` or more. The
  one compared is the nearest `Breakable` from the entity struck upward. A script that
  receives the hit answers first, and what its `OnTakeDamage` returns is compared, so armour
  that returns `0` holds, and so does a whole the script destroyed with
  `Scene.DestroyEntity`. Damage of zero or less never breaks.
- **A collision** whose impulse in one tick is `impact_threshold` or more. Resting weight
  counts too: a body carries `mass × 9.81 / 60` N·s a tick. A 1 kg vase dropped 1 m lands
  with about 4.4.
- **`Breakable.Break`.**

### The break, in order

1. The hit; for a collision, the physics step.
2. `OnTakeDamage`, for a `Damage.*` call.
3. The break. The whole's `Mesh`, `Rigidbody` and `Joint` are removed, its collider is
   deactivated, and its LOD levels are too; the entity stays, for its scripts. Each piece
   moves to the top of the hierarchy where it stood, no longer Static, and turns on with the
   velocity the whole had at that place, also when a moving kinematic body or
   parent carried it. `impulse` is added, away from the point: shared by the pieces' mass,
   it is `impulse / mass` m/s at the point, falling in a line to nothing a whole's diagonal
   away. A blast then pushes each piece as it would any body: its
   full `impulse`, scaled by the falloff at that piece, so a light piece flies far. The push
   of a blast or an `ApplyPoint` reaches the pieces too when the whole's own `OnTakeDamage`
   broke it with `Breakable.Break`.
4. [`OnBreak(id, point)`](index.md) on the whole's scripts, once.

All of it lands on the tick of the hit. A script's hit comes before that tick's physics, so
the pieces already move in it. An impact is read after the step: the pieces take the
velocity the whole had **before** the contact, and move from the next tick.

### The pieces afterwards

A piece falls asleep when it settles, and is destroyed `lifetime` seconds after the break,
counted in ticks of 1/60 s: `Time.SetTimeScale` does not stretch it, and a scale of `0`
stops it. At most **256** are alive, over every loaded scene. A break past that destroys the
settled ones first, oldest first, and one still moving only when no settled one is left.

A loose piece carries a `Breakable` of its own, whose `loose` field
([`Component.Get`](Component.md)) is its age in ticks: set its lifetime with
`Breakable.SetLifetime(piece, 0)` to keep that one. A piece with pieces beneath it breaks
again.

- **Stop** restores the whole. A scene document keeps a broken whole broken, its pieces
  where they lie with the time they have left; a prefab keeps a whole and its pieces.
- **An additive scene's** pieces belong to it, and leave with it.
- **Static.** A whole marked Static breaks all the same. Its baked light stays as baked: its
  shadow remains until the next bake. The navmesh follows the collider, as it does any
  static change in Play.

```lua with=vase:Breakable
Breakable.SetImpactThreshold(vase, 3)     -- a fall off a table breaks it
Breakable.SetLifetime(vase, 30)
```

```lua no-run
-- crate.lua: what was inside
function Crate.OnBreak(id, point)
  Audio.PlayAt("assets/sounds/crack.wav", point.x, point.y, point.z)
  Scene.Instantiate("assets/prefabs/ammo.prefab", Transform.GetPosition(id))
end
```
