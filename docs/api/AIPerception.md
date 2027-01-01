## `AIPerception`

What an agent **knows**: Unreal's AI Perception (`UAIPerceptionComponent` with the
*Sight*, *Hearing* and *Damage* senses, #1900). Unity has no perception system, so this
follows Unreal. A bot that reads `Transform.GetPosition(player)` knows where the player
is through walls; a bot with an `AIPerception` knows only what it saw, heard or was hit
by, and where that was. Feed what it knows to an [`EnvironmentQuery`](EnvironmentQuery.md)
and a state machine.

Add one with `Scene.AddComponent(id, "AIPerception")` (alias `Perception`). Its settings
save with the scene; what it knows is runtime state, empty on load and on Play. The
senses run **only during Play**: outside it (a console call in edit mode) `ReportNoise`
hears nothing and returns `0`, and a hit is not sensed.
`Debug.Snapshot` reports it as `ai_perception`, with the known and in-sight target ids.

### The senses

- **Sight**, stepped every fixed tick after physics and animation. A **sight target** is
  an active, non-static entity on the perceiver's `sight_mask` with a body to see (a
  `Collider` or a `CharacterController`), not the perceiver's own body (under it, or
  above it: a perceiver on a `Head` child never sees its character), and not under
  another active, non-static body, whatever that body's layer (a character's hitboxes
  are the character). Static entities are the
  level and are never targets. A target is **seen** when it is within `sight_range`
  (once seen, `lose_sight_range`), inside the view cone (`sight_angle` degrees either
  side of the entity's forward, +Z; 180 sees all round), and one ray from the eye
  (`eye_height` above the origin) to the target's bounds centre meets no collider on
  `blocking_mask` (the perceiver's own body, the target, and their descendants, never
  block; nor do triggers).
  Rays are **budgeted**: 64 a tick across every perceiver (Unreal's
  `MaxTracesPerTick`), served round-robin over the (perceiver, target) pairs in id
  order, from where the last tick stopped. A pair not traced this tick keeps its last
  answer, so 30 bots on a Dust2-sized map cost a bounded amount, and each pair is traced
  at least every `ceil(pairs / 64)` ticks. Out of range or out of the cone costs no ray.
- **Hearing**: `ReportNoise(x, y, z, loudness, opts)`. Every active perceiver in reach,
  `hearing_range × loudness`, hears it: by distance alone or along the level's sound paths,
  as its `hearing_mode` says (*Hearing: Radius or Paths*, below). The engine never reports a noise itself: playing a sound is not a noise,
  because the game decides what an enemy reacts to. A gun script calls `ReportNoise`
  beside its `Audio.PlayAt` call. The instigator's own hierarchy (the bot that fired, its body,
  its gun) does not hear its noise. Its last-known position is the noise's point (a
  grenade is heard where it lands, not where its thrower stands), as in Unreal.
