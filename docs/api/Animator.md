## `Animator`

Drive an entity's animation clips. Clips are imported from the entity's skinned
glTF mesh (its `animations`), plus any its model borrows from another humanoid
rig, retargeted at import ([`Assets.SetHumanoid`](Assets.md#humanoid-retargeting));
the named `clip` selects one to play. `Scene.Instantiate(modelPath)` gives each skinned
entity that has at least one clip an `Animator` already playing the model's first clip;
a model with no clips gets none. A keyframe
sampler poses the skeleton each fixed step, so playback — including a looping
clip's wrap — is deterministic. A non-looping clip's playhead stops at its ends
(#1362): it holds the last frame, and played in reverse (a negative speed) it
moves back from the end at once and holds the first frame at the start.

The `Set*` parameter setters write the animator's named, typed **graph
parameters** (Unity's Animator parameters): the variables the animation graph's
transition conditions read each fixed step to decide state changes (#312).
A parameter is created on first set; once a name holds a type, a set of a
*different* type is ignored (a console warning, never an error). Parameter
values are saved with the entity, and `Debug.Snapshot` reports them under the
animator's `parameters` key.

**Animation graphs (#316).** An animator may reference an **`AnimationGraph`**
asset (a `.animgraph` file, #315) — a state machine whose nodes each play one
clip or a blend tree (below) and whose edges carry conditions over the parameters above. While a graph
is assigned and enabled, the engine evaluates it automatically each fixed step:
the **active node's** outgoing edges are checked in authored (priority) order,
and the **first** edge whose conditions *all* hold fires — a crossfade into the
target node's clip over the edge's `transition_duration` (0 is a hard cut),
adopting the target's `is_loop` flag and per-node speed (stacked on the
component's own speed multiplier). A `Trigger` condition on the fired edge is
consumed (auto-cleared) exactly once. An edge with no conditions never fires on
its own — jump it explicitly with `PlayNode`. On the first step after a graph
is assigned, the animator **binds** it: declared parameter defaults are seeded
(values a script already wrote win) and the entry node starts. Scripts just set
parameters; the character animates itself. `Debug.Snapshot` reports the binding
under the animator's `graph` / `graph_enabled` / `node` keys, and the graph
path + active state are saved with the entity.

| Function | Signature | Notes |
|---|---|---|
| `Animator.Play` | `(id, clip)` | Hard-cut the base layer to `clip` from its start (also releases a `Pause`). Raw clip-level control: it does not consult the graph — jump graph states with `PlayNode`. Logs nothing on success; when the entity's mesh has clips and none is named `clip`, it warns in the console (repeats collapse into one counted line). |
| `Animator.PlayAnimation` | `(id, clip)` | Like `Play`, but honest and queryable: returns `true` only when the entity's mesh actually carries a clip named `clip` (and an animator to play it); `false` otherwise, without side effects (`Play` on a missing clip still takes over the base layer: the old motion stops, the playhead resets and `GetClip` returns the missing name, so a clip that loads later plays, #1386). |
| `Animator.Crossfade` | `(id, clip, duration)` | Blend out of the current clip over `duration` seconds (a zero/negative duration, or a fade into the current clip, degrades to `Play`). Warns on an unknown clip as `Play` does. |
| `Animator.Stop` | `(id)` | Halt playback (freezes the pose). |
| `Animator.Pause` | `(id)` | Hold the playhead where it is: the pose freezes but playback stays active (a hold, not a `Stop`). |
| `Animator.Resume` | `(id)` | Release a `Pause`, continuing from the held playhead. |
| `Animator.SetLooping` | `(id, loop)` | `loop = true` wraps the playhead at the current clip's end so it repeats seamlessly (idle/run/walk cycles); `false` (the default) holds the last frame (for a blend tree too, whatever its node's `is_loop`). Persists across `Play`/`Crossfade`; entering a graph node overwrites it with the node's `is_loop`. |
| `Animator.SetSpeed` | `(id, speed)` | Set the animator's playback-speed multiplier (Unity's `animator.speed`): it scales every layer, on top of each graph node's own speed. Set from `Update` it applies in the same fixed step (scripts update before animation), from `LateUpdate` the next one. `1` is authored speed, `2` double, `0` holds the pose; negative plays backwards: a looping clip wraps, and a non-looping one moves back from its end at once and holds its first frame at the start (#1362). Persists across `Play`/`Crossfade` and graph transitions. NaN or infinity raises a Lua error and keeps the old speed. |
| `Animator.GetSpeed` | `(id)` | The animator's playback-speed multiplier, or `nil` when the entity has no animator. |
| `Animator.SetBool` | `(id, name, value)` | Set the `Bool` parameter `name` (e.g. `Animator.SetBool(id, "isGrounded", true)`). |
| `Animator.SetFloat` | `(id, name, value)` | Set the `Float` parameter `name` (e.g. `Animator.SetFloat(id, "speed", 4.2)`). |
| `Animator.SetInt` | `(id, name, value)` | Set the `Int` parameter `name` (truncating: Lua numbers convert to a 32-bit integer). |
| `Animator.SetTrigger` | `(id, name)` | Latch the one-shot `Trigger` parameter `name`. The graph evaluator auto-clears it the moment it fires a transition; until then an unconsumed trigger stays latched — scripts never reset it by hand. |
| `Animator.SetGraph` | `(id, path)` | Assign the `.animgraph` asset at `path` to drive this animator (`""` clears it). Resets the active state, so evaluation re-binds — seeding declared defaults and entering the new graph's entry node — on the next fixed step. |
| `Animator.SetGraphEnabled` | `(id, enabled)` | Pause/resume graph auto-evaluation. Disabled, the graph is inert data and the animator stays under direct `Play`/`Crossfade` control; re-enabling resumes from the same active node. |
| `Animator.PlayNode` | `(id, node [, layer])` | Jump straight to the named graph node (state) of `layer` (default: the base layer), bypassing all conditions: a hard cut into its clip or blend tree, adopting its loop flag and speed. Returns `true` on success; `false` (with a console warning for a bad graph, unknown layer or unknown node) otherwise. |
| `Animator.GetBone` | `(id, name)` | The id of the bone GameObject named `name` (the glTF joint name, e.g. `"hand_r"`) in the entity's skeleton, or `nil` when the entity has no skinned mesh or no such bone. Bones are ordinary entities — see *Bones are GameObjects* below. |
| `Animator.GetClip` | `(id)` | The clip the base layer is playing (`""` before any has played), or `nil` when the entity has no animator. |
| `Animator.SetBoneLength` | `(id, bone, factor)` | Set `bone`'s **length factor**: it multiplies the offset from `bone` to each of its child joints, in every pose, and the hips follow (see *Bone lengths* below). `factor` must be finite and above 0, and `bone` a bone of the entity's skeleton; otherwise a Lua error and no change. `1` (the default) is the model's length. Saved with the animator, by bone name. |
| `Animator.GetBoneLength` | `(id, bone)` | `bone`'s length factor (`1` when none was set, or for a name the skeleton lacks), or `nil` when the entity has no animator. |
| `Animator.GetCurrentNode` | `(id [, layer])` | The active graph node's name in `layer` (default: the base layer), or `nil` when there is no animator/graph/such layer or evaluation hasn't bound it yet. |
| `Animator.GetCurrentTag` | `(id [, layer])` | The active graph node's **tag** in `layer` (default: the base layer), or `nil` when it has none, or there is no animator/graph/such layer or bound node. Read from the graph asset on each call, so a loaded scene's saved node answers before the first step; a script reacting every tick reads `info.tag` in the state callbacks instead. See *State callbacks*. |
| `Animator.SetLayerWeight` | `(id, layer, weight)` | Set an extra layer's weight, clamped to `[0, 1]` (0 hides it, 1 applies it fully); returns `true` when set. `layer` is an index (1 = the first extra layer) or the layer's name. The base layer (0) is always at full weight, so it is refused with a warning, as is an unknown layer. |
| `Animator.GetLayerWeight` | `(id, layer)` | A layer's live weight (`1` for the base layer), or `nil` for an unknown layer. |
| `Animator.AddTwoBoneIK` | `(id, name, root, mid, tip)` | Add (or replace) a **two-bone IK** constraint named `name` over three bones of the entity's skeleton, by bone name: `root` (upper arm / thigh), `mid` (forearm / shin), `tip` (hand / foot). Saved with the animator at full weight; it does nothing until it has a target. Returns `true`; `false` with a warning when the entity has no animator or a bone doesn't exist. See *Inverse kinematics*. |
| `Animator.AddAimIK` | `(id, name, bones [, opts])` | Add (or replace) an **aim chain** named `name`: `bones` lists bone names root → tip (`{"spine", "chest", "neck", "head"}`), and the last bone's aim axis turns toward the target. `opts`: `weights` (each bone's share of the turn, parallel to `bones`; default even), `axis` (`{x, y, z}` in the last bone's local space; default `{0, 0, 1}`, glTF forward), `clamp` (the most the aim leaves the animated aim, in degrees; default 180) and `weight` (default 1). Same return as `AddTwoBoneIK`. |
| `Animator.RemoveIK` | `(id, name)` | Remove the IK constraint `name`, putting back the pose it last wrote; `true` when there was one. |
| `Animator.SetIKTarget` | `(id, name, x, y, z)` | Set constraint `name`'s target to a world-space point (Unity's `SetIKPosition` / `SetLookAtPosition`). Returns `true`; `false` with a warning for an unknown constraint. Targets are runtime state, not saved. |
| `Animator.SetIKTargetEntity` | `(id, name, target)` | Make constraint `name` reach for entity `target`'s live world position every step (a gun's foregrip, the player's head). Same return as `SetIKTarget`. |
| `Animator.SetIKHint` | `(id, name, x, y, z)` | Set a two-bone constraint's **hint** (pole) to a world point: the elbow or knee bends toward it (Unity's `SetIKHintPosition`). Ignored by aim chains. Same return as `SetIKTarget`. |
| `Animator.SetIKHintEntity` | `(id, name, hint)` | Like `SetIKHint`, following entity `hint`'s live world position. |
| `Animator.SetIKWeight` | `(id, name, weight)` | Set constraint `name`'s weight, clamped to `[0, 1]` (Unity's `SetIKPositionWeight` / `SetLookAtWeight`). 0 leaves the animated pose exactly as it was. Saved. Same return as `SetIKTarget`. |
| `Animator.GetIKWeight` | `(id, name)` | Constraint `name`'s weight, or `nil` when there is none. |
| `Animator.SetIKRotation` | `(id, name, x, y, z)` | Set a two-bone constraint's **rotation goal**: the world rotation (Euler degrees, as `Transform.SetRotation` takes one) its tip (hand, foot) turns toward (Unity's `SetIKRotation`). Does nothing until the rotation weight is above 0. Runtime state, not saved. Same return as `SetIKTarget`; `false` with a warning on an aim chain. |
| `Animator.SetIKRotationEntity` | `(id, name, entity)` | Like `SetIKRotation`, following entity `entity`'s live world rotation every step. Separate from `SetIKTargetEntity`: following an entity's position never turns the tip. |
| `Animator.SetIKRotationWeight` | `(id, name, weight)` | How far the tip turns from where the solve left it toward the goal, clamped to `[0, 1]` (slerp; Unity's `SetIKRotationWeight`). **Default 0**, so a constraint without it behaves as before. Independent of `SetIKWeight`. Saved. Same return as `SetIKRotation`. |
| `Animator.GetIKRotationWeight` | `(id, name)` | Constraint `name`'s rotation weight, or `nil` when there is none. |
| `Animator.SetApplyRootMotion` | `(id, apply)` | Unity's *Apply Root Motion* (off by default): `true` makes the root bone's horizontal travel and yaw move the entity instead of the pose, each unless baked into the pose (below). Saved. See *Root motion*. |
| `Animator.GetApplyRootMotion` | `(id)` | Whether root motion is applied, or `nil` when the entity has no animator. |
| `Animator.SetRootBone` | `(id, bone)` | Name the bone root motion is read from (usually the hips); `""` (the default) is the skeleton's first root joint. A name the skeleton lacks measures nothing and warns once in the console (an agent then moves itself). Saved. |
| `Animator.GetRootBone` | `(id)` | The root bone's name as set (`""`: the first root joint), or `nil` without an animator. |
| `Animator.SetBakeRotationIntoPose` | `(id, bake)` | Unity's *Root Transform Rotation: Bake Into Pose* (off by default): `true` keeps the root bone's yaw in the pose, so the body turns as authored and root motion never turns the entity; its travel is still taken, along the model's facing. Saved. See *Root motion*. |
| `Animator.GetBakeRotationIntoPose` | `(id)` | Whether the root bone's yaw stays in the pose, or `nil` when the entity has no animator. |
| `Animator.SetBakePositionXZIntoPose` | `(id, bake)` | Unity's *Root Transform Position (XZ): Bake Into Pose* (off by default): `true` keeps the root bone's horizontal travel in the pose, so root motion never moves the entity (a NavMeshAgent walks itself); its turn is still taken. Saved. See *Root motion*. |
| `Animator.GetBakePositionXZIntoPose` | `(id)` | Whether the root bone's horizontal travel stays in the pose, or `nil` when the entity has no animator. |
| `Animator.GetRootMotion` | `(id)` | The last fixed step's root motion: `dx, dy, dz, yaw` — the world-space displacement in metres and the turn about the model's up axis in degrees (counter-clockwise seen from above), Unity's `deltaPosition` / `deltaRotation`. Measured whether or not it is applied, so a script can move the entity itself; a part baked into the pose reads zero; `0, 0, 0, 0` while stopped, paused or inactive, and `nil` without an animator. |
| `Animator.SetWarpTarget` | `(id, name, x, y, z [, yaw])` | Set **warp target** `name`: the world-space point the entity's origin ends on when a warp window named `name` ends, and, with `yaw` (degrees, as `GetRootMotion` reports yaw: about +Y, counter-clockwise seen from above), the facing it ends on (Unreal's Motion Warping, Unity's `MatchTarget`). Only the horizontal part of the point is used. Replaces a target of the same name; a name no window carries is kept and does nothing. Returns `true`, or `false` when the entity has no animator. A non-finite number raises a Lua error and changes nothing. Runtime state, not saved. See *Motion warping*. |
| `Animator.ClearWarpTarget` | `(id, name)` | Remove warp target `name`, so its windows play as authored again. Returns `true`, or `false` when the entity has no animator. |
| `Animator.PlayMontage` | `(id, montage [, opts])` | Play a **montage** (#1894) into its slot over the state machine; `true` when it started. `montage` is a montage of the graph or, failing that, a **clip** name played as a one-section montage in `DefaultSlot` with 0.25 s blends, so a quick flinch needs no authoring. `opts`: `rate` (default 1; ≤ 0 is a Lua error), `start_section` (default the first), `slot` (overrides the montage's) and `blend_in` / `blend_out` in seconds (override the montage's own, or the clip fallback's 0.25 s; Unreal's `PlaySlotAnimationAsDynamicMontage`). Whatever the slot was playing is interrupted. An unknown montage, clip, slot or section warns once in the console and returns `false`, and so does an animator whose graph file fails to load (the warning carries the load error): it never falls back to a clip of the same name then. Starts a stopped or paused animator, as `Play` does. See *Montages*. |
| `Animator.StopMontage` | `(id [, slot [, blend_out]])` | Blend out the montage playing in `slot` (every slot's when omitted) over `blend_out` seconds (default: the montage's own); `true` when one was playing. |
| `Animator.IsMontagePlaying` | `(id [, slot])` | Whether a montage plays in `slot` (any slot when omitted). One already blending out no longer counts. |
| `Animator.GetMontage` | `(id, slot)` | The montage playing in `slot` and its current section's name, as two values, or `nil`. |
| `Animator.JumpToSection` | `(id, section [, slot])` | Jump the montage in `slot` (or the first playing one with such a section) to the start of `section`; `true` when it had one. |
| `Animator.SetNextSection` | `(id, from, to [, slot])` | Make section `from` go on to `to` when it ends (`""`: end the montage there) in the montage of `slot` (or the first playing one with a section `from`), Unreal's `Montage_SetNextSection`; `true` when both sections exist. Lasts for this play only. |

### Blend trees (#457)

A graph node can play a **blend tree** instead of one clip: several clips at
once, weighted by one or two `Float` parameters. A child can itself be a
blend tree (see *Nested trees* below). Scripts only set the
parameters (`Animator.SetFloat(id, "speed", v)`); the weights follow each fixed
step. The clips play **phase-synced**: one shared normalized time, each clip
sampled at that fraction of its own length, so a walk and a run blended together
keep their feet in step. The tree's cycle length is the weight-averaged length
of its clips. Clips whose feet land at different fractions are matched by
**sync markers** instead (see *Sync groups and markers* below).

| Kind | Reads | Weights |
|---|---|---|
| `Simple1D` | `parameter` | Children on a line by `threshold`. The two around the value cross-blend linearly (`speed` 0 idle, 2 walk, 6 run: at 4 it is half walk, half run); past either end the end child plays alone. |
| `FreeformDirectional2D` | `parameter_x`, `parameter_y` | Children at `position` points read as directions × speeds (forward, back, strafes, diagonals, an optional idle at the origin). Gradient-band interpolation in polar space, so between forward and a strafe the *direction* turns rather than the speed dropping. |
| `FreeformCartesian2D` | `parameter_x`, `parameter_y` | The same in plain x/y, for two axes that are not a direction (aim pitch × lean). |

The weights always sum to 1. A parameter that is unset reads 0.

```json
{ "name": "Locomotion", "is_loop": true,
  "blend_tree": { "FreeformDirectional2D": {
    "parameter_x": "velX", "parameter_y": "velZ",
    "children": [ { "clip": "Idle",       "position": [0, 0] },
                  { "clip": "WalkFwd",    "position": [0, 2] },
                  { "clip": "WalkBack",   "position": [0, -2] },
                  { "clip": "StrafeLeft", "position": [-2, 0] },
                  { "clip": "StrafeRight","position": [2, 0] } ] } } }
```

A node has a `clip` or a `blend_tree`, never both. The graph refuses to load
when a tree reads a parameter that isn't a declared `Float`, has no children, or
puts two children on the same point.

#### Nested trees (#1746)

A child holds a `clip` **or** a `blend_tree`, exactly one, in any of the three
kinds; a nested tree may read different parameters from its parent's (Unity's
nested `BlendTree` children). Here each direction of a strafe tree is itself a
walk→run tree by `speed`:

```json
{ "name": "Locomotion", "is_loop": true,
  "blend_tree": { "FreeformDirectional2D": {
    "parameter_x": "velX", "parameter_y": "velZ",
    "children": [
      { "position": [0, 1], "blend_tree": { "Simple1D": { "parameter": "speed",
          "children": [ { "clip": "WalkFwd", "threshold": 2 },
                        { "clip": "RunFwd",  "threshold": 6 } ] } } },
      { "position": [0, -1], "clip": "WalkBack" },
      { "position": [-1, 0], "clip": "StrafeLeft" },
      { "position": [1, 0],  "clip": "StrafeRight" } ] } } }
```

- **Weights multiply down the tree**: a clip's weight is the product of the
  weights on its path, so the clips' weights still sum to 1. A child at weight 0
  is skipped with its whole subtree.
- **One phase for every clip**: the whole tree shares one normalized time, and
  its cycle length is the weight-averaged length of all its clips, at any depth.
  When every leaf carries sync markers, the leaves are matched marker to marker
  instead (*Sync groups and markers*).
- **Loading checks every level**, naming the tree's path in the error
  (`blend tree 'Locomotion/children[0]' reads 'speed', which is not a declared
  Float parameter`): undeclared parameters, empty trees, duplicate points, a
  child with both or neither of `clip` and `blend_tree`, and events on a child
  holding a tree. One load reports every problem it finds, at every level.
- Trees nest at most **8 deep**, the node's own tree included. A tree holds its
  children by value, so a graph cannot loop back on itself.

### Layers and avatar masks (#457)

The graph's top-level `nodes`/`edges`/`entry` are the **base layer** (layer 0).
A `layers` list stacks further state machines over it, in order, each with its
own `nodes`, `edges` and `entry`, evaluated each fixed step against the same
shared parameters:

- **`weight`** (0..1, default 1): how much the layer shows. Change it at runtime
  with `Animator.SetLayerWeight`. A one-off action over whatever the character
  is doing (a reload, a flinch, a throw) is a *montage* instead (below).
- **`blending`**: `Override` (default) blends toward the layer's pose by the
  weight; `Additive` adds the layer's motion **measured against that motion's
  first frame** (Unity's default reference pose) — translation offset, rotation
  delta in the bone's local space, scale ratio — scaled by the weight. A clip
  whose bones never leave their first-frame pose adds nothing.
- **`mask`**: bone names, each meaning that bone and its whole subtree
  (`["spine_01"]` is "spine and up"). Empty is the whole body.

A layer only touches bones that are inside its mask **and** keyed by what it
plays; every other bone keeps the pose from the layers below. So an upper-body
layer fires and reloads while the base layer's legs keep running, and an
additive flinch layer stacks on any pose. A trigger can fire a transition in
every layer that reads it in the same step; it is cleared after all layers have
been evaluated.

```json
{ "parameters": { "speed": { "Float": 0 }, "Fire": "Trigger" },
  "nodes": [ ... ], "edges": [ ... ], "entry": "Locomotion",
  "layers": [
    { "name": "UpperBody", "weight": 1, "blending": "Override", "mask": ["spine_01"],
      "nodes": [ { "name": "Aim", "clip": "RifleAim", "is_loop": true },
                 { "name": "Shoot", "clip": "RifleFire" } ],
      "edges": [ { "from": "Aim", "to": "Shoot", "transition_duration": 0.05,
                   "conditions": [ { "Trigger": { "parameter": "Fire" } } ] } ],
      "entry": "Aim" } ] }
```

Layers are addressed by index (0 = base, 1 = the first entry of `layers`) or by
name: `Animator.SetLayerWeight(id, "UpperBody", 0.5)`,
`Animator.GetCurrentNode(id, "UpperBody")`, `Animator.PlayNode(id, "Shoot",
"UpperBody")`. A graph written before layers existed is simply a graph with no
extra layers.

### Animation events (#459)

An **animation event** is a named marker at a time in a clip. When the playhead
crosses it, the animator entity's scripts get `OnAnimationEvent(id, name)` —
Unity's `AnimationEvent`, with a name instead of a payload (switch on it in
Lua). Footsteps on foot-down, the reload's magazine landing, the muzzle flash
on an attack clip's fire frame, a melee window opening and closing: gameplay
lands on the frame the animation shows, not on a timer that drifts from it.

glTF can't carry events, so they are authored on the **graph**: a clip node's
`events`, and each blend-tree clip child's own (a blend-tree node, or a child
holding a nested tree, carries none of its own). `time` is in the clip's own seconds, whatever the playback speed.

```json
{ "name": "Reload", "clip": "RifleReload",
  "events": [ { "time": 0.9, "name": "MagOut" }, { "time": 1.6, "name": "MagIn" } ] }
```

```lua no-run
function M.OnAnimationEvent(id, name)
  if name == "MagIn" then ammo = MAG_SIZE end
  if name == "End" then reloading = false end
end
```

**Exactly once per crossing.** Each fixed step the playhead travels from where
it was to where it is now, and every marker on the way fires once — the start
of the travel counts, the end doesn't, so a marker at `0` fires as the clip
starts:

- A looping clip fires each marker once per loop, across the wrap. A step long
  enough to loop twice fires it twice (at most 16 times per step).
- A step (large `dt`, high speed) that skips over a marker still fires it, once.
- A playhead that stands still (speed 0, `Pause`, `Stop`) fires no marker, even
  parked on one. `"End"` is the exception, below: it can fire with no travel.
- **`"End"`** fires automatically when a **non-looping** clip or blend tree
  reaches its end playing **forwards**: once per pass, since the playhead stops
  there. Reversing away from the end doesn't fire it; a new forward pass that
  reaches the end fires it again. It also fires for a clip started with
  `Animator.Play`, outside any graph. Two cases fire it without forward travel,
  even at speed 0 (#1386): a clip that resolved late (`Play` before the mesh
  carrying it was attached) fires it once on the step its length becomes known
  with the playhead already past it, with no marker replayed; and a
  **zero-length** clip (a single-keyframe pose) fires it on its first step, as
  Unity counts a zero-length state finished once evaluated. A zero-length
  *looping* clip has nothing to wrap at and never ends.
- On a **non-looping** motion, a marker at either end fires on arriving there
  and again on leaving it the other way (reversing from the end, or playing
  forwards from the start); resting on it fires nothing. A marker placed past
  the clip's length sits on its end, so it fires once on arrival whatever the
  step size (Unity keeps events within the clip).

**Which motion fires.** Only what is really playing:

- During a crossfade, the motion being **faded out is silent**; the one coming
  in fires from its first frame: a transition hands the events over.
- In a **blend tree**, only the **dominant clip** fires, so a walk/run blend
  plays one set of footsteps, not two. It is found from the top down: the
  heaviest child at each level (the first on a tie), into a nested tree when
  that child holds one. So a direction split into walk and run still fires
  over a lighter direction (forward 0.6 as walk 0.3 + run 0.3 beats a strafe at
  0.4), and the source doesn't jump as speed changes. A child whose clips the
  mesh doesn't have is passed over, as the pose skips them. A clip reached by
  two paths is weighed per path, not summed. Put the same marker names on each
  child.
- **Extra layers** fire too, while their weight is above 0 (an upper-body
  reload layer fires `MagIn`); a layer at weight 0 is silent.

**When and in what order.** Events fire after the tick's animation step and
ragdoll posing, before `LateUpdate` (Unity fires them during the Animator's
update) — so a handler sees this tick's animated pose, and `LateUpdate` sees
what the handler did. Events crossed in the same step fire in the order the
playheads crossed them, then by layer (base first), then in authored order; the
whole dispatch is deterministic. Events are authored data only: there is no API
to add them at runtime.

### State callbacks (#1901)

The animator's own entity's scripts hear when a graph **state** changes:
`OnStateEnter(id, info)`, `OnStateUpdate(id, info)` and `OnStateExit(id,
info)`, Unity's `StateMachineBehaviour` callbacks. So the graph can be the
character's state machine: a director script feeds parameters, the authored
transitions pick the state, and the script acts on `OnStateEnter` instead of
polling `GetCurrentNode` (the *Enemy AI* recipe in the game guide). Unlike
Unity, nothing is attached to the states: every script on the entity receives
every layer's callbacks and switches on `info.state` or `info.tag`.

| Callback | When |
|---|---|
| `OnStateEnter` | The step a transition into the state **starts**, or a hard cut enters it (`PlayNode`, a 0-second transition, binding the graph's entry nodes). |
| `OnStateUpdate` | Every step the state is active, from the step after its enter to the step before its exit. During a crossfade both states update. Only scripts that define it are called. |
| `OnStateExit` | The step a transition out of the state **ends** (its crossfade completes), or at once on a hard cut away. |

So a crossfade from *A* to *B* fires `Enter(B)` as it starts, `Update(A)` and
`Update(B)` while it blends, and `Exit(A)` the step it ends; a hard cut fires
`Exit(A)` then `Enter(B)` in one step. Re-entering the playing state (a
self-transition, `PlayNode` on the current node) exits it and enters it again.
Every layer fires, whatever its weight, so a game can keep its decision states
on a weight-0 layer of their own, and a stopped or paused animator's states
still update (their `time` holds), as with Unity's speed 0. A raw `Play` / `Crossfade` of a clip changes
no state (the node stays current), though one that ends a crossfade between
two nodes exits the node it was leaving.

`info` is Unity's `AnimatorStateInfo` as a table:

| Field | Meaning |
|---|---|
| `layer` | The layer's index: 0 the base layer, 1.. the extra layers. |
| `layer_name` | `"Base Layer"` for layer 0, else the layer's name in the graph. |
| `state` | The node's name. |
| `tag` | The node's tag, or `nil`. |
| `time` | Seconds of the state's motion played since it entered (clip seconds; a blend tree's cycles × its blended length). Keeps counting across loops. |
| `normalized_time` | `time` over `length`: past 1 on a looping motion's second cycle, held at 1 at a non-looping one's end; 0 while the length is unknown. |
| `length` | The motion's length in seconds (a blend tree's blended length), 0 when unknown. |

