## `AudioPortal`

A door for sound: while it is shut, no sound takes a [route](Audio.md#heard-along-a-route)
through its box, and what was heard from the doorway is heard by another way round, or through
the wall alone. Unity's `OcclusionPortal`, for hearing. It needs the scene's
[sound paths](Audio.md#sound-paths), baked with the doorway open: the door's leaf must not be
static, or the bake takes it for a wall. Placing a portal asks for no new bake.

The box is `Center` ± `Size / 2` **local to the entity**: it turns and scales with the
`Transform`. A fresh one is open, 1.2 × 2.2 × 0.4 m, raised 1 m. Make it fill the doorway and
reach through the wall. It may ride on the door's own entity: the box is **taken where it
stands** when Play starts, or on the first tick the entity is there, active or not, and does
not follow the leaf as it swings. `SetCenter` and `SetSize` move it from that place.

The game says when it is shut: nothing reads the leaf's angle. The change is heard over 0.25 s.
A portal whose entity is inactive or gone shuts nothing; of two in one doorway, either shuts it.
One over no opening changes nothing, and one console line says so. Only routes go round a
portal, and the player hears them under [`Paths`](Audio.md#propagation-off-simple-or-paths) alone:
whether the leaf muffles is its collider's affair ([Occlusion](Audio.md#occlusion)).

It shuts the doorway to enemies too, whatever the player's audio setting: to an
[`AIPerception`](AIPerception.md#hearing-radius-or-paths) whose `hearing_mode` is `"Paths"`, a shut
portal is a thin wall of `sound_blocking` `1`.

`open` is saved with the scene, and Stop undoes what a script set in Play. Getters return a
neutral default (`false`, zeros) without an `AudioPortal`; setters are then no-ops. Add one with
`Scene.AddComponent(id, "AudioPortal")`. `Debug.Snapshot` reports it as `audio_portal`.

| Function | Signature | Returns |
|---|---|---|
| `AudioPortal.GetOpen` / `SetOpen` | `(id)` / `(id, bool)` | whether sound passes |
| `AudioPortal.GetCenter` / `SetCenter` | `(id)` / `(id, x, y, z)` | the box's centre, local to the entity (non-finite is ignored) |
| `AudioPortal.GetSize` / `SetSize` | `(id)` / `(id, x, y, z)` | the box's full size; each side at least `0.001` (non-finite is ignored) |
