## `GrassRenderer`

Grows clumps of a small mesh over the surface of the entity's **own mesh**
(`GrassRendererComponent`, `crates/script/src/api/grass_renderer.rs`): what Unity's terrain
details do, on any ground mesh. No clump is a GameObject and none is saved: the scene file
holds the settings below, and where the clumps stand is worked out from them, the **seed**
and the ground. The same three give the same clumps every time, in a streamed piece loaded
again too.

```lua no-run
Scene.AddComponent(ground, "GrassRenderer")
GrassRenderer.SetMesh(ground, "tuft")          -- made with Mesh.Create, a primitive or "kit.glb::Tuft"
GrassRenderer.SetMaterial(ground, "blades")    -- a material of the scene's library
GrassRenderer.SetDensity(ground, 20)
GrassRenderer.SetDrawDistance(ground, 50)
```

- **Nothing grows without a clump mesh**, nor on an entity with no mesh, a skinned one, or one
  that is not drawn (inactive, off the camera's layers, hidden by its `LODGroup`).
- **The clump mesh** stands on its origin with +Y up, whatever the slope, so model it from the
  ground up. It is turned about the vertical and sized by chance. One material covers it all,
  and no material is the default one.
- **Density** is in clumps a square metre of the surface, so a scaled ground keeps it. Raising it
  adds clumps between the ones there are.
- **It grows only on what faces up**, no steeper than the **max slope**, in degrees from level.
- **The mask** thins it by a red value from 0 (none) to 1 (all): `"VertexColor"` reads the ground
  mesh's vertex colours; `"Texture"` reads the **mask map**, laid once over the mesh's own x and z
  extent whatever its UVs, its left edge at the lowest x and its top edge at the lowest z. A map
  that cannot be read grows nothing and says so once; `"Texture"` with no map set masks nothing.
- **Past the draw distance** nothing is drawn. Grass is grown and dropped, and culled, in squares
  of 8 m, so it ends along their edges. All cameras together hold two million clumps, the nearest
  to each first; past that the console says so once.

**How it is drawn.** As any opaque or Cutout surface: suns, lamps, their shadows, fog, reflections
and motion blur. A **Transparent material draws nothing**: use Cutout. For wind, give the material a
shader with the `plant_sway` block ([`Shader`](Shader.md)); each clump sways on its own.

- It is **lit indirectly by the light probes** ([`Probe`](Probe.md)), one sample a square, or the
  sky without any; it does not read the ground's lightmap.
- It **casts no shadow**, takes no decal, and is in no light or probe bake, ray tree or outline.
  Ambient occlusion on it is that of the ground behind it.
- It is **drawing only**: no collider, and neither the simulation nor the navmesh knows of it.
- A ground that slides carries its grass. One that **turns or changes size grows it anew**, on every
  frame it does, so keep it off a turning platform.

`Debug.Stats()` counts the clumps drawn as `grass_clumps` ([`Debug`](Debug.md)).

Getters return `nil` without the component; setters raise. A number is held to its range.
Add or remove it with `Scene.AddComponent(id, "GrassRenderer")` / `RemoveComponent` (alias `Grass`).

| Function | Signature | Returns |
|---|---|---|
| `GrassRenderer.GetMesh` / `SetMesh` | `(id)` / `(id, name)` | the clump mesh, named as [`Mesh.SetSharedMesh`](Mesh.md) takes it or a model reference; `nil` for none, and `nil` or `""` clears it |
| `GrassRenderer.GetMaterial` / `SetMaterial` | `(id)` / `(id, name)` | its library material; `nil` for the default one, and `nil` or `""` clears it |
| `GrassRenderer.GetDensity` / `SetDensity` | `(id)` / `(id, perSquareMetre)` | clumps a square metre (`0..100`, default `10`) |
| `GrassRenderer.GetSeed` / `SetSeed` | `(id)` / `(id, seed)` | the seed, a whole number from 0 (default `1`) |
| `GrassRenderer.GetSize` / `SetSize` | `(id)` / `(id, scale)` | the clump's size, times the mesh's own (`0.01..8`, default `1`) |
| `GrassRenderer.GetSizeVariation` / `SetSizeVariation` | `(id)` / `(id, share)` | how much larger or smaller a clump may be, as a share of the size (`0..1`, default `0.3`) |
| `GrassRenderer.GetMaxSlope` / `SetMaxSlope` | `(id)` / `(id, degrees)` | the steepest ground it grows on (`0..90`, default `45`) |
| `GrassRenderer.GetMask` / `SetMask` | `(id)` / `(id, mask)` | `"None"` (default), `"Texture"` or `"VertexColor"`; an unknown name raises |
| `GrassRenderer.GetMaskMap` / `SetMaskMap` | `(id)` / `(id, path)` | the mask texture; `nil` for none, and `nil` or `""` clears it |
| `GrassRenderer.GetDrawDistance` / `SetDrawDistance` | `(id)` / `(id, metres)` | how far from the camera it is drawn (`0..200`, default `40`) |