`OnStateExit`'s `info` is as the state's last active step left it.

A node's **tag** is Unity's state *Tag*: a name several states share
(`"attack"` on *Aim*, *Fire* and *Burst*), so a script switches on the tag
instead of every name. It is optional and saved only when set:

```json
{ "name": "Aim", "clip": "RifleAim", "is_loop": true, "tag": "attack" }
```

```lua no-run
function M.OnStateEnter(id, info)
  if info.tag == "attack" then action = "shoot" end
  if info.state == "Cover" then action = "take_cover" end
end
```

**When and in what order.** The state callbacks fire with the animation
events, after the tick's animation step and ragdoll posing, before
`LateUpdate`, and before the tick's `OnAnimationEvent`s (so a state's marker at
0 follows its enter). They are found by comparing each layer's active states
after the step with those last reported, so a change made anywhere in the
tick — the graph's transitions, a script's `PlayNode` in `Update` — is heard
the same tick; one made in `LateUpdate` is heard the next. Entities go in id
order; within one, layer by layer (base first), and within a layer every exit,
then every enter, then every update, each in the order the states became
active (the one fading out before the current one, so when a cut and a
crossfade start in one step the last `OnStateEnter` is the current state). The
dispatch is deterministic.

**Who hears them, and when they start over.** A state is reported only to a
script that is awake and enabled (its `OnEnable` has fired) and defines one of
the three callbacks; until one does, nothing is reported. So a bot instantiated
in `Update` hears its entry state enter on its first tick, after its `Awake`,
`OnEnable` and `Start`. A deactivated entity's animator raises none and forgets
its states without an exit; activated again, its states enter afresh after its
`OnEnable` (Unity's default, `keepAnimatorStateOnDisable` off), which is what a
pool of enemies relies on. A scene load or entering Play starts with nothing
reported, so every active state is entered afresh, and `SetGraph` drops the old
graph's states without an exit.

### Sync groups and markers (#1896)

Unreal's **sync groups** and **sync markers**, authored on the graph (no Lua API:
it is data). They keep feet in phase in the two places a blend tree alone can't:
across a transition between two nodes (Walk → Sprint, Stand → Crouch-walk), and
between clips whose feet land at different fractions of their cycles.

