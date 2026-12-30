## `Probe`

Place and query **light probes** — a scene-level dataset (not a component) that
captures the bounced/ambient light arriving at a point as an L2 spherical-harmonics
(SH) irradiance signal. Dynamic (non-`is_static`) objects sample the interpolated
probe field in the shader instead of the flat ambient term (the sky's light,
the `Color` hemisphere or the `Gradient`, `Lighting.md`), so they
pick up directional bounced light. An object takes **one** sample, at the centre of its world bounds (Unity's
`Renderer.bounds.center`, so a mesh modelled in world coordinates is lit where it stands,
not at its origin), for its whole mesh; one carrying a [`LightProbeProxyVolume`](LightProbeProxyVolume.md)
samples a grid over its bounds instead and is lit per pixel from it, so a tall
object goes from a lit top to a dark foot. Probe POSITIONS save into the `.scene` document;
their baked SH saves into a `<scene>.lighting.json` sidecar (heavy, regenerable data
kept out of the diffable scene file), with each probe's shadowmask occlusion beside it
after a `Shadowmask` bake (#1695; [`Light`](Light.md), *Shadowmask*): one value per
channel, how much of that `Mixed` light reaches the probe past static occluders,
interpolated like the SH and read by the objects the probe lights.

Each loaded scene keeps its own probes; these functions read and write the **active**
scene's, except `SampleIrradiance`, which reads what an object is lit by: every loaded
scene's probes sampled together
([`Lighting`](Lighting.md#probes-per-loaded-scene)). A static mesh whose Receive Global
Illumination is `LightProbes` samples them as a dynamic one does.

Every position is in World space: after a [floating-origin](Scene.md#the-floating-origin)
shift, `Add`, `Move`, `FillGrid` and `SampleIrradiance` take World positions, and the
scene file keeps the probes where they were authored. `Probe.Bake` is refused in Play once the
origin has shifted (it would bake away from the authored places); bake in edit mode.

Probes are addressed by **index** (0-based, in placement order), not by entity id.
`Move`/`Remove` on an out-of-range index are no-ops. `Remove` drops the grid layout
(indices shift), so re-`FillGrid` after manual edits if you need trilinear sampling.

A probe is **manual** or **placed** (#1737). `Add` and `FillGrid` make manual probes;
`Lighting.Bake()` / Generate Lighting make placed ones. `Move` is a hand edit, so it
makes the probe manual too: the next bake would otherwise put it back. Every bake
replaces the placed probes and keeps the manual ones where they are, crowding none that
stands in the open beside a placed one (`Lighting.md`, *Manual vs. placed*). `SetManual` turns either into the other; a saved probe
without the flag loads as placed. `Clear` removes both kinds.

| Function | Signature | Returns |
|---|---|---|
| `Probe.Add` | `(x, y, z)` | the new probe's `index` (manual) |
| `Probe.SetManual` | `(index, manual)` | — (manual probes survive a bake's re-placement) |
| `Probe.IsManual` | `(index)` | `true` if the probe is manual (`false` out of range) |
| `Probe.Move` | `(index, x, y, z)` | — (the probe becomes manual) |
| `Probe.Remove` | `(index)` | — (drops the grid layout) |
| `Probe.Clear` | `()` | — (removes every probe) |
| `Probe.Count` | `()` | probe count |
| `Probe.FillGrid` | `(minX, minY, minZ, maxX, maxY, maxZ, spacing)` | — (regular grid of manual probes; replaces existing probes) |
| `Probe.BakeAnalytic` | `()` | — (deterministic stand-in fill: projects the scene's ambient sky + first directional light to SH) |
| `Probe.Bake` *(dev-only)* | `()` | `true` (with no probes, a no-op) — the real multi-bounce GI bake, traced on the CPU. It records no light as baked, so a `Baked` light only it holds is still previewed live in the editor and dev builds, over the probes that already hold it: probe-lit objects under it read about twice as bright until Generate Lighting (`Light.md`, *Before its bake*) |
| `Probe.SampleIrradiance` | `(x, y, z, nx, ny, nz)` | `r, g, b` — interpolated probe irradiance for a surface normal at a world position (linear RGB; black when there are no probes) |

`SampleIrradiance` returns irradiance E (a uniform sky of radiance L reads πL). A
surface under the probe reflects `albedo / π · E`, the same Lambert response direct
lights and baked lightmaps give, so a dynamic object under probes and a static one
under a lightmap of the same surroundings render alike (#807). A `Baked` lamp's direct light lands in
the probes shaped by the scene's diffuse model (`diffuseModel` in `Lighting.md`, #1698):
under `HalfLambert` it reads back as the same squared wrap a live lamp gives, and so does
`BakeAnalytic`'s sun. A probe holds the lamp as seen from its own position, so a probe-lit
object keeps the wrap's back-side light that a lightmapped surface's shadow ray cuts.

`Bake` is the real multi-bounce GI bake (#241, #285). From every probe the lightmapper's path
tracer sends rays over the whole sphere through the STATIC scene (dynamic actors excluded),
and what they find is projected into L2 irradiance SH, as Unity's Progressive Lightmapper
samples probes. So probes pick up the actual coloured bounce off nearby static surfaces,
directional and position-dependent (a probe by a red wall reads red; one across the room
does not), and a dynamic object is lit as a lightmapped surface beside it is: the two share
the scene the tracer sees, its lamps, its emission and its bounces (`Lighting.md`,
*Lightmaps*). An emissive surface seen from the probe counts at full strength, however
bright (one past what a float holds is dropped, never spread through the SH).

- **How many rays:** the scene's `samples` × `lightProbeSampleMultiplier`, 512 at the
  defaults, each up to `bounces` surfaces deep (`Lighting.SetSettings`). Too few rays shows as
  neighbouring probes that disagree.
- **Always on the CPU**, on every core, whatever `lightmapper` says: it needs no GPU or
  software adapter.
- **The sky:** a ray that escapes the scene takes the scene's **ambient**
  (`Lighting.SetAmbientMode`'s `Color`, `Gradient` or `Skybox`, intensity applied), not
  the sky the camera draws: Unity bakes light probes against *Environment Lighting*,
  and outside `Skybox` mode (where the ambient is the sky's own SH, #1675) the
  skybox reaches surfaces only through reflections (reflection probes still capture
  it, see [`Reflection`](Reflection.md)). So `Bake` and `BakeAnalytic` share the same ambient
  term, and a probe-lit object takes the ambient an unbaked or lightmapped surface beside it
  does (#1668). A sealed room gets none.
- **A `Transparent` surface emits:** a neon tube, a hologram or a lit glass sign lights the
  scene by the emission it draws, and what is behind it still shows through. That is its emission whole under `preserve_specular` (the default, for `"Alpha"`
  and `"Additive"`) and under `"Premultiply"`, however low its `alpha`, and its emission
  times its `alpha` otherwise. It bounces nothing.
- **Light through a `Transparent` surface is dimmed and tinted**, a lamp's, the sky's and a
  bounce's alike: at opacity `a` (its `alpha` times the base map's average alpha and the
  vertex alpha) and colour `c` (the base colour times its map's average and the vertex
  colour), `(1 - a) × lerp(white, c, a)` of it comes through. So a pane at `alpha` 0 is
  clear, one at 1 stops everything, and red glass between throws red light. `"Multiply"`
  only tints (`lerp(white, c, a)`) and `"Additive"` takes nothing, as they draw. Each surface
  crossed counts, whichever side it is met on: a closed glass box tints twice, however thin
  or far (faces laid on each other, within 0.01 mm or a millionth of the distance, count once). A shadowmask
  holds one number a light, so there a pane dims without its colour. `transmittance_color`
  and refraction are not read. The mesh's `ShadowCasting` decides as for a solid one: `Off`
  tints no lamp's light, `ShadowsOnly` nothing else.
- **A `Cutout` surface has its holes:** light passes where the base map's alpha (times the
  vertex alpha) is below `alpha_cutoff`, and what is left blocks, bounces and emits. The map
  is read as the renderer places it (tiling, offset, world mapping, `wrapMode`), one texel a
  ray, a map larger than 1024 texels a side at 1024 evenly spaced ones, and `"Triplanar"`
  by the one projection each triangle leans to most. What is left bounces and emits the
  average of its maps where the base map's own alpha keeps them, so black under the holes
  dims nothing. A base map that cannot be read is solid.
- **`render_face` decides which side of a surface the rays see:** `Front` and `Back` bounce
  and emit on the side they draw, `Both` on either, as Unity's *Double Sided Global
  Illumination*. The side nothing draws reads black, and still blocks light.
- **A static mesh that also carries a `Light`** bounces and emits as any other, and shades
  every light but its own ([`Light`](Light.md), *The lamp's own mesh*).
- **A surface shader is baked as it draws** (Unity's Meta pass): before the rays, each static
  mesh whose material names one is drawn once with it, and the rays read its colours where they
  land. What it emits is what it draws with no light on it (`pulse_glow`, `emissive_boost`,
  `hologram`), and its albedo what a white light adds to that (`tint`, `detail_overlay`,
  `toon_ramp`), its maps, vertex colours (where the material asks for them) and the material's `shader_params` and
  `shader_textures` in both. The clock stands at 0, so a pulse bakes at half strength and a
  scroll where it starts, and each surface is seen head-on, so a `fresnel_rim` adds nothing. A
  colour is read at up to 8 points a metre, 256 along a triangle's edge, fewer where a scene
  would pass 4 million in all. A Transparent one tints by what it draws, at its material's opacity.
  - It needs a GPU or a software adapter: without one the material's own colours are baked, with
    a warning. The colours are that adapter's, so another machine's bake may differ by a hair.
  - An entity's own params (`Material.SetShaderParam`) are not read, nor a moved vertex
    (`plant_sway` and `vertex_waves` are traced at rest). A Cutout is clipped by its material's own base map; what
    a `dissolve` has burnt away still blocks light, and is black.
  - A map that shows a camera (`"rt:<name>"`) has no picture in a bake and counts as white, as a
    missing file does: a screen glows at its `emissive`. A map the material never sets is what a
    frame draws there: `emissive_boost` with no `emissive_map` glows by a faint checkerboard.
  - A module edited by hand, with no recipe, bakes as the standard shader, with a warning, where it
    has no `fs_meta` or its look reads what only a frame binds (`lighting`, `objects`, the shadow maps).
- **What the rays do not see:** a skinned mesh. Without a surface shader a surface bounces and
  emits its material's average colours (the bounce times the mesh's vertex colours, where the material asks for them). The
  lightmaps share all of this.
- **A `LODGroup` is traced at one level**, the finest that holds a baked mesh, so a probe
  beside a prop is never inside its coarser hull. The lightmaps trace every level at once,
  but a coarser one that reads the probes (`receive_gi`, or `scale_in_lightmap` 0).
- **Deterministic:** each probe's rays are seeded by `seed` and its index, so the same scene
  bakes byte-identical SH on any number of cores.

It errors while the editor's Generate Lighting or Bake Occlusion runs, and logs its progress
to stderr as it goes (see `Lighting.md`, #1667). It is **dev-only** (an authoring action), so
it is absent from ship builds. Save the scene afterward to persist the baked SH into the
`<scene>.lighting.json` sidecar the runtime loads.

`BakeAnalytic` is the headless, render-free stand-in: it ignores occlusion and bounce
(every probe sees the same analytic sky+sun, with a gentle height gradient so the
field varies in space) and stays deterministic, so it costs nothing to call. Use
it for quick, reproducible fills; use `Bake` for the real lighting. Its sky is the
scene's ambient by direction, `Gradient` included, the same ambient `Bake` sees
where its rays escape the scene. Sampling is
**trilinear** over a grid. For free-placed probes, the automatic placement's layout
(which has no grid: its density follows the geometry) or a point outside the grid, it
blends the **four nearest probes** by inverse squared distance less the fifth's, so a
probe's weight reaches zero just as a nearer one replaces it and an object moving
between probes fades rather than pops. The nearest probes are found through a spatial index the
set builds when it is first sampled after a change, so a sample reads the probes near
it, not the whole set.
