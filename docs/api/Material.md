## `Material`

A *material* is a reusable **asset** — glTF 2.0 metallic-roughness data — stored
once in the scene's per-World **material library**; an entity carries only a thin
**reference** to one by name (its `MaterialComponent`). Many entities can share a
single material, so editing it once updates all of them. A mesh with several
materials (an imported model whose faces use more than one) has one material
**slot** per material run, each referencing its own library material (see
[*Material slots*](#material-slots) below); the setters below act on the **first**
slot, Unity's `renderer.sharedMaterial`. These functions resolve
the entity's referenced material in the library and mutate that shared asset;
calling one on an entity that has no material yet **creates** a default library
material and attaches the reference. `SetTexture` sets the albedo (`base_color`)
map; an empty path clears it. Any map path may be `"rt:<name>"` — a camera's render
texture ([`Camera`](Camera.md#camera-entities-projection-and-render-textures-430)),
the in-world security monitor: put it on the emissive map so the screen glows its
picture whatever the lighting.

| Function | Signature |
|---|---|
| `Material.SetMetallic` | `(id, value)` — clamped to `[0,1]` (NaN or `math.huge` reads as 0) |
| `Material.SetRoughness` | `(id, value)` — clamped to `[0,1]` (NaN or `math.huge` reads as 0). The renderer shades a curved surface a little rougher than this where one pixel covers a spread of normals (geometric specular anti-aliasing, HDRP's *Geometric Specular AA* with its default constants, on for every material), so a small, glossy, distant object's highlight does not sparkle as it moves; a flat surface keeps the value. A normal map's detail counts too (Toksvig): where a distant surface reads a mip of its normal map, the bumps that averaged away inside one texel widen the highlight, so a glossy floor with a busy normal map glows instead of sparkling far off; up close (the map's full-size level) and with a flat normal map the value is kept. Each of the two spreads adds at most 0.04 to the squared GGX roughness, HDRP's default threshold (a mirror reads as perceptual roughness 0.45 at most from one, 0.53 from both). The widening spreads highlights and blurs reflections only: how strong the environment reflection is at a grazing angle, a transparent surface's opacity and whether it gets screen-space reflections all read this value as set. There is no per-material switch |
| `Material.SetColor` | `(id, {r, g, b})` — the base-colour (albedo tint) factor, Unity's `material.color`; each channel clamped to `[0,1]`, and a colour with a NaN or infinite channel is ignored |
| `Material.SetEmissive` | `(id, {r, g, b})` — the flat emissive factor (self-illumination; values >1.0 bloom on the HDR target; each channel floored at 0, and a colour with a NaN or infinite channel is ignored) |
| `Material.SetMetallicMap` | `(id, path)` — sampled by the renderer; the map's blue channel scales the metallic value (glTF metallic-roughness convention) |
| `Material.SetRoughnessMap` | `(id, path)` — sampled by the renderer; the map's green channel scales the roughness value |
| `Material.SetNormalMap` | `(id, path)` — sampled by the renderer; perturbs the shading normal in tangent space (per-vertex tangents + TBN). Maps follow glTF's and Unity's convention: red tilts toward the image's right, **green toward its top** (OpenGL-style; a DirectX-style map needs its green inverted), under every `uv_mapping`, on primitives and imported models alike. Its mips widen the highlight where their detail averaged away (Toksvig, see `SetRoughness`): an uncompressed map measures that from the stored normal, so its blue must hold the normal's z to widen: a map with blue pinned at 1, or at mid-grey or below (an RG export, AO or height packed in blue: a stored z under 0.25), reads as whole and gets no widening until it is compressed. A compressed (BC5) map's import measures each mip level's mean spread, so its busy and smooth regions widen alike at one distance; it measures the image after *Max Size* (2048 by default), so a larger map does not count the detail the fit averaged away, where an uncompressed one does. Below that size the two routes widen alike (within a few percent in the engine's tests) |
| `Material.SetNormalScale` / `GetNormalScale` | `(id, scale)` [`normal_scale`] — Unity's *Normal Map → Scale*: the slope (tangent-space x and y) of the material's normal map is multiplied by it, then normalized, in `[0, 8]` (default 1; NaN reads as 0). 0 leaves the geometry's normal, 1 the map as it is, more leans further. The mips' highlight widening (see `SetRoughness`) scales with its square, under the same cap. The [detail layer](#detail-layer-a-second-tiling) is blended over the scaled normal and keeps its own `detail_normal_scale`, so neither scales the other. It reaches every mapping, and a decal whose material holds a normal map. Without a normal map the number is kept and changes nothing. The Inspector shows it while the material has a normal map; an imported glTF's `normalTexture.scale` is not read |
| `Material.SetEmissiveMap` | `(id, path)` — sampled by the renderer; modulates the emissive factor (`factor × map.rgb`). A float image (`.hdr`, `.exr`; [`Assets`](Assets.md), *HDR images*) keeps its values above 1 |
| `Material.SetOcclusionMap` | `(id, path)` — glTF's `occlusionTexture`, Unity's *Occlusion Map*: the map's **red** channel darkens the **indirect** light only, the ambient (probe, lightmap, sky gradient, SSIL's bounce) and, as specular occlusion, the reflections (reflection probes, the sky, screen-space reflections, a directional lightmap's lobe). Direct light from a live lamp or the sun is never darkened by it, as in glTF and Unity (a `Baked` lamp's highlight on a directionally lightmapped surface is that lobe, lightmap data, so it is): a recess that must not catch a lamp's highlight takes a specular map (below). Where the camera runs SSAO, the darker of the two applies (URP's rule), so a crevice both see is not darkened twice. `OcclusionStrength` (in the surface table below) lerps it from none (0) to whole (1, the default). A packed ORM image (R occlusion, G roughness, B metallic) can be named here and in the metallic and roughness maps: it is uploaded once. A lightmap bake reads it too: what the surface bounces onto others is darkened by the map's average red at the material's strength, so a shade moved out of the base colour into the occlusion map bakes the same bounce, not a brighter one ([`Lighting`](Lighting.md), *Who gets one*) |
| `Material.SetSpecularMap` | `(id, path)` — `KHR_materials_specular`'s `specularTexture`: the map's **alpha** channel (its red when the image is imported `SingleChannel`) scales `Specular` per texel, so the dielectric reflectance head-on and at grazing angles, from lamps, the sun and the environment alike: a black recess in an albedo map that should not reflect the sky or a lamp at 4 % takes 0 here. A metal's reflectance is untouched, as the extension leaves it |
| `Material.SetSpecularColorMap` | `(id, path)` — `KHR_materials_specular`'s `specularColorTexture`: the map's **RGB** (a colour, decoded as **sRGB**) scales the dielectric reflectance **head-on** (F0) per texel and channel, under `SpecularColor`, and leaves the grazing reflectance (F90) to `Specular` and the specular map, as the extension defines the two. Which to use: a **specular map** of 0 dims a texel's reflection at every angle, so seen low it reads darker than the surface around it; a black **specular colour map** removes the reflection head-on and keeps the surface's grazing sheen (Schlick's rise to F90), so felt in a slot between a ceiling's battens reflects no lamp seen from below and still joins the ceiling's sheen toward a window, without calling it a metal. White, or `""` (which clears it), reflects as no map; a file that is missing or not loaded yet draws as no map. One image in both maps (RGB the colour, A the level, as a glTF packs the two textures) is uploaded once, as a colour, and its import settings keep sRGB on whichever of the two `Set` calls (or Inspector rows) comes first (its alpha is read raw either way); clearing one of the two sets the image back to what the other needs (the specular map alone: sRGB off, as for any data map). A metal's reflectance is untouched |
| `Material.SetHeightMap` | `(id, path)` — HDRP Lit's *Displacement Mode: Pixel*, parallax occlusion mapping: the map's **red** channel is a height field, **white the surface and black the deepest point**, `HeightScale` deep (in the coordinate table below), and the view ray is marched through it so every map of the surface (base colour, metallic, roughness, normal, emissive, occlusion, specular level, the detail layer) is read where the ray meets it: mortar, grout and plank gaps keep their relief at a grazing angle, where a normal map alone slides flat. The march is HDRP's (`HeightMinSteps` to `HeightMaxSteps` steps, 5 to 15 by default, by how steeply the view crosses the height field, then one refinement between the last two); a pixel that starts on the height field's top (white) is the hit, so a plateau's far edge never draws the pit beyond it. The field's steepness grows with the depth, so the default 0.02 marches 5 steps down to about 6° above the surface and 8 at 2°, and the 0.2 cap marches 7 at 30°, 11 at 6° and 13 at 2° (computed from the shader's step formula). A deep scale seen low can therefore show the slices as steps on a slope. The march fades out over distance (past HDRP's *Lod Threshold*, mip 5 of the height map, over one level), so a far surface costs nothing and does not shimmer. Where the shift is nothing (past that fade, a level map) or changes smoothly, every map is filtered as it is without a height map, the sampler's anisotropy kept; only along a ridge the ray crosses is a map read at the flat surface's footprint, so the edge does not pick a far mip. Only the look moves: the surface's depth is the flat surface's, so its outline, the shadows it casts and receives, decals, SSAO, SSR and motion vectors see it flat (no depth offset, no self-shadowing), and a lightmap is read at UV1, never shifted. It applies to an `Opaque` material under `UV0` or `Planar`. Under `Planar`, which projects along world Y, a face keeps the whole shift up to about 45° from level and none past about 72°, so a steep face, where the projection stretches across it, draws as it does without a height map; on a `Cutout` or `Transparent` material, or under `Triplanar`, it is ignored, said once in the console. `""` clears it; a file that is missing or not loaded yet draws as no height map. A `Default` image named here becomes `SingleChannel` (`Assets.md`, `textureType`). Bake one with `Texture.Bake`'s `height` slot (`Texture.md`). The map uploads as its import says, which is `SingleChannel`, so **BC4** under the default `compression` (8-bit endpoints, eight levels in each 4×4 block), or uncompressed 8 bits with `compression = "None"`. Tested on a smooth bump field at 0.05 and at the 0.2 cap, seen 6° and 15° above it, the two draw alike (about 1% of pixels differ, by where a line falls within a pixel) and neither terraces: the steps that show at a deep scale are the march's slices, not the map's levels. A glTF has no height texture, so an import never fills it |
| `Material.SetTexture` | `(id, path)` — the albedo map (sampled today) |
| `Material.SetRenderMode` | `(id, mode)` — `"Opaque"` (default), `"Cutout"`, or `"Transparent"` (case-insensitive; an unknown name falls back to Opaque) |
| `Material.SetRenderFace` / `GetRenderFace` | `(id, face)` [`render_face`] — URP Lit's *Render Face*, which faces of the mesh draw: `"Front"` (default, for opaque, cutout and transparent alike: back faces are culled, so a closed mesh never shows its inside), `"Back"` (only the faces turned away: the inside of a dome or a sky sphere) or `"Both"` (foliage cards, a glass pane, water seen from below). A face seen from behind is shaded with its normal flipped toward the viewer, so a `Both` plane is lit from whichever side it is seen. Every pass honours it: the opaque and transparent passes, the depth prepass and postpass, the shadow casters (a `Both` material casts from both faces, as `ShadowCasting` `"TwoSided"` does) and the selection outline. A mesh with a mirroring scale (one negative axis) keeps the same faces. Case-insensitive; an unknown name is an error naming the three. A model file's own `doubleSided` or Backface Culling is not read (*Imported materials*). Saved with the material; the Inspector's Material card shows it under the render mode |
| `Material.SetAlpha` | `(id, a)` — base-color alpha in `[0,1]`; the blend factor for a `Transparent` material (ignored by Opaque/Cutout) |
| `Material.SetAlphaCutoff` | `(id, c)` — alpha-test threshold in `[0,1]` for `Cutout`: fragments below it are discarded (default 0.5) |
| `Material.SetShader` | `(id, name)` — render with the authored surface shader `name` (see *Surface shaders* below); `""` clears it back to the standard shader |
| `Material.SetShaderParam` | `(id, name, value)` — override a runtime param of the material's surface shader (`"hit_flash.amount"`, see *Runtime shader params* below) **for entity `id` alone**; its material stays shared and unchanged. `value` is a number or an array of numbers; errors on a param the shader does not expose at runtime |
| `Material.GetShaderParam` | `(id, name)` → the value entity `id` draws with (a number, or an array for a vector param): its override, else its material's value, else the shader's baked default |
| `Material.ClearShaderParam` | `(id [, name])` — drop entity `id`'s override of `name`, or all of its overrides; it draws with its material's values again |
| `Material.SetAssetShaderParam` | `(asset, name, value)` — set a runtime param on the **material asset** named `asset` (Unity's `sharedMaterial`): every entity using it sees it, unless it overrides the param; saves with the scene. Errors on an absent asset |
| `Material.GetAssetShaderParam` | `(asset, name)` → the asset's value: the one set, else the shader's baked default |
| `Material.SetShaderTexture` | `(id, slot, path)` — point an extra texture slot of the material's surface shader (`"mask"`, see *Shader textures* below) at a texture path (a PNG or an `rt:<name>` render texture); `nil` or `""` clears it back to white; errors on an unknown slot |

### Map coordinates: tiling, offset and world mapping

Where a material reads its maps (#1573) follows Unity: URP/HDRP Lit's **Tiling** and
**Offset**, and HDRP Lit's **Base UV Mapping**. They apply to every main map at once
(base colour, metallic, roughness, normal, emissive); there is no per-map tiling.
Each is a field of the material, with a `Set` and a `Get`, saved with it (written
to the scene file even at its default), taken by `DefineAsset` by the key
in brackets, and shown in the Inspector's Material card under the maps.

| Function | Signature |
|---|---|
| `Material.SetTiling` / `GetTiling` | `(id, {x, y})` [`tiling`] — Unity's *Tiling*, `mainTextureScale`: how many times the maps repeat across UV0, scaled from the image's bottom edge as Unity's is, or across `world_size` metres under a world mapping. Default `{1, 1}`; each lane clamped to `[-1000, 1000]`. Takes `{4, 2}` or `{x = 4, y = 2}`, returns `{x, y}` by position |
| `Material.SetOffset` / `GetOffset` | `(id, {x, y})` [`offset`] — Unity's *Offset*, `mainTextureOffset`, in texture repeats, added after the tiling, with Unity's sign: under `UV0`, +y slides the texture **down** the surface and +x toward the UVs' u = 0 side (left, on an upright unwrap), so a Unity material's numbers carry over unchanged. Under `Planar` and `Triplanar` a positive lane moves the texture toward the world's -X and -Z (and down, -Y, on a wall's projection), as HDRP's does. `GetOffset` returns what was set. Default `{0, 0}` |
| `Material.SetUvMapping` / `GetUvMapping` | `(id, mode)` [`uv_mapping`] — HDRP's *Base UV Mapping*: `"UV0"` (default: the mesh's UVs), `"Planar"` (projected straight down world Y: floors and terrain tile over world X and Z, walls stretch) or `"Triplanar"` (projected along each world axis and blended by the surface normal: every face of any mesh shows the texture at the same size in metres, however the entity is scaled, upright on every wall and mirrored on no face seen from outside; a floor's reads upright facing -Z, as `Planar`'s does; a face turned to read that way is turned within its repeat, so under `wrapMode` `"Clamp"` or `"Mirror"` every face has its plain repeat over the same stretch of world, 0 to `world_size` metres on each axis at the default tiling and offset) |
| `Material.SetWorldSize` / `GetWorldSize` | `(id, metres)` [`world_size`] — how many metres one repeat of the texture covers under `Planar` and `Triplanar`, in `[0.01, 100]` (default 1; HDRP's *World Scale* is its inverse). Ignored under `UV0` |
| `Material.SetBlendSharpness` / `GetBlendSharpness` | `(id, power)` [`blend_sharpness`] — how sharply `Triplanar` turns from one projection to the next across a rounded face, in `[1, 64]` (default 4): the normal's components are raised to this power before they weight the three projections, so 1 blends widely and 64 is a hard seam |
| `Material.SetHeightScale` / `GetHeightScale` | `(id, depth)` [`height_scale`] — how deep the height map's black lies, as a **fraction of one repeat's width** (its narrower side, where `tiling` differs per axis), in `[0, 0.2]` (default 0.02; HDRP's *Amplitude*). It is scale-free, like Snyder's tile units: a material keeps its look at any `tiling`, and under a world mapping it is `height_scale × world_size / tiling` metres (one repeat is `world_size / tiling` metres wide), as the shader marches it (HDRP's amplitude in centimetres needs the mesh's real size, which a UV0 material does not know). 0 draws as no height map; the Inspector shows it while the material has one |
| `Material.SetHeightMinSteps` / `GetHeightMinSteps` | `(id, steps)` [`height_min_steps`] — HDRP Lit's *Minimum Steps* of pixel displacement: how many steps the height map's march takes where the view meets the height field head on, a whole number in `[1, 64]` (HDRP's limits; default 5). A value above `GetHeightMaxSteps` is refused with an error that says so (raise the maximum first; `DefineAsset` takes the pair in either order). The march blends to the maximum as the view grazes |
| `Material.SetHeightMaxSteps` / `GetHeightMaxSteps` | `(id, steps)` [`height_max_steps`] — HDRP Lit's *Maximum Steps*: the march's steps where the view grazes the height field, a whole number in `[1, 64]` (default 15); one below `GetHeightMinSteps` is refused. **Raise both for a deep relief of fine features in a large repeat** (battens, slats, a grille): one step travels the depth's slant across the surface divided by the count, so a gap narrower than a step is skipped and the far side drawn over it. **Each step is one more height-map read on every pixel the material covers** (the march runs per pixel, near the camera, before the fade): 64 steps cost about four times the default's 15 at a grazing view, and a material on most of the screen pays it on most of the screen, so raise them on the material that needs them, not on every one. The Inspector shows both while the material has a height map |

Under `Planar` and `Triplanar` the normal map has no mesh tangents to lean on: each
projection's sample is reoriented onto its world axis (the *whiteout* blend), so a
brick wall's bumps face out of every side of a box. The projections are in world
space, so the texture stays put as an entity moves through it: use world mapping
for static level geometry (a greybox of scaled primitives sharing one material), and
UV0 for anything that moves. A surface shader's UV blocks (`uv_scroll`, see *Surface
shaders* below) move UV0, so they apply under `UV0` only. Their speeds are in the
mesh's own UV space, where v runs down the image as in glTF, so `uv_scroll`'s +y
scrolls the texture **up** the surface, the opposite of Offset's +y. A `Cutout` material's
shadow is clipped where its surface is, through the same Tiling, Offset and mapping.

Tiling and Offset follow Unity's `TRANSFORM_TEX` (`uv * Tiling + Offset`, with v
running up the image), not glTF's v-down UVs (#1851). So under `UV0` a Tiling of
`{1, 2}` repeats the image twice up the surface from its bottom edge, and an Offset
of `{0, 0.25}` lowers it by a quarter of one repeat:

```lua with=id
-- A wall texture whose bottom row sat 0.25 repeats too high: slide it down.
Material.SetOffset(id, {0, 0.25})
```

The pivot shows where a texture does not repeat. With a texture whose `wrapMode`
is `"Clamp"` (`Assets.md`), Tiling `{1, 2}` fills the bottom half of the surface and
stretches the image's top row over the top half; with `"Mirror"` an even y tiling
starts the surface's top with a flipped copy. Both are what Unity draws.

```lua with=id
-- Two boxes of different scale, one material: the same 0.5 m tiles on every face.
Material.SetUvMapping(id, "Triplanar")
Material.SetWorldSize(id, 0.5)
Material.SetTiling(id, {1, 1})
```

### Detail layer: a second tiling

A material can carry a **detail layer** (#1997), Unity HDRP Lit's *Detail Map*: one
more texture, read at a tiling of its own over the main maps, so a 2048 px carpet
can carry fine tufts at 0.5 m and a coarse base at 20 m without a repeat showing.
It changes three surface inputs **before lighting**, the way HDRP does, so it never
tints highlights or reflections (unlike the surface blocks `detail_overlay` and
`triplanar_detail`, which multiply the lit colour): the albedo, the roughness and
the shading normal. On a metal the albedo is also its reflectance, as in HDRP, and
the detail map's albedo is grey, so it brightens or darkens a metal's reflection
without changing its hue; set `detail_albedo_scale` to 0 to leave it untouched.

The map is HDRP's packing, read raw (its import's *sRGB* is turned off when it is
assigned): **R** the desaturated albedo, **G** the normal's Y, **B** the
smoothness (1 − roughness), **A** the normal's X, each neutral at 0.5 (128). R and B
push the albedo and smoothness toward black/white or 0/1 by their distance from
0.5 times their scale (the albedo in HDRP's square-root space); G and A are a
tangent-space normal bent onto the main shading normal (the main normal map's
bumps included). No detail is drawn while the map's file is missing or still
loading.

A **detail mask** (HDRP Lit's *Detail Mask*, which HDRP reads from its mask map's
blue; rusty has no mask map, so it is a texture of its own) limits where the layer
applies: its **red** channel, read raw, **white full detail and black none**, lerps
each of the three results (albedo, smoothness, normal) back toward the surface's own
value per texel, as HDRP's `detailMask` does. A wall's glossy skirting tiles in a
render's texture keep no grain under a mask that is black on them. It is read at the
**main maps' coordinates** (not the detail's tiling), under every UV Mapping, and
through the height map's parallax shift like the other main maps, so it lines up
with the base colour it was painted over. No mask applies the detail everywhere, and
so does a mask file that is missing or still loading; a mask without a detail map
draws nothing. A `Default` image named as a mask becomes `SingleChannel` (`Assets.md`,
`textureType`).

The layer shares the material's **UV Mapping**: under `UV0` it is read at the main
maps' tiled UV times `detail_tiling` plus `detail_offset` (HDRP's *Link Details
with Base*, with Unity's sign as `SetOffset`), so a Tiling of `{4, 4}` and a
detail Tiling of `{8, 8}` repeats the detail 32 times across the mesh; under
`Planar` and `Triplanar` it is projected from world space like the main maps, one
repeat per `detail_world_size` metres, then tiled and offset by its own values.

**Shifted per object** (`detail_shift_per_object`, off by default): copies of one model wear
the same stains in the same places, which gives a street away. With it on, each **static**
object ([`Scene.SetStatic`](Scene.md)) shows another part of the map, by where it stands in the
level, and copies still share their draw.

- **`UV0` only.** `Planar` and `Triplanar` already differ from place to place, and ignore it.
- **An object that is not static wears the layer unshifted**, so nothing slides under it.
- The place is the authored one, to half a metre: the same level looks the same every time,
  whatever the floating origin does. Moving a static object in the editor changes its marks, and
  two within the same half metre share theirs.
- The levels of an `LODGroup` below it take the group's place, so marks stay through a switch.
  Any other child is an object of its own.
- A batch of grass or particles is not told apart: a clump takes its ground's shift, a mesh
  particle none.

What shows the camera a scene draws the layer, shifted or not: the main view, a render texture,
a probe's capture. Traced rays (reflections, the surface cache), the lightmaps' bounce and a streamed
world's stand-ins read no detail layer.

Each field below is saved with the material in its `detail` table (absent until
one is set), taken by `DefineAsset` either by the key in brackets or nested as
`detail = { map = "d.png", mask = "m.png", tiling = {8, 8}, world_size = 0.5,
albedo_scale = 1, normal_scale = 1, smoothness_scale = 1, shift_per_object = true }` (`mask` and `shift_per_object` are written only
when set), and shown in the Inspector's Material card under *Detail Map* (a path
field: empty is no map) and, once a map or a mask is set, *Detail Mask* (empty is no mask). `Get` returns `nil` for an entity without a material
and the default for a material without a detail layer.

| Function | Signature |
|---|---|
| `Material.SetDetailMap` | `(id, path)` — the packed detail map; `""` clears it (the layer's other fields are kept; on a material with no layer it writes nothing). No detail is drawn without one, nor while its image is missing or still loading. A nested `detail` table in `DefineAsset` refuses a key it has no field for, naming it, and clamps each value to the range below |
| `Material.SetDetailMask` / `GetDetailMask` | `(id, path)` — the detail mask (above): red lerps each detailed result back toward the surface's own value per texel, read at the main maps' coordinates; `""` clears it (the layer's other fields are kept; on a material with no layer it writes nothing). `GetDetailMask` returns the path, or `nil` without a material, a detail layer or a mask |
| `Material.SetDetailTiling` / `GetDetailTiling` | `(id, {x, y})` [`detail_tiling`] — repeats of the detail per repeat of the main maps under `UV0`, or across `detail_world_size` metres under a world mapping. Default `{1, 1}`; each lane clamped to `[-1000, 1000]` |
| `Material.SetDetailOffset` / `GetDetailOffset` | `(id, {x, y})` [`detail_offset`] — in detail repeats, added after the detail tiling, with `SetOffset`'s sign under each mapping. Default `{0, 0}` |
| `Material.SetDetailShiftPerObject` / `GetDetailShiftPerObject` | `(id, on)` [`detail_shift_per_object`] — each static object shows another part of the map (above). Default `false`; read under `UV0` only |
| `Material.SetDetailWorldSize` / `GetDetailWorldSize` | `(id, metres)` [`detail_world_size`] — how many metres one repeat of the detail covers under `Planar` and `Triplanar`, in `[0.01, 100]` (default 1). Ignored under `UV0` |
| `Material.SetDetailAlbedoScale` / `GetDetailAlbedoScale` | `(id, scale)` [`detail_albedo_scale`] — HDRP's *Detail Albedo Scale*, in `[0, 2]` (default 1): 0 leaves the albedo alone |
| `Material.SetDetailNormalScale` / `GetDetailNormalScale` | `(id, scale)` [`detail_normal_scale`] — HDRP's *Detail Normal Scale*, in `[0, 2]` (default 1): 0 leaves the normal alone |
| `Material.SetDetailSmoothnessScale` / `GetDetailSmoothnessScale` | `(id, scale)` [`detail_smoothness_scale`] — HDRP's *Detail Smoothness Scale*, in `[0, 2]` (default 1): 0 leaves the roughness alone |

```lua with=id
-- A carpet: a coarse base every 4 m, fine tufts every 0.5 m, both in world space.
Material.SetUvMapping(id, "Planar")
Material.SetWorldSize(id, 4)
Material.SetDetailMap(id, "textures/carpet_detail.png")
Material.SetDetailWorldSize(id, 0.5)
```

### Transparent surfaces

A `Transparent` material does more than fade by `alpha` (#1523). Each knob below is a
field of the material (it saves with it, `DefineAsset` takes it by the key in
brackets, and the Inspector's Material card shows it), with a `Set` and a `Get`.
`Get` returns `nil` for an entity without a material; `Set` creates one, as every
setter does, and raises an error naming what the field takes for a value it can't
(an unknown name, a number for a boolean). Names are read in any case. The knobs
follow Unity: URP Lit's blending options, and HDRP Lit's refraction, absorption and
thin translucency; a dielectric's reflectance (`ior`, `specular`, `specular_color`)
follows glTF's `KHR_materials_ior` and `KHR_materials_specular`, and applies to every material, opaque too. They leave out what HDRP spends most on (diffusion profiles,
rough refraction, order-independent transparency).

| Function | Signature |
|---|---|
| `Material.SetBlendMode` / `GetBlendMode` | `(id, mode)` [`blend_mode`] — URP's *Blending Mode*: `"Alpha"` (default; `alpha` of the surface over the rest), `"Premultiply"` (the colour is already premultiplied: it is added whole, covering `alpha` of what is behind), `"Additive"` (added onto what is behind, scaled by `alpha`), `"Multiply"` (multiplies what is behind; `alpha` fades the tint toward white) |
| `Material.SetPreserveSpecular` / `GetPreserveSpecular` | `(id, on)` [`preserve_specular`] — URP's *Preserve Specular Lighting*, on by default: only the diffuse is faded by `alpha`, so reflections and highlights stay whole on clear glass, and the opacity rises toward grazing angles with the Fresnel reflection (URP's `alpha * (1 - reflectivity) + reflectivity`, at the view angle), so water seen flat reflects more and shows less of the floor. Ignored under `Premultiply` and `Multiply`, as URP ignores it |
| `Material.SetRefractionModel` / `GetRefractionModel` | `(id, model)` [`refraction_model`] — HDRP's *Refraction Model*: `"None"` (default), `"Planar"` (the surface is a slab `thickness` thick: water, a thick pane; HDRP's *Planar*, its code's `RefractionModelBox`), `"Thin"` (HDRP's thin shell, a fixed 5 mm slab, so a window or a bubble barely bends) or `"Sphere"` (the surface is a solid sphere `thickness` across that touches it at each pixel: a glass ball, a full glass, a lens, each of which turns what is behind it upside down; HDRP's *Sphere*). The view ray bends by the shading normal, its normal map included, so ripples bend the floor. Under `"Planar"` and `"Thin"`, where the bent ray would land on something in front of the surface it reads straight through, as HDRP does. Under `"Sphere"` the ray bends going in and again coming out, and steps through the opaque copy, inside the glass and then past it, until it meets something, up to 270 m away (fading past about 70, and sooner for a ray that crosses most of the screen); a ray that meets nothing shows what is drawn behind everything where it points (the sky, a `"SolidColor"` background, what the cameras under an overlay drew) and, where it points off the screen, the reflection probes or the sky, never the screen's edge, under the fog before the surface (an orthographic camera's ray shows the probes or the sky, not the background), and one that passes behind an object sees nothing of what that object hides. Cost: one march of up to 48 steps, and up to 16 inside the glass, per pixel a `"Sphere"` surface covers, where the others read the copy twice |
| `Material.SetRayTracedRefraction` / `GetRayTracedRefraction` | `(id, on)` [`ray_traced_refraction`] — off by default: what a `"Planar"` or `"Sphere"` surface bends to is looked up on screen first and, where the screen has no answer, traced with one ray (*Ray-traced refraction*, below). It does nothing under `"None"` and `"Thin"`, nor under `Additive` and `Multiply` |
| `Material.SetIndexOfRefraction` / `GetIndexOfRefraction` | `(id, ior)` [`ior`] — the index of refraction in `[1, 2.5]`: water 1.33, glass 1.5 (the default). It bends a refracting surface (HDRP's *Index of Refraction*) and, on any material, opaque too, sets how much a dielectric reflects head-on (glTF's `KHR_materials_ior`): F0 = `((ior - 1) / (ior + 1))²`, 0.04 at 1.5 (what every material reflected before, #1998), about 0.02 for water at 1.33. A metal reflects its base colour whatever its `ior`; `metallic` mixes between the two |
| `Material.SetSpecular` / `GetSpecular` | `(id, strength)` [`specular`] — glTF's `KHR_materials_specular` *specularFactor*, in `[0, 1]` (default 1): scales the dielectric reflectance `ior` gives, head-on and at grazing angles (it is also the extension's F90, the reflectance a dielectric's Fresnel rises to at the rim; a metal's stays 1), so 0 takes a dielectric's reflections, rim and highlights away at every angle. F0 = `min(((ior - 1) / (ior + 1))² × specular_color, 1) × specular × level × tint`, per channel, and F90 = `specular × level`, where `level` is the specular map's texel (`SetSpecularMap`; 1 without one) and `tint` the specular colour map's (`SetSpecularColorMap`; white without one). The extension puts `tint` inside the `min`; here it scales after it, which differs only where `specular_color` already raises the reflectance past a mirror |
| `Material.SetOcclusionStrength` / `GetOcclusionStrength` | `(id, strength)` [`occlusion_strength`] — glTF's `occlusionTexture.strength`, in `[0, 1]` (default 1): how much of the occlusion map applies (`1 + strength × (map − 1)`); the Inspector shows it while the material has an occlusion map. A glTF's strength imports into it, clamped as a `Set` is. A lightmap bake reads it as the renderer does: held to `[0, 1]`, and a NaN in a hand-written file applies the map whole |
| `Material.SetSpecularColor` / `GetSpecularColor` | `(id, {r, g, b})` [`specular_color`] — `KHR_materials_specular`'s *specularColorFactor* (default white): tints a dielectric's reflectance, each channel in `[0, 25]`. Above 1 it raises it, up to a mirror (the `min` above): a window pane drawn as one quad stands for two glass surfaces, so it reflects about 8 %, not 4 %, at `{2, 2, 2}` (`Material.SetSpecularColor(pane, {2, 2, 2})`), without `metallic`, which would tint its reflection with its base colour. What the surface reflects is not diffused too (URP's specular workflow: the diffuse is scaled by `1 -` its strongest channel), and a `Transparent` one's preserve-specular opacity rises with it. A glTF's `KHR_materials_ior` and `KHR_materials_specular` import into `ior`, `specular` and `specular_color`, clamped to the ranges above as a `Set` is, its `specularTexture` into `specular_map` (`SetSpecularMap`) and its `specularColorTexture` into `specular_color_map` (`SetSpecularColorMap`). An imported `ior` of 0, which the extension reads as infinite (a dielectric that reflects `min(specular_color, 1) × specular`), imports as `ior` 1.5 with `specular_color` raised 25 times (clamped to 25): the same reflectance, and a refraction that stays defined |
| `Material.SetThickness` / `GetThickness` | `(id, metres)` [`thickness`] — how thick the surface is, in `[0, 10]` (default 1), as HDRP's *Thickness*: a `Planar` refraction's slab depth or a `Sphere`'s width, best set to the object's own (a `Thin` one is always 5 mm), and the depth an absorbing surface absorbs over where only the sky is behind it, whatever its refraction model but `Sphere` |
| `Material.SetTransmittanceColor` / `GetTransmittanceColor` | `(id, {r, g, b})` [`transmittance_color`] — HDRP's *Transmittance Color*: the colour light keeps after `absorption_distance` metres through the surface (Beer-Lambert), each channel in `[0, 1]`. White, the default, absorbs nothing; any other colour tints and darkens what is behind by how far it is behind the surface, so shallow water stays clear and the deep end takes the colour. A `Sphere` absorbs over the way through the glass instead (`thickness` at its middle, less toward its rim), whatever is behind it; only what stands nearer than that, inside the sphere, is absorbed over less |
| `Material.SetAbsorptionDistance` / `GetAbsorptionDistance` | `(id, metres)` [`absorption_distance`] — HDRP's *Absorption Distance*, where light has kept exactly `transmittance_color`, in `[0.01, 100]` (default 1) |
| `Material.SetSortingPriority` / `GetSortingPriority` | `(id, priority)` [`sorting_priority`] — HDRP's *Sorting Priority*, an integer in `[-50, 50]` (default 0; a fraction rounds, a value past the range is clamped, a scene file's too): where a `Transparent` surface draws among the others. Translucent draws are ordered by it first, a lower one drawing earlier and a higher one on top whatever their depths (HDRP adds it to the material's render queue, which Unity sorts before depth), then back to front. It is how one object's slots are ordered (all of them share its bounds' centre depth, *Rendering modes* below): a bottle's refracting liquid at -1 draws before its glass shell at 0, so the glass draws over it rather than the liquid erasing it. Mesh particles with a `Transparent` material take it too |
| `Material.SetDepthPostpass` / `GetDepthPostpass` | `(id, on)` [`depth_postpass`] — HDRP's *Transparent Depth Postpass*, off by default: after the translucents drew, the surface writes its depth, so depth of field focuses on it and motion blur moves it rather than what is behind it, and soft particles and world canvases meet it. Fog needs none: each surface is fogged where it is drawn. SSR reflections on it are `receive_ssr`'s (below), which needs no postpass |
| `Material.SetWritesMotion` / `GetWritesMotion` | `(id, on)` [`writes_motion`] — HDRP's *Transparent Writes Motion Vectors*, off by default: after the translucents drew, the surface writes its own motion and view depth into the velocity target (not into the depth buffer, unless `depth_postpass` is on too), so TAA, motion blur and depth of field move it as a solid rather than as what is behind it. For solid-looking translucents (a plasma ball, a glass bottle thrown across the room). Only in a view that has a velocity target (TAA, motion blur, depth of field or SSR on) |
| `Material.SetReactive` / `GetReactive` | `(id, name)` [`reactive`] — how reactive a `Transparent` surface is under TAA (FSR2's *reactive mask*, `Graphics.md` → *TAA*): `"Auto"` (the default: its alpha, or what it adds or multiplies, while it moves; a still one keeps its history as `"Off"` does, so calm water and glass need no setting; `Graphics.md` says what counts as still), `"Off"` (the history smooths it as an opaque surface, moving or not), `"Full"` (0.9, FSR2's maximum: a fast effect). Ignored while an `LODGroup` cross-fades the surface. Only in a view running TAA |
| `Material.SetReceiveSsr` / `GetReceiveSsr` | `(id, on)` [`receive_ssr`] — HDRP's *Receive SSR* and *Receive SSR Transparent* in one switch, whose default follows the render mode until it is set: on for `Opaque` and `Cutout`, off for `Transparent` (the getter returns the value in force; a set value stays through a render-mode change). Where the camera runs screen-space reflections (`Graphics`' SSR, on the base camera), an opaque or cutout surface with it off keeps its sky or reflection-probe reflection, as with SSR off (#2004: a surface whose SSR would read wrong, without raising the scene's `min_smoothness`). A smooth `Transparent` surface with it on traces its own reflected ray against the opaque scene and puts what it hits in place of its sky or reflection-probe reflection, faded by the same smoothness and screen-edge rules as an opaque surface, except that its hit is sharp (the opaque copy has no mip pyramid), so it reflects only from a smoothness of 0.7 (roughness 0.3), or from the volume's `min_smoothness` when that is higher, whole from 0.9 (or from just above a `min_smoothness` of 0.9 or more); a miss keeps the probe, or under SSR's `"Mixed"` tracing takes a ray traced against the scene, moving objects included (`trace_dynamic_objects`), from the nearest such surface (`Graphics`, *Mixed*). So water shows the player, a ball or an enemy moving above it. It reflects only opaque things (other translucents are not in the opaque copy). Cost: on a transparent, one march per pixel the surface covers, at SSR's quality, and under `"Mixed"` one ray per ray texel of the nearest such surface; with SSR off, or no such surface on screen, nothing; on an opaque surface, turning it off saves the SSR pass's march on its pixels. A transparent too rough to ever reflect (roughness 0.3 or more, with no roughness map) traces nothing and asks for no opaque copy |
| `Material.SetTransmission` / `GetTransmission` | `(id, amount)` [`transmission`] — HDRP's thin *Translucent* type, in `[0, 1]` (default 0): how much of a light behind the surface comes through as diffuse light (a leaf, a lampshade, a cloth banner lit from behind). Any material, opaque or transparent; the surface is shaded with its normal toward the viewer, as HDRP flips a double-sided translucent's |
| `Material.SetTransmissionColor` / `GetTransmissionColor` | `(id, {r, g, b})` [`transmission_color`] — HDRP's *Transmission Tint*, the colour that light takes on its way through (default white); each channel in `[0, 1]` |
| `Material.SetVertexColors` / `GetVertexColors` | `(id, on)` [`vertex_colors`] — whether the mesh's own colours multiply the base colour and alpha, off by default; no imported or scripted mesh has any (*A mesh's own colours*, below). Any material, opaque too |
| `Material.SetReceiveShadows` / `GetReceiveShadows` | `(id, on)` [`receive_shadows`] — URP's *Receive Shadows*, on by default: off, neither the sun's cascades nor a point or spot light's shadow lands on the surface (a wall's shadow stays off the water). Any material, opaque too; the surface still casts its own |

Refraction and absorption read the **opaque copy** (Unity's *Opaque Texture* and
*Depth Texture*): the camera's colour and depth after its opaque pass and
screen-space reflections, made only on a frame that shows a surface that refracts
or absorbs (or traces SSR with `receive_ssr`, or whose shader's `custom` block calls
[`scene_behind`](Shader.md#your-own-wgsl-the-custom-block), under any blend mode), and counted in
`Debug.Stats().opaque_copies`. So what a refracting
surface shows behind it is the opaque scene (other translucents behind it are not
in the copy, as in Unity), and only under `Alpha` or `Premultiply`: an `Additive` or
`Multiply` surface adds to or tints what is behind it, and has nothing to bend.

#### Ray-traced refraction

`Material.SetRayTracedRefraction(id, true)` is for a glass seen up close, which bends light the
most: a bent ray often leaves the screen, or passes behind something, and there the opaque copy
has no answer. The ray first steps through the copy, from the surface through the glass and on from where
it lets the ray out, so a floor nearer than `thickness` shows. Where that
falls short (off the screen, behind something, past its reach), **one ray** is traced from the
surface against the scene, along the same way (a short stretch inside the glass, then the
rest if that was clear), and shaded as SSR's *Mixed* rays are ([`Graphics`](Graphics.md),
*Screen-space reflections*: what it leaves out, and that the surface cache lights its hit where
it runs). It hits static and moving solid objects on the base camera's culling mask; a skinned
mesh only as its *Ray mesh* (`Mesh.SetRayMesh`), and no other glass. A ray that hits nothing shows
what any refracted ray does, the background or the reflection probes. What it finds is under the
scene's fog and volumetric fog, and absorbed by the glass.

It needs no SSR, and a surface with `receive_ssr` too keeps its reflected ray and its refracted one
apart. Only a base camera traces, the screen's or a render texture's: on an overlay camera (a viewmodel) the surface marches the
screen alone, as it does in a debug view and where the ray-traced tree does not fit the GPU. Where
two such surfaces cover a pixel the nearest takes the ray. A mesh particle that wears such a
material marches the screen alone, but for a ray where another such surface's rectangle (below) holds it. A `"Planar"` surface with it on steps
through the copy too, so it no longer reads straight through where its ray lands on something in
front.

The rays' resolution, the march's steps and the rays' length are the quality preset's
(`ray_traced_refraction`, [`Graphics`](Graphics.md), *Quality presets*), whose `active = false`
leaves the march alone. Only the screen rectangle that holds
the surfaces in view is drawn and traced, so a small one costs little. With no such surface in view nothing is traced or drawn for it and no target
is held; the ray tree is kept for when one comes back. Its texels are `Debug.Stats()`
`refraction_ray_texels`, its GPU time `gpu_passes` `refraction_rays` (the march's is in
`transparent`). On an RTX 2060 at 1920×1080, a drinking glass a sixth of the screen wide and nearly all
of it high took 0.67 ms of `refraction_rays` at divisor 1, 0.22 at 2 and 0.09 at 4, and about 0.07 ms more of
`transparent` than the same `"Sphere"` without the flag.

### Material slots

An entity's `MaterialComponent` holds a **list** of library keys, one per material
run of its mesh, in the mesh's order (Unity's `Renderer.sharedMaterials`, #1285).
Importing a model splits each mesh into runs at every material boundary — a glTF
mesh's primitives, an FBX mesh's per-polygon materials, an `.obj` object's `usemtl`
groups — while the mesh stays one addressable sub-object (`model.fbx::Body`).
Instancing it fills one slot per run with the **name** of that run's material, and the slot
wears the project's material of that name (*Imported materials*); a run with no material, or
an unnamed one, gets the engine default. A primitive, or any one-material mesh, has one
slot. As in Unity, the list and the runs need not match:

- **fewer materials than runs:** a run past the end of the list is not drawn;
- **more materials than runs:** each extra material draws the last run again, over
  it (a second pass, as Unity does).

| Function | Signature | Returns |
|---|---|---|
| `Material.Get` | `(id)` | the first slot's library key (Unity's `sharedMaterial`), or `nil` if the entity has no Material |
| `Material.Set` | `(id, key)` | — points the first slot at library material `key`, attaching a Material if the entity has none |
| `Material.GetAll` | `(id)` | an array of the library key of every slot, in run order (empty if the entity has no Material) |
| `Material.SetAt` | `(id, index, key)` | — points slot `index` (0-based, Unity's `sharedMaterials[i]`) at library material `key`; the other slots are untouched |

`index` is 0-based, like every index argument in rusty's API (`Probe`,
`Reflection`, `Layers`, pads). `GetAll` returns a Lua array, which starts at 1, so a
loop over it passes `i - 1`:

```lua with=e:Material
for i, key in ipairs(Material.GetAll(e)) do
    Material.SetAt(e, i - 1, key)
end
```

`Set` and `SetAt` raise an error, and change nothing, when `index` is past the
entity's slots (one per run of its mesh, or its list's length when that is longer)
or the library has no material `key`. Setting a slot past the end of the list grows
it, every new slot up to `index` taking `key`. The slots save with the scene.

```lua with=e:Material
Material.DefineAsset("chrome", { metallic = 1.0, roughness = 0.1 })
Material.Set(e, "chrome")
print(Material.Get(e), #Material.GetAll(e))   -- chrome  1
```

### What each slot is, and how big its parts are

| Function | Signature | Returns |
|---|---|---|
| `Material.GetSurfaces` | `(id)` | one table per material slot, in slot order: `surface`, `part_m`, `w10`, `w50`, `up`. Empty for an entity with no mesh, or no entity |

`surface` and `part_m` are what the model file says of the material
([`Assets`](Assets.md#what-a-materials-extras-says)); each is `nil` when it says nothing,
and both are for a primitive or a mesh built by a script. `w10`, `w50` and `up` are
measured on the mesh as it stands, at the entity's world scale and rotation (a skinned
mesh in its bind pose), and are `nil` for a slot whose faces cover no area.

- **A part** is the faces of one slot that share an edge and turn less than 30° from
  each other. Its width is 2 × area ÷ outline, so a long strip reads its width (a
  6 × 6 cm bar reads 6 cm) and a square face half its side.
- `w10` and `w50` are widths in metres: a tenth, and half, of the slot's area lies on
  parts no wider.
- `up` is the share of the area facing within 45° of straight up, 0 to 1.

Every call measures again: read it once, not every frame.

**Where `part_m` is needed.** The measure reads the mesh, so it misreads a part the mesh
does not draw as it is. A curved surface that closes on itself is one part whose outline
is only its two ends: a pipe 10 cm across and 3 m long reads 3 m. A railing or other
ironwork drawn as one sheet with the bars in its texture reads the sheet: 3 × 1.1 m reads
0.8 m. Bars modelled as boxes read right. `part_m` is returned as the file writes it,
in metres, with no scale applied, and does not change `w10` or `w50`.

```lua with=e:Material
for i, slot in ipairs(Material.GetSurfaces(e)) do
    print(i - 1, slot.surface, slot.part_m or slot.w50, slot.up)
end
```

### Texturing a whole model from a style: `Material.ApplyStyle`

One call textures a model: the model file says which **surface** each of its materials is
([`Assets`](Assets.md#what-a-materials-extras-says)), a **style file** in the project says how
each surface looks, and the mesh says how big its parts are. Another style over the same
models is another look.

| Function | Signature | Returns |
|---|---|---|
| `Material.ApplyStyle` | `(id, path)` | `{ slots, kept, baked, reused, missing }`: how many slots wear the style, how many were set by hand and kept, the names of the map sets it baked, how many it found already baked, and the surfaces the style lacks |

```lua no-run
local house = Scene.Instantiate("assets/models/brownstone.glb")
local did = Material.ApplyStyle(house, "engine/materials/lived_in.style.json")
print(did.slots, #did.baked, did.reused, table.concat(did.missing, ", "))
```

It reaches `id` and every child, so a call on a street textures its buildings. It is an
authoring call: a set not baked yet takes about a second at 512² and ten or more at 2048²,
and the call returns when all are done.

**The style file** is `<name>.style.json`, named by its path from the project root, or by an
`engine/…` path. `<name>` (letters, digits, `_`, `-`) starts the name of every material the
style makes, so two styles of a project need two names. The engine ships one,
`engine/materials/lived_in.style.json`: copy it into the project and edit the copy.

```json
{
  "wear": 0.25,
  "surfaces": {
    "brick": {
      "graph": "engine/textures/library/brick_wall.graph.json",
      "faces": "wall",
      "units": ["brick_w_m", "brick_h_m"],
      "colors": ["#8e4a35", "#7a3f2c", "#9a6248", "#6b4a3e"]
    },
    "sidewalk": {
      "graph": "engine/textures/library/paving_slabs.graph.json",
      "faces": "floor", "units": ["slab_m"], "fit": true
    },
    "glass": "keep"
  },
  "names": { "Old_facade": "brick" }
}
```

| Key | Default | Means |
|---|---|---|
| `wear` | required | 0 (new) to 1 (derelict), for the whole style |
| `seed` | 0 | changes which variant each model gets, and the pattern of every map |
| `texels_per_m` | 512 | how sharp the maps are, 16 to 2048; a low one makes a quick draft |
| `surfaces` | required | one row per surface name, or `"keep"` to leave the model's own material (glass) |
| `names` | none | material name to surface, for a material that names no surface itself |

A row:

| Key | Default | Means |
|---|---|---|
| `graph` | required | a texture graph whose sizes are metres: one from [the library](Texture.md#graphs--a-recipe-as-one-node), or the game's own with a number param `tile_m` |
| `faces` | `"any"` | `"wall"` or `"floor"`: warns when the part stands the other way, and sets the default `variants` |
| `units` | none | the graph's params that size its bricks, boards or slabs |
| `fit` | `false` | lays the one unit to fit the width of the floor it is on (below) |
| `colors` | the graph's own | `"#rrggbb"` list for the graph's `tint`; each variant takes the next |
| `variants` | 4, a floor 2 | how many looks a broad part has, 1 to 16, or `"per_model"` for one per model file |
| `marks` | by the row | the large marks over a broad part (below): `"wall"`, `"ground"`, `"metal"`, or `"none"`. Unsaid, a `"floor"` takes the ground's, a graph with a `metallic` output the metal's, any other the wall's |
| `params` | none | the graph's other params (`depth_m`, `brick_w_m`, …) |

The graph's `tile_m`, `mark_m`, `wear`, `joints` and `tint` are worked out for each part and
refused in `params`. A graph without `mark_m`, `wear` or `joints` is not given them.

**A feature has one real size and never stretches; the part's width decides which features it
has.** The width is `w50` of `Material.GetSurfaces`, or the file's `part_m` times the object's
scale:

| Class | Width | One repeat | Largest mark | Of the style's wear | Map at 512 texels/m |
|---|---|---|---|---|---|
| `fine` | under 0.15 m | 1 m | none | none | 512² |
| `small` | 0.15 to 1 m | 2 m | 25 mm | 0.3 | 1024² |
| `broad` | 1 m or more | 4 m or more | 100 mm | all | 2048² |

- **Joints** show on a small or broad part at least three times as wide as the unit's short
  side, else the plain finish. The repeat is then the fewest whole units that reach the
  class's. Joints (`joint_m`), whole units or marks under two texels wide are left out.
- **`fit`** divides the width of the floor's largest strip into whole units near the size the
  row gives (a 4 m walk at 1.5 m takes three slabs of 1.33 m), and starts them at its edge, so
  slabs line up with the kerb. A strip that turns a corner or goes round a block is laid from
  its outer corner. One no whole number of units fits, at a size the graph takes, gets the
  plain finish.
- **Large marks** (soot, stains, fading) lie over a broad part in a
  [detail layer](#detail-layer-a-second-tiling) of their own that repeats every 17 m, so a wall's
  4 m repeat does not show. The layer is shifted per object: copies of a building marked static
  show different parts of it. There is one map a family, `<style>.marks.<family>_detail.png`, at
  most 512², which `baked` and `reused` count as a set. They move the albedo by 15 % at most, less
  at a low `wear`, and a style whose `wear` is 0 has none.
- **The variant** comes from the model file's path, so copies of a model match and still
  batch, and a model looks the same in every scene and on every machine. Small and fine parts
  have one.
- **Textures are laid by the mesh's `UV0`, read as metres.** The console warns where one metre
  is off one UV unit by more than 2 %, which a scaled object is too.

**What each kind of object does.** Each mesh is measured where it stands, so one mesh at two
scales can take two classes. A coarser level of an `LODGroup` takes the width of the finest,
and its slabs. A skinned mesh is measured in its bind pose, and the texture moves with its skin. A primitive, or
a mesh a script built, comes from no file and is left alone.

**A slot set by hand is kept.** A slot belongs to the style while it holds the material name its
model gave it, an untouched default, or a material some style made, which its name says:
`<style>.<surface>.<class>.<variant>`, then `plain` on a small or broad part without the joints
its surface has, or the slab size and where the joints start on a fitted floor. Point it at
anything else (`Material.SetAt`) and it is yours, through saves, prefabs and re-imports. Applying
the same style again changes nothing; another replaces what the first set, and drops its
materials that nothing wears any more.

- **To pin a style's look**, copy the material under a name of your own and point the slot at the
  copy. The copy bakes maps of its own, so a later change to the style does not reach it (its
  large marks are still the style's map; `Material.SetDetailMap` names another):

  ```lua no-run
  Material.DefineAsset("my_brick", Material.GetAsset("city.brick.broad.1"))
  Material.SetAt(wall, 0, "my_brick")
  ```

- A material the style already made keeps what you changed on it (its roughness, say) until the
  style's recipe for it changes. Its detail layer too, a cleared one included, unless it reads a
  marks map of the style's that the style no longer gives it. A white one keeps it until the style has its surface.
- **Maps are baked once** to `assets/textures/<material>_<slot>.png` and shared by every model
  and scene. `<material>.baked` beside them notes what they were made from: a changed style,
  graph or source image bakes again, and so does a lost map or one `Material.Rebake` made.

**What it warns of, and what it refuses.** A bad style file is refused whole, with every fault
and its key, and the scene stays as it was. So it does when a bake fails.

- A surface the style lacks, or a material with none in a model where others have one, is drawn
  **plain white**, and the console names the model and the material.
- A model where no material has a surface, by itself or through `names`, is left alone with one
  line in the console.

### Standalone material assets

The setters above mutate the material an *entity* references. To author a reusable
material as a **named asset** from scratch — decoupled from any entity — define it directly into the library, then point an
entity's slot at the name (`Material.Set` / `Material.SetAt`). The asset round-trips through `SceneData`
like any library material (no engine special-casing).

| Function | Signature | Returns |
|---|---|---|
| `Material.DefineAsset` | `(name, recipe)` | — (inserts/overwrites the library asset under `name`) |
| `Material.GetAsset` | `(name)` | the asset's canonical JSON string, or `nil` if absent |
| `Material.Rebake` | `(name [, resolution])` | — (re-bakes the asset's `maps` recipe; errors if it has none) |
| `Material.HasAsset` | `(name)` | `bool` |
| `Material.DeleteAsset` | `(name [, { force = true }])` | an array naming each user it moved to the default material (empty when none); see *Deleting a material asset* below |

The **recipe** is a table (or that table's JSON string — both decode alike) whose shape mirrors the `MaterialAsset` document one-to-one
(every field optional — omit one to take its default; enum values are read in any case), bounded to exactly what the
renderer samples:

```lua with=id
Material.DefineAsset("brick", {
  base_color   = {0.5, 0.25, 0.125},   -- albedo tint (rgb)
  base_color_map = "brick_albedo.png", -- albedo map
  metallic     = 0.0,
  roughness    = 0.8,
  metallic_map = "brick_mr.png",       -- packed metallic→B
  roughness_map = "brick_mr.png",      -- packed roughness→G (same PNG)
  normal_map   = "brick_n.png",        -- tangent-space normal
  emissive     = {0.0, 0.0, 0.0},      -- emissive factor (rgb)
  normal_scale = 1.0,                  -- the normal map's slope, in [0,8]
  emissive_map = "brick_e.png",
  occlusion_map = "brick_ao.png",      -- glTF occlusion→R (its own `occlusion` bake)
  occlusion_strength = 1.0,            -- in [0,1]
  specular_map = "brick_spec.png",     -- KHR_materials_specular level→A
  specular_color_map = "brick_tint.png", -- its colour→RGB (sRGB), F0 only
  height_map   = "brick_h.png",        -- parallax height→R (Opaque only)
  height_scale = 0.03,                 -- depth as a fraction of one repeat, in [0,0.2]
  height_min_steps = 5,                -- march steps head on, in [1,64]
  height_max_steps = 15,               -- march steps at a grazing view, in [1,64]
  render_mode  = "Opaque",             -- "Opaque" (default) / "Cutout" / "Transparent"
  render_face  = "Both",               -- "Front" (default) / "Back" / "Both"
  alpha        = 1.0,                  -- base-color alpha in [0,1]
  alpha_cutoff = 0.4,                  -- alpha-test threshold in [0,1] (read under "Cutout")
  shader       = "brick_toon",         -- authored surface shader ("" / omitted = standard)
})

-- An entity uses the asset by referencing its name:
Scene.AddComponent(id, "Material")   -- attaches a MaterialComponent
-- (point the reference at "brick" — e.g. via the inspector, or load a scene whose
--  entity already references it). Saving the scene persists both the asset and the ref.
```

The map slots point at any PNG — typically one baked by `Texture.Bake` (e.g.
`Material.DefineAsset("brick", { metallic_map = Texture.Bake(recipe,
"out/brick_mr.png", "metallic_roughness"), occlusion_map = Texture.Bake(ao_recipe,
"out/brick_ao.png", "occlusion"), ... })`), but any PNG works. The occlusion map
takes its own `occlusion` bake: the `metallic_roughness` slot writes red 0, which as
an occlusion map would black out every ambient and reflected light on the surface. As in glTF
2.0, `base_color_map`, `emissive_map` and `specular_color_map` are colour and decode as **sRGB**; the
metallic, roughness, normal, occlusion, specular and height maps and every `shader_textures`
slot hold data and are sampled **raw** (#647) — so bake those with their linear `Texture.Bake` slot. One PNG
named in both roles is uploaded once and read each way. The factors +
maps decode through the asset's serde derive, while the validated fields are applied
through the *same* shared ops the per-entity setters use: `alpha`/`alpha_cutoff` clamp
to `[0,1]`, and an unknown `render_mode` string degrades to `Opaque` — so validation is
single-sourced, not re-implemented. `Material.DefineAsset` **overwrites** any existing
asset of that name; a recipe it refuses (a minimum step count above the maximum, a bad
shader texture) defines nothing, and the asset of that name stays as it was.

#### Deleting a material asset

`Material.DeleteAsset(name)` takes a material out of the library, as deleting a
material asset in Unity does (#1576). Its **users** are what names it by its key:
each material slot of an entity, an emitter's mesh particles (`render.material`)
and a live decal (`Decals.Spawn`'s `material`). A material still in use is
**refused**: the error names every user (`entity 3 "Floor" slot 0`, with
`(instance of prefabs/crate.prefab)` for a prefab instance's entity), and nothing
changes. With `{ force = true }` each user falls back to the engine's default
material and the console warns which: a slot to its entity's own default material
(`entity_<id>_material`, created as the default white material when the library has
none, the one *Add Component* attaches), mesh particles and a decal to no material
(the engine default, and the decal's own texture). An absent `name` is an error. The
deletion saves with the scene. A `.prefab` file is never a user: it carries its own
copy of every material it names, which instancing it merges back in. The editor's
Material card has the same **Delete** (a confirm lists the users).

```lua with=id
Material.DefineAsset("checker", { base_color = {0.5, 0.5, 0.5} })
Material.Set(id, "checker")
-- Material.DeleteAsset("checker") would refuse: entity `id` uses it.
local moved = Material.DeleteAsset("checker", { force = true })
-- moved[1] names entity `id`'s slot 0, now on its own default material.
```

#### One call: the maps recipe inside the material — `maps`

Instead of baking each map with `Texture.Bake`/`Texture.BakeSet` and passing the
paths, give the material its **multi-output texture recipe** as `maps` (the same
document `Texture.BakeSet` takes, `outputs` and all). `DefineAsset` bakes it once to
`assets/textures/<name>_<slot>.png` and fills the matching map keys (the
`Texture.BakeSet` result table in `Texture.md` lists which slot fills which key —
`metallic_roughness` fills both `metallic_map` and `roughness_map`):

```lua no-run
Material.DefineAsset("rusty_panel", {
  roughness = 1.0, metallic = 1.0,            -- factors scale the maps, as always
  normal_map = "hand_made_n.png",             -- an explicit map key wins over the bake
  shader = "enemy_toon",                      -- every other key works as above
  maps = {
    resolution = 256, seed = 3,
    nodes = { ... },
    outputs = { base_color = "albedo", normal = "n", metallic_roughness = "mr" },
  },
})
Material.Rebake("rusty_panel", 2048)          -- iterate at 256, ship at 2048
```

- The **recipe is stored on the asset** (`maps` in its JSON and the scene file), so
  the material describes itself: `GetAsset` returns it, and that JSON redefines the
  same material. The baked PNGs are a cache the recipe regenerates. A graph instance
  in it (`op = "graph"`, `Texture`, *Graphs*) is stored as the instance, and its
  file is read on every bake, so an edited graph reaches the maps on the next
  `Rebake`.
- `Material.Rebake(name [, resolution])` re-bakes from the stored recipe to the same
  paths; a `resolution` given is kept in the recipe for the next rebake. A `maps`
  recipe with a `size` (a non-square bake) keeps its aspect, its longer side
  becoming `resolution` (`Texture`, *Non-square bakes*). It is an
  error when `name` is absent or has no `maps`. The next frame draws the new maps
  (#689). A rebake moves each map's Max Size the engine chose to fit the new size,
  never below 2048 (the next of 2048, 4096 or 8192); one the developer chose no
  bake touches; a rebake above 8192 is refused (`Texture`,
  *A bake ships at its size*).
- A map key the material **already holds** is not overwritten by a bake — set by
  hand in the recipe, it wins; one the bake filled points at the same file next time.
  One exception: a map `Material.ApplyStyle` baked for the same slot gives way, so a copy
  of a style's material gets maps of its own.
- Everything is checked before a file is written or the library changes: a bad `maps`
  recipe (an unknown slot, node id or key), or a `name` holding `/` or `\`, is an
  error and `DefineAsset` defines nothing.

An **unknown recipe key** (`metalic_map`) is an error naming it and listing the valid
keys, like every authoring recipe (`Texture`, `Shader`, `Sound`). The **deliberate
exception** is `render_mode`'s *value*: an unrecognized mode degrades to `Opaque`
rather than erroring, matching `Material.SetRenderMode` — opaque is the safe, always
visible fallback.

> **Rendering modes (transparency).** A material's `render_mode` controls how its
> surface composites (#242), mirroring Unity's rendering modes:
> - **Opaque** *(default)* — fully solid, the fast path. `alpha`/`alpha_cutoff` are
>   inert.
> - **Cutout** — alpha-tested hard edges (foliage, chain-link, grates): a fragment
>   whose sampled alpha is below `alpha_cutoff` is discarded, the rest is opaque. Still
>   writes depth and needs no sorting. Its shadow is cut the same way (#648): a leaf
>   card shadows its leaf, not its quad.
> - **Transparent** — alpha-blended (glass, holograms, fades): the surface blends over
>   what is behind it using `alpha` (× the texture's alpha) as the opacity. Drawn in a
>   separate pass after the opaque geometry, sorted back-to-front per object by its world bounds' centre (as
>   Unity sorts renderers; never its origin), with depth
>   testing on but depth writes off — so overlapping translucent surfaces all blend
>   correctly regardless of draw order. (Per-object sort only; intersecting translucent
>   surfaces within one mesh are a known limitation, as in Unity's default.) A
>   material's `sorting_priority` orders the pass first (#2039): a lower priority
>   draws before a higher one whatever their depths, and only at equal priority does
>   depth decide. Every transparent slot of one object sorts at that object's one
>   depth, so at equal priority **an object's slots draw in slot order** (the order
>   of `MaterialComponent.materials`, which is the mesh's material order); set
>   priorities to order them otherwise. Ties keep the order the objects were added
>   in, so the same scene draws the same frame every time.
>
> The current `render_mode`/`alpha`/`alpha_cutoff` are readable back via the scene
> snapshot's per-entity `material` block.

> **All glTF-PBR maps are sampled.** The albedo, metallic, roughness, normal,
> occlusion and emissive maps (and the flat emissive factor), and
> `KHR_materials_specular`'s specular map, all reach the forward shader. Normal
> mapping uses a per-vertex `tangent` attribute — read from the glTF `TANGENT` accessor
> when present, else generated from positions + UVs at import — so it works on imported
> meshes and the engine's procedural primitives alike (#207).

> **A mesh's own colours are ignored unless the material asks for them.** The colour of a
> surface comes from its material, its tint times its map. **No mesh a game has carries colours of
> its own**: the import reads none from a model file (a glTF's `COLOR_0`, a `.blend`'s colour
> attributes, an `.fbx`'s), [`Mesh.Create`](Mesh.md) takes none, and every built-in primitive is
> white. So `vertex_colors` (`Material.SetVertexColors(id, true)`, the same key in `DefineAsset`, a
> checkbox in the Inspector; off by default) changes nothing for them. A model painted in its mesh
> gets its colours from a material a slot, or a map.
>
> The setting is for geometry the engine's own code colours. Then they multiply: the base colour
> (tint times map) times the vertex colour, blended across each triangle, and the alpha times the
> vertex alpha. They are linear, at 8 bits a channel. A `Cutout` clips by the vertex alpha too, in its
> shadow as on screen; an `Opaque` surface ignores it. Emission is not tinted. Reflections, probe
> captures and every bake see what the screen shows; with it off, a mesh's colours are no input to a
> bake.

> **Imported materials.** A model brings vertices and triangles, UVs, its rig, weights and clips,
> and **names**. Of its materials the import keeps the slots and their names (and a glTF's
> `extras.surface` and `extras.part_m`, *What each slot is*), nothing else: no colours, no factors,
> no textures, whether embedded or on disk. This leaves Unity, which makes materials from a model:
> here what a surface looks like is a material's job.
>
> A placed model's slot holds its material's name as the file gives it (`tw_black_metal`, no path),
> and wears the material of that name, as `Material.Set` would. Define it before or after placing:
> it is worn from then on. Placing a model adds nothing to the library. While no material has the
> name, the slot draws the engine's plain default, and the console warns once per model and name,
> when it is drawn:
>
> ```lua no-run
> Material.DefineAsset("tw_black_metal", { base_color = {0.04, 0.04, 0.04}, metallic = 1, roughness = 0.5 })
> Scene.Instantiate("assets/models/bar.blend")
> ```
>
> A material setter on such a slot (`Material.SetColor`), or an edit on the Inspector's
> Material card, defines the name, with the engine's defaults, for every slot that names it.
> Only looking at the card defines nothing.

### Decals: `receive_decals` and `decal`

Two recipe keys concern surface decals (#638, see `Decals.md`):

- **`receive_decals`** (default `true`) — whether surfaces drawn with this material
  take world decals: HDRP's *Receive Decals*. Set it `false` for characters and
  props that move through bullet holes. Transparent materials never receive.
- **`decal`** — what this material changes when a decal stamps it
  (`Decals.Spawn(…, { material = name })`): per-channel blend weights `albedo`,
  `normal`, `metallic`, `roughness` (default `1` each, clamped to `[0, 1]`), the
  `occlusion` it adds (default `1`, none) and `angle_fade` in degrees (default `60`).
  A stamped normal map is read at the material's `normal_scale`.
  An unknown key inside it is an error.

```lua
Material.DefineAsset("enemy_skin", { base_color = {0.8, 0.6, 0.5}, receive_decals = false })
Material.DefineAsset("wet", { roughness = 0.05, decal = { albedo = 0, normal = 0, metallic = 0 } })
```

Both are written to the scene file only when they differ from their defaults.

### Surface shaders

A material **names the shader it renders with** — Unity's Material → Shader. The
name is a surface module baked by `Shader.Bake` (see `Shader.md`): `"enemy_toon"`
resolves to the project's `assets/shaders/enemy_toon.wgsl` (where bakes land), else
the engine's `engine/shaders/<name>.wgsl`. No name (the default) is the standard forward
shader.

```lua no-run
Shader.Bake({ pass = "surface", name = "enemy_toon",
              blocks = { { id = "toon_ramp", params = { steps = 3 } } } })
Material.SetShader(enemy, "enemy_toon")   -- or `shader = "enemy_toon"` in a recipe
```

- Every entity sharing the material draws with the shader, opaque and transparent
  alike. Its shadow and SSAO depth match the standard shader's, except where a
  block cuts fragments (`dissolve`): those are cut from the shadow and the SSAO
  depth too (#648). A block that moves the UVs (`uv_scroll`) moves them there too,
  so a Cutout material clips its shadow and depth where its colour shows (#1499). A
  block that moves the vertices (`impostor`, `plant_sway`, `vertex_waves`) moves them there too, so the shadow
  and depth follow the moved surface (#1524).
- The module is compiled the first frame a material uses it. A name that is not
  there, a module that fails to compile, or a `postfx` module logs one warning and
  **renders with the standard shader** — a bad shader never crashes the game. A
  shader baked *after* the material names it is picked up on the next frame.
- **A light bake reads what the shader draws** (Unity's Meta pass): its colour bounces and its
  glow lights the static level, in the lightmaps and the light probes alike
  ([`Probe`](Probe.md), *A surface shader is baked as it draws*).
- **Re-baking** a shader in a running session rebuilds it: the bake → look →
  iterate loop needs no restart.
- `Debug.Snapshot`'s `material` block reports it as `shader` (`null` = standard),
  the runtime param values set on the material as `shader_params`, and its shader textures as
  `shader_textures`.

### Runtime shader params

Some surface block params are **runtime** (see `Shader.md`): instead of being baked
into the shader, they are read at draw time, so a script drives them every frame —
Unity's `material.SetFloat`. A hit flash that fades, a rim that glows with a
shield's charge:

```lua no-run
Shader.Bake({ pass = "surface", name = "enemy_hit",
              blocks = { { id = "toon_ramp" },
                         { id = "hit_flash", params = { color = {1, 0.2, 0.1} } } } })
Material.DefineAsset("grunt_mat", { shader = "enemy_hit" })   -- shared by every grunt

-- on hit: only this grunt flashes, the others sharing grunt_mat do not
Material.SetShaderParam(enemy, "hit_flash.amount", 1)
-- and let it fade out over a tenth of a second (a tween of this entity's override):
Tween.To(enemy, "Material.hit_flash.amount", 0, 0.1, { from = 1 })
-- or, once the flash is over, hand it back to the material:
Material.ClearShaderParam(enemy, "hit_flash.amount")

-- the shared value, for every grunt at once (a squad-wide shield glow):
Material.SetAssetShaderParam("grunt_mat", "fresnel_rim.strength", 2)
```

- **Names** are `"<block>.<param>"`, or `"<block>.<index>.<param>"` (the block's
  position in the recipe's `blocks`), which is required when the recipe uses that
  block more than once. Both forms set the same value.
- **Strict.** A param the shader bakes (`toon_ramp.steps`), a typo, or the wrong
  number of values is an error naming it and listing the runtime params the shader
  has. A single number fills every lane of a vector param (`color = 0.5`). The
  material must name a baked surface shader first.
- **Per entity, or per material** — Unity's `renderer.material` /
  `MaterialPropertyBlock` beside `sharedMaterial`. `SetShaderParam(id, …)` writes an
  **override** for that entity only: it wins over the material's value for that
  entity, and the material stays shared, so ten grunts on one `grunt_mat` flash one
  at a time. Overrides are **runtime-only**: never saved, gone when the entity is
  destroyed, when a scene loads, and on Stop. `SetAssetShaderParam(asset, …)` writes
  the **material's** value (`shader_params` on the asset), which saves with the scene
  and which every entity without an override draws with; play mode changes the play
  copy, so it never leaks into the edit scene either.
- **Tweening.** `Tween.To(id, "Material.<name>", …)` eases entity `id`'s
  override over time (#661) — a hit flash fading, a dissolve on death — through the
  same check as `SetShaderParam`; see [`Tween.md`](Tween.md). The shared material
  value is not tweenable.
- **Batching.** Entities without overrides keep drawing together as one instanced
  draw. Each entity with an override is a draw of its own (twenty enemies on one
  material with five flashing: six forward draws instead of one), so clear an
  override once its effect is over.
- **Cheap.** A change is a small buffer write the next frame draws with. Nothing is
  re-baked or recompiled.
- A param you never set draws with its baked default (the recipe's value, else the
  block's). The inspector's Material card lists the runtime params under *Shader*.

### Shader textures

A surface shader's blocks may sample an **extra texture** the material names — a
noise for `dissolve`, a grime map for `detail_overlay` (see `Shader.md`, *Extra
textures*): Unity's `material.SetTexture("_Mask", …)`.

```lua with=enemy
Material.SetShaderTexture(enemy, "mask", "assets/textures/noise.png")
-- or in a recipe:
Material.DefineAsset("enemy_die", { shader = "enemy_die",
                                    shader_textures = { mask = "noise.png" } })
```

- **Slots.** v1 has one, `mask`. An unknown slot (`"detail"`) is an error naming
  it, from `SetShaderTexture` and `DefineAsset` alike (a bad recipe defines
  nothing).
- **Never a crash.** A slot left unset, or a file that is missing, samples **1×1
  white**. The path is not checked when set, so a texture made later binds when it
  appears; an `rt:<name>` render texture works like any other map.
- **Per material**, saved with the scene as `shader_textures`; `Material.GetAsset`
  returns it. The inspector's Material card shows one path field per slot once
  the material names a shader.