```json
{ "name": "Walk", "clip": "Walk", "is_loop": true, "sync_group": "Locomotion",
  "sync_markers": [ { "time": 0.02, "name": "FootL" }, { "time": 0.54, "name": "FootR" } ] }
```

- **Sync markers** name phase points on a clip, in its own seconds, beside its
  `events`: on a clip node, or on a blend-tree child that plays a clip (a node
  or child holding a tree carries none of its own). They fire nothing; they only
  say where in its cycle the clip is. A clip's **phase** is the pair of markers
  it is between and how far along (`FootL` → `FootR`, 40 %); another clip is put
  at the same place between its own `FootL` and `FootR`. A clip without that
  pair takes the normalized time instead (Unreal's length-based sync).
- **A sync group** is a name on a node (`sync_group`). Entering a node of the
  **same group, in the same layer**, as the node being left starts the incoming
  motion at the outgoing one's phase instead of at 0 (a hard cut too). While the
  crossfade blends, the **heavier** motion (the incoming one on a tie, so from
  halfway) plays at its own rate and the lighter one **follows** its phase,
  re-matched every step, so the two can't drift apart however long the fade.
  A non-looping follower, incoming or outgoing, follows until its end (its
  start, played backwards), then holds: a looping leader wrapping round its seam never sends it back. Nodes
  in different groups, or in none, crossfade exactly as without groups: the
  incoming motion from its start. Re-entering the node already playing
  restarts it, as without groups. Entering two nodes of the group before a
  step syncs both to what was playing before the first. Groups don't reach
  across layers.
- **Inside a blend tree** whose every leaf carries markers, the dominant leaf
  (the one whose events fire, *Which motion fires*) leads: every other leaf is
  sampled at the leader's place between its own pair of markers. A leaf whose
  markers repeat the pair (a two-stride run under a one-stride walk) stays on
  the occurrence it is on and plays on from there, one stride per stride of
  the leader, never jumping to another; where each leaf was is runtime state
  on the playback. When the dominant leaf changes, the new leader carries on
  from where it was being sampled, so neither the pose nor the root motion
  jumps, including while the tree fades out through any crossfade, synced or
  not. A tree with markers on some leaves and not
  others syncs by normalized time, and loading it warns in the console.
- **Events stay exact.** A following motion still crosses its own events once
  each: placing it at the matched phase fires nothing, and when a re-match moves
  it back over an event, the event doesn't fire again until it has played back
  past where it was, whether it still follows, leads by then, or plays on
  alone after the fade. Once the direction of play turns round (a negative
  speed set later), nothing is owed: the first crossing the other way fires.
- **Loading checks**, every problem named: a marker with an empty name or a
  negative or non-finite time, two markers on one clip sharing a name *and* a
  time, markers on a node or child holding a tree, and an empty `sync_group`.
  Each marker list is sorted by time on load.

### Montages (#1894)

A **montage** is Unreal's answer to one-off actions over whatever the character
is doing: a reload, a melee swing, a grenade throw, a flinch. Instead of adding
a state, a trigger and two edges to a layer and fading its weight from a script,
the script says `Animator.PlayMontage(id, "Reload")` and hears
`OnAnimationEvent(id, "MontageEnd", info)` when it is over.

**Slots.** A montage plays into a **slot**: a named mask over the body, with a
layer's `mask` and `blending` rules. Slots sit **above every layer**, in the
order the graph's `slots` declares them, and show only while a montage plays in
them, at its blend weight. Every animator also has the implicit full-body
**`DefaultSlot`** (above the declared ones unless the graph declares it), so an
animator with no graph can play a clip as a montage.

**Montages** are declared on the graph, next to the events and masks:

```json
"slots": [ { "name": "UpperBody", "mask": ["spine_01"], "blending": "Override" } ],
"montages": [
  { "name": "Reload", "clip": "RifleReload", "slot": "UpperBody",
    "blend_in": 0.15, "blend_out": 0.2,
    "events": [ { "time": 0.9, "name": "MagOut" }, { "time": 1.6, "name": "MagIn" } ] },
  { "name": "Throw", "clip": "GrenadeThrow", "slot": "DefaultSlot",
    "sections": [ { "name": "Wind", "time": 0, "next": "Hold" },
                  { "name": "Hold", "time": 0.4, "next": "Hold" },
                  { "name": "Release", "time": 0.7 } ] }
]
```

`slot` defaults to `DefaultSlot`, `blend_in` and `blend_out` to 0.25 s. A graph
that fails its checks names the path of each problem
(`montages[1].sections[0].next: no section 'Hodl'`).

**Sections** split the clip by time, in ascending order. Each plays up to the
next section's start (the last one to the clip's end), then goes on to its
`next`: itself loops it, none ends the montage. A montage with no sections is
one section, `"Default"`, spanning the clip. `JumpToSection` and
`SetNextSection` steer it, e.g. hold the throw's wind-up until the button is
released, then jump to `Release`:

```lua no-run
function M.Update(id)
  if Input.GetKeyDown("G") then Animator.PlayMontage(id, "Throw") end
  if Input.GetKeyUp("G") then Animator.JumpToSection(id, "Release") end
end
```

**Playing.** A montage blends in over `blend_in` and out over `blend_out`, on
unscaled time like a crossfade, while its playhead runs at its `rate` times the
animator's speed (a reversed animator holds it; `Pause` and `Stop` freeze it,
events and blends included).
It starts blending out when it is in a section with no `next` and that
section's end is no further than `blend_out` away, so it is gone as the clip
ends (Unreal's default). Playing a montage into a slot that already plays one
**interrupts** it: the old one blends out over the new one's `blend_in`, from
the weight it had (a montage cut off mid-blend-in does not jump to full first).

**Events.** A montage's `events` fire through `OnAnimationEvent` with exactly
the crossing rules above (a looping section fires its markers once per loop),
and like a faded-out motion, a montage that was **stopped or interrupted** is
silent: once `StopMontage` or a new `PlayMontage` in its slot cuts it off, its
markers no longer fire while it fades, so a reload cut off at 1.55 s never
reaches `MagIn` at 1.6 s. One blending out at its own end still fires the
markers left in its clip. Two engine events tell a script where it stands, once
each per montage, also when it is stopped or interrupted:

- **`"MontageBlendOut"`** when it starts blending out (Unreal's
  `OnMontageBlendingOut`);
- **`"MontageEnd"`** when it is fully gone (`OnMontageEnded`).

These two pass `OnAnimationEvent` a third argument saying whose they are,
`{ montage = <name>, slot = <slot>, interrupted = <bool> }` (Unreal's
`OnMontageEnded(Montage, bInterrupted)`); every other event passes `nil`, so a
two-argument handler is unchanged. Check the montage, or a flinch ending
mid-reload, or a re-triggered reload's first `MontageEnd`, clears the wrong
state:

```lua no-run
function M.OnAnimationEvent(id, name, info)
  if name == "MagIn" then ammo = MAG_SIZE end
  if name == "MontageEnd" and info.montage == "Reload"
     and not Animator.IsMontagePlaying(id, info.slot) then
    reloading = false
  end
end
```

A montage fires no `"End"`: that event belongs to the state machine's clips.

**Root motion.** A montage whose slot's mask covers the root bone contributes
root motion the way a layer does (*Root motion*, below): a melee lunge or a
stagger moves the character.

**Runtime only.** What plays in each slot is something a script just did, like
an IK target: it is not saved, and a scene load, a Play/Stop restore and
`Animator.SetGraph` empty every slot without firing anything. A montage keeps
the copy of its montage, slot and clip length it started with, so editing the
`.animgraph` while it plays changes nothing already playing; `PlayMontage`
reads the graph file afresh on each call (as `PlayNode` does), so the next one
plays the edit. `Debug.Snapshot` lists the
playing montages under the animator's `montages` key.

### Root motion (#1745)

A clip whose hips travel can move the character itself (Unity's *Apply Root
Motion*): a lunge, a stagger, a dodge or a walk cycle moves the entity exactly as
far as the feet do, so nothing slides. Turn it on with
`Animator.SetApplyRootMotion(id, true)` (or the inspector's *Apply Root Motion*)
and, when the skeleton's first root joint isn't the one that travels, name the
bone with `SetRootBone`.

Each fixed step the root bone's **horizontal** displacement and its **yaw** (the
turn about the up axis), measured in the model's own Y-up space, are the step's
root motion. A Z-up Blender export (an `Armature` node turned and scaled 0.01
above the mesh) is measured the same way, so it travels what its clip does, in
metres, and turns about the model's up as the entity shows it (#1822). That holds
for the whole model, whose `Armature` entity carries the turn and scale: a mesh
spawned alone by its `path::sub_object` reference has no such parent, so it stands
as the file's mesh does, lying down at 100×, and travels to match. Then:
- a looping clip's wrap doesn't snap back: the travel is split at the seam and
  the pieces chained, so a looped walk keeps walking; a non-looping clip stops
  at its end;
- a clip that turns as it moves curves the entity: each piece is measured in the
  direction the bone faced when it began;
- a blend tree's motion is its clips' motions blended by their weights (a walk
  and a run in step add up to the blended stride), a crossfade blends the
  outgoing motion's into the incoming one's (a looping clip fading out keeps
  looping, so a walk fading to idle doesn't stop dead at its seam), and a layer whose mask covers the
  bone stacks its motion like its pose (override: blended in by weight;
  additive: added, scaled by weight);
- speed, a node's speed and `Time` scale all scale it; a paused or stopped
  animator has none;
- a yaw is measured from the bone's bind facing, so a rig whose hips are bound
  flipped (a Z-up export) still turns the entity.

With root motion applied, the pose holds the root bone at its bind-pose
horizontal position and facing (its height, tilt and the rest of the body play
as authored; vertical motion stays in the pose), and the entity carries the
travel instead. Two switches keep a part in the pose, after Unity's clip import
settings, set on the animator for every clip it plays:
- **Bake rotation into pose** (`SetBakeRotationIntoPose`): the root bone keeps
  its yaw, so the body turns as authored (a punch thrown with the hips stays on
  line) and the step's root motion has no turn. Its travel is still taken, read
  in the model's own frame, since the entity no longer turns with it;
- **Bake position (XZ) into pose** (`SetBakePositionXZIntoPose`): the root bone
  keeps its horizontal travel, so the step's root motion has none; its turn is
  still taken. The kept travel is read in the frame the entity turns, so the
  body stays on its authored path in the world while the entity turns under it.
  With no travel to take, a NavMeshAgent moves itself (the clip's turn still
  turns it).

With both on, the pose plays as authored and there is nothing to take, so the
entity is moved as with root motion off.
`GetRootMotion` reports only the parts not baked into the pose.
What is taken moves the entity in this order of preference:

1. a **CharacterController** on the same entity takes it through `Move`, so a
   wall stops it and steps lift it, as a script's move would. A step shorter
   than its `min_move_distance` is carried into the next one rather than
   dropped, so a slow creep (or slow motion) still creeps;
2. else an active **NavMeshAgent** slides it along the navmesh. The agent still
   plans and steers (its `velocity` is the one it wants, for a script to feed a
   blend tree's `speed`), but it no longer moves itself: the animation does.
   It still turns to face its heading unless `update_rotation` is off. Its
   neighbours' avoidance sees the velocity it really moved at, as an agent
   that doesn't dodge. On an **off-mesh link** the link decides: with
   auto-traverse on, the link carries the agent at its speed and the clip's
   travel is dropped; with it off (a script plays the vault), the clip's
   travel moves the Transform directly, across the gap, until the script
   calls `CompleteOffMeshLink`;
3. else a **dynamic Rigidbody** takes it as velocity, as Unity's
   `OnAnimatorMove` example drives one: its horizontal velocity becomes the
   step's displacement over the step, its vertical velocity is kept (gravity
   still pulls), and the turn becomes its spin about +Y. The physics step
   moves it, so walls stop it; ground friction drags on it as on any sliding
   body, so give a root-moved body a frictionless material for exact travel;
4. else the **Transform** moves by it (a kinematic Rigidbody follows its
   Transform).

Root motion moves the entity only while the animator is **running** (playing,
not paused) and its root bone **is in the skeleton**. Otherwise nothing is
applied, and a NavMeshAgent moves itself at its own speed, so a stopped
animator, an unskinned mesh or a misspelled `SetRootBone` never leaves an
agent frozen. A bone the skeleton lacks warns once in the console.

The motion applies to the Animator's own entity, after the animation step and
before `LateUpdate`. Off (the default), the pose plays as authored and the
entity stays put; `GetRootMotion` still reports what the step would have moved,
for a script that applies it itself. The flag, the bone name and the two bake
switches are saved with the animator; the last delta is runtime state.

### Motion warping

A strike authored against one opponent at one distance stops short of a farther
one and passes through a nearer one. **Motion warping** (Unreal's Motion
Warping, Unity's `MatchTarget`) moves the character during the wind-up so the
strike lands, without sliding feet: inside a **warp window** of the clip, the
root motion is skewed so the entity ends the window on a **target** a script
sets.

A window is authored data, beside `events`, on a **montage** or on a graph
**clip node** of any layer (a node playing one clip; a blend-tree node takes
none):

```json
{ "name": "Jab", "clip": "JabRight", "slot": "DefaultSlot",
  "warps": [ { "name": "Strike", "start": 0.10, "end": 0.32 } ] }
```

`start` and `end` are seconds in the clip, as event times are; a window that
runs past the clip's end ends with the clip. The graph's
checks name a bad one by its path (`montages[0].warps[0]: end before start`): an
empty or repeated name, a negative or non-finite time, an end not after its
start, or windows on a blend-tree node.

`SetWarpTarget(id, name, x, y, z [, yaw])` gives window `name` its target. While
the playhead is inside a window that has one, each step's share of the clip's
**remaining authored travel** to the window's end becomes the same share of the
**remaining offset** from the entity to the target (Unreal's *Skew Warp*):
travel along the authored direction scales, and the sideways error is added in
the same proportion, so the window ends on the target. A `yaw` is reached the
same way from the remaining authored turn. A clip with almost no travel (or
turn) left, such as an in-place strike, spreads the offset evenly over the
window's remaining time instead, so it still closes the distance. Then:
- the warp is **horizontal and yaw only**, as root motion is; height stays in
  the pose. There is no maximum distance: whether a target is close enough to
  warp to is the game's call, made by not setting it;
- it acts on the root motion the step measured, after the bone lengths'
  stride and *Bake Into Pose*: a character with longer legs warps to the same
  point, and a part baked into the pose is neither taken nor warped;
- the offset is measured each step from where the entity stands, so a target
  moved mid-window, or set after the window began, is warped to from there;
- the warped step goes through the same mover as root motion (*Root motion*,
  above): a CharacterController still stops at a wall, and the warp simply ends
  short;
- `Time` scale, the animator's speed and a montage's rate scale it as they scale
  root motion, so slow motion lands on the same point;
- a montage that is stopped or interrupted inside a window stops warping; a
  montage blending in, or a node a crossfade is entering, warps by its weight;
  a node a crossfade is leaving no longer warps;
- a warp stacks as the root motion it was measured on does: a montage or an
  extra layer whose mask covers the root bone warps its own window by its
  weight, and, in `Override` blending, leaves what is below it `1 − weight` of
  its warp, none at full weight (a full-body hit reaction mid-lunge ends the
  lunge's warp); in `Additive` blending what is below keeps all of its warp.
  A layer or montage that does not move the root neither warps nor scales
  anything;
- leaving a window clears nothing: the target stays until `ClearWarpTarget` or
  a new `SetWarpTarget`, so a looping section or state warps on each pass;
- it needs root motion applied: with `SetApplyRootMotion` off, a window with a
  target warns once in the console and plays as authored.

A window with no target plays exactly as authored, and an animator with no
targets measures nothing extra. `GetRootMotion` reports the warped step.
Targets are runtime state, like IK targets: a scene load or Play/Stop clears
them.

**The melee recipe** puts the three tools together. Blend the strike's high,
mid and low variants by the target's height in a blend tree, warp the root to
the stand point `target − reach × direction` during the wind-up, and ramp a
two-bone IK weight on the striking hand over the last frames, so the fist meets
the contact point:

```lua no-run
-- Update, while the Jab montage plays (its "Strike" window ends at contact).
local ex, ey, ez = Transform.GetPosition(id)
local tx, ty, tz = Transform.GetPosition(target)
local dx, dz = tx - ex, tz - ez
local len = math.sqrt(dx * dx + dz * dz)
local reach = 0.9
Animator.SetFloat(id, "strikeHeight", ty - ey)
Animator.SetWarpTarget(id, "Strike", tx - dx / len * reach, ey, tz - dz / len * reach,
  math.deg(math.atan(dx, dz)))
Animator.SetIKTarget(id, "RightHand", tx, ty + 1.4, tz)
Animator.SetIKWeight(id, "RightHand", contactRamp)
```

Re-setting the target each tick follows a moving opponent; a script that wants
the strike committed sets it once when the montage starts.

### Bones are GameObjects (#453)

Instantiating a skinned model spawns its **skeleton as child entities** of the
skinned entity: one entity per joint, named after the glTF joint node, arranged
in the joint hierarchy (Unity's model). Each bone has a `Transform` and nothing
else, and is an ordinary entity in every API — `Transform.*`, `Scene.SetParent`,
`Physics`, the snapshot.

- **The Animator writes the pose.** Each fixed step it writes the sampled local
  Transform of every bone its clips animate, across all layers (a crossfade blends the two poses in
  TRS space: translation and scale lerp, rotation slerps, so limbs keep their
  length). A bone no playing clip animates is left alone (a bone length moves
  its rest: *Bone lengths*, below).
- **Later writers override it, in a fixed order each tick.** The Animator writes
  the clip pose; a ragdolled bone is then put back where its physics body is;
  `OnAnimationEvent` handlers (below) run; `LateUpdate` scripts (procedural recoil, a hand-made aim, setting IK targets)
  run next; IK (below) bends the result last, skipping any bone a ragdoll's
  dynamic body carries (physics wins); hitboxes then follow the bones. The mesh is
  skinned from the bones once per frame after all of them, so what moved a bone
  last is what renders.
- **Attach by parenting.** A gun goes under `hand_r`:
  `Scene.SetParent(gun, Animator.GetBone(enemy, "hand_r"))`.
- **Saving.** Bones are rebuilt from the model on load, so the scene never
  stores the skeleton. It stores what you authored on it: a bone moved away from
  its rest pose is saved as a per-bone **override** (by bone name), and anything
  parented under a bone is saved with that bone's name. Both re-bind by name when
  the scene loads, so a re-exported skeleton keeps them. An override whose bone
  no longer exists is dropped with a warning in the log. An attachment whose bone
  no longer exists moves to that bone's nearest ancestor the model still has (the
  skinned entity itself when none is left), with a warning, keeping its local
  transform. A hitbox `Physics.GenerateHitboxes` made for a removed bone is
  destroyed. A bone's `Rigidbody` and
  `Joint` (a ragdoll's, #466 — see [`Ragdoll`](Ragdoll.md)) are saved by bone
  name too, the joint's connected bone by its name and then its ancestors', so a
  joint to a bone the model dropped holds to its nearest surviving ancestor, as
  on a live re-import (#1277). The warning says what the joint now does: one
  that lands on the bone itself, or on the skinned entity with no body above it,
  is inert; one that lands on a body constrains the bone to it. A joint to a bone
  a script moved under a prop is saved to that entity, so it still holds it after
  a load. Any other component added to a
  bone itself is not saved: put a hitbox `Collider` on a child of the bone —
  `Physics.GenerateHitboxes(id)` does exactly that for every bone (see
  `Physics`, *Per-bone hitboxes*, #464).
- **Re-importing the model** (its file re-written while the editor runs, #1252)
  re-binds the skeleton to the new rig **in place, by bone name**, as Unity
  keeps a model's bone Transforms (#1265): a bone the new rig still names keeps
  its id, its `active` flag, its layer, its components, its children and the
  editor's selection, and moves to its new rest pose (a bone you moved off the
  old rest pose stays where you put it, as an override does on a load). A bone
  you moved out from under the skinned entity is no bone any more: it stays
  where it is, and the rig gets a new bone of that name. A bone
  new to the rig is spawned at rest. A bone the rig dropped is destroyed: what
  hung from it, a joint or marker pointing at it, moves to its nearest ancestor
  bone, as on a load, with a warning, and its ragdoll body and any other
  component on it are deleted, with a warning. A model re-written without a
  skin drops every bone that way.
  **Known limitation:** an attachment that falls back to an ancestor bone keeps
  the local transform it had on the removed bone, so it jumps by that bone's
  offset. A load cannot know the old rest pose, and a live re-import behaves
  exactly like a reload, so re-place the attachment by hand.
- **Destroying** the skinned entity destroys its skeleton and what hangs from it.
  Destroying **one bone** destroys its subtree with it, Unity's way (#1273): its
  descendant bones and everything hanging from them. Their slots in the skeleton
  are then **missing**: the mesh skins each at its bind pose relative to its
  nearest surviving parent bone, so it rides with the body (a destroyed head stays
  on the neck), the Animator's writes to them do nothing, and `Animator.GetBone`
  returns `nil` for them. They
  stay missing until the skeleton is rebuilt from the model: a reload (bones are
  never saved, so a saved scene gets them back), a prefab propagation or a
  re-import.
- **A bone moved out from under the skinned entity** (a script parents `head`
  under a prop) stays bound: the mesh keeps skinning that slot by the bone's
  world matrix, wherever it is, and `Animator.GetBone` still returns it, as
  Unity's `SkinnedMeshRenderer.bones` keeps the Transform. To the scene it is an
  ordinary entity: destroying the character leaves it where it is, destroying it
  by id destroys it and its children like any entity (its slot goes missing), an
  attachment or reference re-bound by bone name never lands on it, and a save
  keeps it as a plain entity under the prop, so a reload gives the rig a fresh
  bone of that name, as a live re-import does. A `Scene.Load` that carries the
  character with `DontDestroyOnLoad` but not the prop leaves the slot missing.

`Debug.Snapshot()` leaves bones out by default; `Debug.Snapshot({ bones = true })`
includes them. The editor's Hierarchy shows a skeleton collapsed.

### Bone lengths

A character's limb lengths can differ from its model's, per character and at
runtime: a garage where a robot is built from parts with longer forearms or
shorter legs, two fighters stamped from one model with different reach.
`Animator.SetBoneLength(id, bone, factor)` sets one bone's length factor, the
same rule the humanoid retarget applies once per import: **rotations come from
the clip, lengths from the character.**

- **Every pose uses it.** Whatever gives a child joint its local translation (the
  rest pose, or a clip's translation keys, own or borrowed) is multiplied by its
  parent bone's factor, through every layer, crossfade and montage. Rotations
  and scale are the clip's.
- **The hips follow the legs.** The root bone (`SetRootBone`, by default the
  skeleton's first root joint: the hips on a humanoid) is placed by the
  **hip-height ratio**, the character's hip height over the model's, hip height
  being the root bone's height above the lowest joint of the rest pose. Its
  height and its offset from rest scale by that ratio, so the feet stay on the
  ground through a walk. The root bone's own parent factor does not apply to it;
  a factor on a bone above the root bone moves the whole body.
- **Root motion follows**: the stride is the hips' travel times the same ratio,
  so longer legs walk farther per cycle. The turn is the clip's.
- **The rest pose shows it at once**, in edit mode and in Play: `SetBoneLength`
  moves the bone's children and the root bone to their lengthened rest (only
  their position; a per-bone override's rotation stays). A clip-posed bone takes
  the factor on the next fixed step. Undo puts the factor and the bones back.
- **What reads the bones agrees.** Two-bone IK reaches with the lengthened limbs;
  `Ragdoll.Build` after a change builds its joints at the lengthened bones, and a
  get-up stands into them. Hitboxes follow their bones by parenting and keep the
  size they were fitted at: run `Physics.GenerateHitboxes` again after changing a
  skinned body's lengths.
- **Skinned geometry stretches** by its weights (the bind matrices stay): fine
  for small factors. A robot's parts are best rigid meshes parented under the
  bones, which a length moves without stretching.
- **Per character.** Two entities of one model keep their own factors, a prefab
  keeps its own, and they are saved with the animator by bone name, in name
  order. A factor for a bone the model no longer has is dropped on load with a
  warning in the log, as a bone override is. With every factor at `1` the poses,
  the root motion and the ragdoll are exactly the model's, and an animator with
  no factor does no extra work.
- **Limits are the game's.** The engine takes any finite factor above 0; which
  lengths a build allows, and whether parts then intersect, is the game's rule.

```lua no-run
-- A robot with long arms and short legs, built in the garage.
Animator.SetBoneLength(robot, "mixamorig:LeftForeArm", 1.4)
Animator.SetBoneLength(robot, "mixamorig:RightForeArm", 1.4)
for _, leg in ipairs({"LeftUpLeg", "LeftLeg", "RightUpLeg", "RightLeg"}) do
  Animator.SetBoneLength(robot, "mixamorig:" .. leg, 0.85)
end
Physics.GenerateHitboxes(robot)
Ragdoll.Build(robot)
```

### Inverse kinematics (#461)

IK bends the animated pose toward targets a script chooses, so an enemy aims
its torso and head at you whatever its legs are doing, a support hand stays on
the foregrip, and feet land on stairs. It is configured **on the Animator**: a
list of named constraints over the skeleton's bones (by bone name), saved with
the entity. Two kinds, after Unity's Animation Rigging:

- **Two-bone IK** (`AddTwoBoneIK`, Unity's `TwoBoneIK`) — an arm or a leg. The
  `root` and `mid` bones rotate so the `tip` lands on the target; the tip keeps
  its own local rotation unless a **rotation goal** turns it (below). Out of reach, the limb straightens and points at the
  target. The elbow or knee bends toward the **hint** when one is set, else it
  keeps the animation's bend plane. The **weight** pulls the target from where
  the animation put the tip (0.5 reaches half-way).
- **Aim chain** (`AddAimIK`, Unity's `MultiAim` / `SetLookAt*`) — a short chain
  (spine → chest → neck → head) turns so its last bone's aim axis points at the
  target. Each bone takes its `weights` share of the turn, the turn never
  leaves the animated aim by more than `clamp` degrees, and the **weight** scales
  what is left.

**Targets are runtime state** (Unity sets IK goals every frame): set them from a
script with `SetIKTarget` (a point) or `SetIKTargetEntity` (followed every step).
A constraint without a target leaves the pose alone, and a weight of 0 is an
exact no-op.

**The tip's rotation** is a goal of its own (`SetIKRotation`, a world rotation in
Euler degrees, or `SetIKRotationEntity`, an entity's live rotation) with its own
weight (`SetIKRotationWeight`, default 0). After the limb is placed, the tip's
world rotation turns from where the solve left it toward the goal by that weight
(1 reaches it, 0.5 is half-way). It does not depend on the position goal: a
rotation weight of 1 with no target, or a `SetIKWeight` of 0, still turns the tip
where the animation put it. A goal with weight 0, or a weight with no goal, leaves
the tip alone; an aim chain refuses the calls. Like targets, the goal is runtime
state and only the weight is saved.

**When it runs.** Each fixed step: the Animator poses the bones, ragdolled
bones are put back where physics left them, `LateUpdate` scripts run (the place to set this tick's targets), then **IK**, then
hitboxes follow the bones (so a shot hits the IK'd pose, `Physics`, *Per-bone
hitboxes*), and the mesh is skinned in `Render`. Aim chains solve before limbs,
so a hand reaching for a gun held by the aimed arm reaches where the aim put it.
IK post-processes each step's pose: what it wrote last step is put back first
(unless something else has moved the bone since), so a bone no clip animates
does not drift. A constraint touching a bone carried by a **dynamic
`Rigidbody`** (a ragdolled limb) is skipped: physics wins. IK runs in Play only.

```lua no-run
-- Start: an enemy that looks at the player and keeps its left hand on the gun.
Animator.AddAimIK(id, "Look", { "spine", "chest", "neck", "head" },
  { weights = { 0.2, 0.3, 0.2, 0.3 }, clamp = 70 })
Animator.AddTwoBoneIK(id, "LeftHand", "upperarm_l", "lowerarm_l", "hand_l")
Animator.SetIKTargetEntity(id, "LeftHand", foregrip)
-- LateUpdate: track the player.
local x, y, z = Transform.GetPosition(player)
Animator.SetIKTarget(id, "Look", x, y + 1.6, z)
```

Foot placement is a two-bone constraint per leg whose target a script sets from
a downward `Physics.Raycast`; the engine does no ground probing of its own. On a
slope, also set the tip's rotation goal to the ground normal the ray returned,
turned to keep the foot's heading, with `SetIKRotationWeight` at 1, so the sole
lies flat on the slope instead of keeping its flat-ground angle.