- **Damage**: every [`Damage`](Damage.md) `Apply` / `ApplyPoint` / `ApplyRadial` hit
  is sensed by the nearest active entity from the one struck upward that has an
  `AIPerception` (a hitbox under a bone is the character's), whether or not a script
  receives the damage. It is placed where the instigator **stands** when the instigator
  is alive, else at the hit point (`ApplyPoint`), the blast origin (`ApplyRadial`) or
  the struck entity (`Apply`); `amount` is the damage dealt, before handlers, and `tag`
  the damage type. An `ApplyRadial` blast is sensed **once per perceiver**: walking up
  from each struck collider, with the **largest** amount any of its colliders took (a
  bot of five hitboxes hears one blast, not five). A hit whose instigator is the
  perceiver's own hierarchy (its own grenade) is not sensed.

### Hearing: `Radius` or `Paths`

Each perceiver chooses, with `SetHearingMode`:

- **`"Radius"`** (the default): within reach of the entity's origin, it hears. **Walls do not
  block it**, as in Unreal. It hears in the `ReportNoise` call.
- **`"Paths"`**: walls and doors count, along the [sound paths](Audio.md#sound-paths)
  `Audio.BakePaths()` saved with the level. Its ear is at `eye_height`, and it hears a noise by
  the first of these that is within reach:
  1. a **clear straight line**, by its length;
  2. the **shortest way round**, by its length, stretched at each bend by what the bend takes
     of a sound: twice as long for each right angle;
  3. **through the wall**, by the straight length over the part of the sound its material and
     thickness let through, as the [muffle](Audio.md#occlusion) has it: 9.12 dB times the
     highest [`sound_blocking`](Physics.md) on the line, and 12 dB times `sound_blocking` for
     each metre of solid. 10 m sound as 13 through thin glass (`0.25`), as 29 through a thin
     sheet of concrete (`1`), as 114 through a metre of it.

  Walls are the **static** colliders, whatever their layer, as for the bake; what moves muffles
  nothing. A shut [`AudioPortal`](AudioPortal.md) shuts its doorway to enemies too, and straight
  through it counts as a thin sheet of `1`, whatever the door is made of. A perceiver
  or a noise outside every baked zone has no way round: the line or the wall.

Either way the noise is placed at its point. A perceiver that heard it by a way round also gets
**`info.via`** `= { x, y, z }`, the last opening on that way (a doorway, or where two loaded
scenes meet), about head-high in the opening: watch it, or go there first. `via` is `nil` for a
noise heard straight, through a wall, or round a corner of one zone.

**It reads the bake and the colliders, never the audio setting**: with sound off, on `Simple` or
headless, enemies hear the same. The 12 dB a metre is fixed for them: the `loss_per_metre` of
`Audio.SetOcclusionSettings` changes what the player hears alone. In a level with no bake a
`"Paths"` perceiver hears by `"Radius"`, and one console line says so.

**When.** `"Paths"` perceivers are asked at the tick's perception step, so `ReportNoise` does
not count them, and `OnPerceptionUpdated` still fires that tick. The work is bounded: one search
a noise, shared by its perceivers, about 512 rays and a fixed amount of searching a tick. What
is left goes on next tick, in the order reported, with the point, loudness and instigator it was
made with. A noise answered later than something newer about its target (a hit, a sighting, a
`Forget`) still fires its update but does not replace what is known. A door that swings
meanwhile counts for the perceivers still to be asked. Past 64 waiting noises the newest are
dropped, and one console line says so. A noise no `"Paths"` perceiver is in reach of costs no
ray. A `"Single"` load and Stop drop what waits.

```lua with=bot
AIPerception.SetHearingMode(bot, "Paths")
local Guard = {}
function Guard.OnPerceptionUpdated(id, target, info)
  if info.sense == "hearing" then
    local to = info.via or info -- the door it heard the noise through
    NavMeshAgent.SetTarget(id, to.x, to.y, to.z)
  end
end
```

### What it knows

One **known target** per entity, as a table: `{ id, sense, x, y, z, age, sensed, tag,
amount, via }`. `sense` is `"sight"`, `"hearing"` or `"damage"`, the sense that placed it;
`x, y, z` is the **last-known position**: where the target **stood** when seen, or
where the instigator stood at the hit (its feet: a `NavMeshAgent`'s, else the bottom of
its `CharacterController` capsule or collider, the same point an
[`EnvironmentQuery`](EnvironmentQuery.md) context reads), or the noise's point; `age` is seconds since it was
last sensed; `sensed` is true while it is sensed this tick (in view now, or heard or hit
this tick); `tag` is the noise's tag or the damage type; `amount` the damage of a hit;
`via` the opening a noise came by (*Hearing*, above), else `nil`.
While a target is in view, sight keeps its entry: a noise it makes is still reported
(the update fires) but does not move its last-known position.

An entry not sensed ages on the fixed tick and is **forgotten** once its age passes its
sense's max age (`sight_max_age`, `hearing_max_age`, `damage_max_age`; `0` keeps it
forever). A noise or hit with no instigator, or one destroyed since, is sensed (its
update fires with a `nil` target) but stored under nobody: a known target is an entity.

### Updates

`OnPerceptionUpdated(id, target, info)` (Unreal's `OnTargetPerceptionUpdated`), on the
perceiver's scripts, with `info` the known-target table above, fires when a target is
**gained** (first sensed, or seen again after not being), when it is **lost** from
sight (`info.sensed == false`; it stays known at its last-known position), when it is
**forgotten** (`info.forgotten == true`; it is gone), and for **every** noise and hit,
so a script reacts to each gunshot. Updates are dispatched once a tick, after the
perception step and before `LateUpdate`, perceivers in id order. A noise reported in
`LateUpdate` is dispatched the next tick.

```lua with=bot,player
local Bot = {}
function Bot.OnPerceptionUpdated(id, target, info)
  if target == player and info.sense == "sight" and not info.sensed then
    -- Lost the player: go where it was last seen.
    NavMeshAgent.SetTarget(id, info.x, info.y, info.z)
  end
end
```

| Function | Signature | Returns |
|---|---|---|
| `AIPerception.GetKnown` | `(id)` | an array of known-target tables, nearest the perceiver first, ties by id (empty without the component) |
| `AIPerception.Get` | `(id, target)` | that target's known-target table, or `nil` when it isn't known |
| `AIPerception.CanSee` | `(id, target)` | `true` when the target is seen at the last sight step |
| `AIPerception.ReportNoise` | `(x, y, z, loudness [, opts])` | the number of perceivers that heard it in the call, those that hear by `"Paths"` not counted. `opts.instigator` is who made it, `opts.tag` a free string (`"gunshot"`, `"footstep"`). A non-finite point or loudness, or a negative loudness, is an error |
| `AIPerception.Forget` | `(id [, target])` | — drops one known target, or all; no update fires, and a target still in view is seen again on the next step |
| `AIPerception.GetSightRange` / `SetSightRange` | `(id)` / `(id, metres)` | where sight starts (default 20); the lose-sight range is raised to it |
| `AIPerception.GetLoseSightRange` / `SetLoseSightRange` | `(id)` / `(id, metres)` | how far a seen target is kept (default 25), never below the sight range |
| `AIPerception.GetSightAngle` / `SetSightAngle` | `(id)` / `(id, degrees)` | the view cone's half-angle (default 60), clamped to 0–180 |
| `AIPerception.GetEyeHeight` / `SetEyeHeight` | `(id)` / `(id, metres)` | where the sight ray starts above the origin (default 1.6) |
| `AIPerception.GetSightMask` / `SetSightMask` | `(id)` / `(id, mask)` | the layers a target may be on (default all) |
| `AIPerception.GetBlockingMask` / `SetBlockingMask` | `(id)` / `(id, mask)` | the layers that block sight (default `1`, the `Default` layer) |
| `AIPerception.GetHearingRange` / `SetHearingRange` | `(id)` / `(id, metres)` | how far a noise of loudness 1 carries (default 30) |
| `AIPerception.GetHearingMode` / `SetHearingMode` | `(id)` / `(id, mode)` | `"Radius"` (default) or `"Paths"`, in any case; another name is an error |
| `AIPerception.GetSightMaxAge` / `SetSightMaxAge` | `(id)` / `(id, seconds)` | how long a target is remembered out of sight (default 5; 0 = forever) |
| `AIPerception.GetHearingMaxAge` / `SetHearingMaxAge` | `(id)` / `(id, seconds)` | how long a noise is remembered (default 3; 0 = forever) |
| `AIPerception.GetDamageMaxAge` / `SetDamageMaxAge` | `(id)` / `(id, seconds)` | how long a hit is remembered (default 5; 0 = forever) |

A setter refuses a value the setting would not keep with an error: a negative or
non-finite distance or age (a max age of `0` means forever, so a negative one is never
read as it), a non-finite eye height, a NaN angle. Getters return `0` (`"Radius"` for the mode) without the component (or for a `nil` or dead id);
setters are then no-ops, and a setter (or `Forget`) given a `nil` id is an error.
