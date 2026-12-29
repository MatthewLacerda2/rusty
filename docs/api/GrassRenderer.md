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
  mesh's vertex colours, whether or not its material shows them (`vertex_colors`); `"Texture"` reads the **mask map**, laid once over the mesh's own x and z
  extent whatever its UVs, its left edge at the lowest x and its top edge at the lowest z. A map
  that cannot be read grows nothing and says so once; `"Texture"` with no map set masks nothing.
- **It thins out with distance.** Every clump stands while one is large on screen; farther off ever
  fewer do, each up to 4 times wider, and over the last quarter of the draw distance the rest go,
  until only the ground is left. A clump goes by a dither, not at once. What counts is the size on
  screen, so larger clumps stand farther off, and so does a field seen through a scope.
- **Past the draw distance** nothing is drawn. Grass is grown and dropped in squares of 8 m, and
  culled by square, then clump by clump on the GPU (*Culling*, below). All cameras together hold two million clumps, the nearest to each first; past that the
  console says so once.

**How it is drawn.** As any opaque or Cutout surface: suns, lamps, their shadows, fog, reflections
and motion blur. A **Transparent material draws nothing**: use Cutout. For wind, give the material a
shader with the `plant_sway` block ([`Shader`](Shader.md)); each clump sways on its own.

- **It takes its light from the ground under it**: the ground's normal, its lightmap, else its light
  probes ([`Probe`](Probe.md)) or the sky, and its reflections. So grass is as bright as its ground,
  in the sun and in a shade. The clump mesh's own normals, and its material's `transmission`, change
  nothing.
- **Its root takes the ground's colour**: the ground material's base colour and map, times the
  vertex colour where that material asks for it (`vertex_colors`). The clump's own comes in toward its tip, and fades again where the grass ends, so no edge
  shows. A surface shader on the ground is not read, and a ground mapped by world position gives
  its map's average.
- **Culling.** Of the squares in view the GPU draws only the clumps that are in view themselves and
  still stand at their distance, the nearest first, and the object that carries the `GrassRenderer`
  after its grass, so what a blade hides is seldom shaded. It changes no pixel. Keep walls off that
  object: an object without grass hides what is behind it before it is shaded, that one only
  where the camera has a depth prepass. Where the camera culls
  by the GPU (`gpu_occlusion_culling`), what the camera's solids hide goes too ([`Lighting`](Lighting.md), *GPU occlusion culling*),
  but not where the material's shader moves vertices, as `plant_sway` does. A shader that moves them
  without `plant_sway` has its clumps culled by square and distance alone; one that chains another
  moving block after it is culled by the sway alone, so a far move can lose a clump at the screen's edge.
- **It casts no shadow** unless `SetCastShadows` turns it on, and then only near the camera, into the
  first of the sun's shadow cascades, never a lamp's. A shadow thins out, widens and fades with its
  clump.
- It takes no decal, and is in no light or probe bake, ray tree or outline. Ambient occlusion on it,
  and the surface cache's light ([`Graphics`](Graphics.md)), are those of the ground behind it.
- It is **drawing only**: no collider, and neither the simulation nor the navmesh knows of it.
- A ground that slides carries its grass. One that **turns, changes size or changes colour grows it
  anew**, on every frame it does, so keep it off a turning platform.

`Debug.Stats()` counts the clumps drawn as `grass_clumps` ([`Debug`](Debug.md)), read back from the GPU.

Getters return `nil` without the component; setters raise. A number is held to its range.
Add or remove it with `Scene.AddComponent(id, "GrassRenderer")` / `RemoveComponent` (alias `Grass`).

| Function | Signature | Returns |
|---|---|---|
| `GrassRenderer.GetMesh` / `SetMesh` | `(id)` / `(id, name)` | the clump mesh, named as [`Mesh.SetSharedMesh`](Mesh.md) takes it or a model reference; `nil` for none, and `nil` or `""` clears it |
| `GrassRenderer.GetMaterial` / `SetMaterial` | `(id)` / `(id, name)` | its library material; `nil` for the default one, and `nil` or `""` clears it |
| `GrassRenderer.GetDensity` / `SetDensity` | `(id)` / `(id, perSquareMetre)` | clumps a square metre near the camera (`0..100`, default `10`) |
| `GrassRenderer.GetSeed` / `SetSeed` | `(id)` / `(id, seed)` | the seed, a whole number from 0 (default `1`) |
| `GrassRenderer.GetSize` / `SetSize` | `(id)` / `(id, scale)` | the clump's size, times the mesh's own (`0.01..8`, default `1`) |
| `GrassRenderer.GetSizeVariation` / `SetSizeVariation` | `(id)` / `(id, share)` | how much larger or smaller a clump may be, as a share of the size (`0..1`, default `0.3`) |
| `GrassRenderer.GetMaxSlope` / `SetMaxSlope` | `(id)` / `(id, degrees)` | the steepest ground it grows on (`0..90`, default `45`) |
| `GrassRenderer.GetMask` / `SetMask` | `(id)` / `(id, mask)` | `"None"` (default), `"Texture"` or `"VertexColor"`; an unknown name raises |
| `GrassRenderer.GetMaskMap` / `SetMaskMap` | `(id)` / `(id, path)` | the mask texture; `nil` for none, and `nil` or `""` clears it |
| `GrassRenderer.GetDrawDistance` / `SetDrawDistance` | `(id)` / `(id, metres)` | how far from the camera it is drawn (`0..200`, default `40`) |
| `GrassRenderer.GetCastShadows` / `SetCastShadows` | `(id)` / `(id, on)` | whether it casts into the sun's nearest shadow cascade (default `false`) |
