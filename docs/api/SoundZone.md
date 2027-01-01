## `SoundZone`

A box whose inside is **one zone** of the scene's [sound paths](Audio.md#sound-paths), for a
place where `Audio.BakePaths()` finds the wrong ones: a room it cuts in two, or two it takes
for one. Only the bake reads it, so moving one asks for a new bake.

The box is `Center` ± `Size / 2` **local to the entity**: it moves, turns and scales with the
`Transform`. A fresh one is 4 × 3 × 4 m, raised 1.5 m. All the open air in it is the zone,
on both sides of a wall that crosses it, so keep it inside the room it is for. Where two
overlap, the smaller has the air. Its zone is kept wherever it is, even where nobody can
stand.

Getters return a neutral default (`false`, zeros) without a `SoundZone`; setters are then
no-ops. Add one with `Scene.AddComponent(id, "SoundZone")`. `Debug.Snapshot` reports it as
`sound_zone`.

| Function | Signature | Returns |
|---|---|---|
| `SoundZone.GetCenter` / `SetCenter` | `(id)` / `(id, x, y, z)` | the box's centre, local to the entity (non-finite is ignored) |
| `SoundZone.GetSize` / `SetSize` | `(id)` / `(id, x, y, z)` | the box's full size; each side at least `0.001` (non-finite is ignored) |
| `SoundZone.GetActive` / `SetActive` | `(id)` / `(id, bool)` | an inactive one marks nothing |
