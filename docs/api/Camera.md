## `Camera`

| Function | Signature | Returns |
|---|---|---|
| `Camera.GetPosition` | `()` | `x, y, z` |
| `Camera.SetPosition` | `(x, y, z)` | — |
| `Camera.GetForward` | `()` | `x, y, z` (unit look direction) |
| `Camera.GetRight` | `()` | `x, y, z` (unit right vector) |
| `Camera.GetYaw` / `SetYaw` | `()` / `(yaw)` | degrees |
| `Camera.GetPitch` / `SetPitch` | `()` / `(pitch)` | degrees (clamped ±89) |
| `Camera.GetRoll` / `SetRoll` | `()` / `(roll)` | degrees, about the view's forward, in `Transform.SetRotation`'s sign (`SetRoll(r)` on an upright camera is the rotation `Transform.SetRotation(pitch, -90 - yaw, r)` gives); reads back in `-180..180`. Works on the free view camera too |
| `Camera.GetFov` / `SetFov` | `()` / `(fov)` | the **vertical** field of view, in degrees (clamped 1–179); the main camera entity's field of view when there is one (same as `SetFieldOfView` on it), else the free view camera's |
| `Camera.VerticalToHorizontalFov` / `HorizontalToVerticalFov` | `(degrees, aspect)` | degrees: the same view's angle along the other axis at `aspect` (width / height), Unity's `VerticalToHorizontalFieldOfView` / `HorizontalToVerticalFieldOfView`. A 90° horizontal view at 16:9 is about 58.7° vertical. As in Unity, neither checks its input (an aspect of 0 or a NaN passes through); `SetFieldOfView` holds the result to 1–179 |
| `Camera.WorldToScreen` | `(x, y, z [, canvas])` | `sx, sy, depth, onScreen` — see below |
| `Camera.ScreenToWorldRay` | `(x, y)` | `ox, oy, oz, dx, dy, dz` — the ray's origin (on the near plane) and unit direction |
| `Camera.MouseRay` | `()` | `ScreenToWorldRay`'s six values for the ray under the cursor — see below |
| `Camera.ResetHistory` | `([id])` | — the next frame of camera `id`'s view (the main camera when omitted or `nil`) starts every history over; see *Teleports* |
| `Camera.SetViewMode` | `(id, name)` | — **dev builds only**: camera `id` (the main view when `nil`) draws the debug view mode `name` from the next frame; see *Debug view modes*. An unknown name is an error listing the names, and so is an entity with no camera |
| `Camera.GetViewMode` | `([id])` | **dev builds only**: the view mode's name camera `id` draws (the main view when omitted or `nil`), `"Shaded"` unless set |
| `Camera.ViewModes` | `()` | **dev builds only**: every view mode's name, sorted |

**Which pose these move (#1619).** Following Unity, where `Camera.main` is a
GameObject: when the scene has a **main camera** — the active screen camera entity
with the lowest render order, the one the player and the editor's Game view show —
the main view *is* that entity's Transform. `SetPosition` / `SetYaw` / `SetPitch` /
`SetRoll` write its **world** position and rotation (rotation rebuilt from yaw, pitch and
roll; each setter keeps the other angles, and `SetPosition` and `SetFov` never touch the roll), and every getter,
`WorldToScreen`, `ScreenToWorldRay` and `MouseRay` read it, so moving the entity with
`Transform.*` moves them too. `GetFov` / `SetFov` read and write that entity's
field of view (Unity's `Camera.main.fieldOfView`), and the projections use its
whole lens. The window, the Game view, headless screenshots, world-space UI
(`UI.GetRect`, `UI.Raycast`, `UI.Click`), the audio listener and `Debug.Snapshot`
all see this one view, in the same frame it moves, its roll included: a camera entity rolled
by its Transform (a banked chase cam) rolls the picture. Yaw reads back in `-180..180`.
With **no** camera entity, these drive the free view camera instead.

**In edit mode this moves the authored camera.** Outside Play, `Camera.Set*` (fov
included) changes the main camera entity itself, and that change is **saved with
the scene**, as moving `Camera.main` in a Unity editor script would be. During Play,
Stop restores the authored pose as usual. To frame a debug shot without touching
the scene, enter Play first or move a camera you then delete.

**Teleports: `ResetHistory` (#2003).** A view remembers its last frame: motion
vectors, TAA's history, SSIL, volumetric fog and the automatic exposure all read it.
The engine starts them over by itself on a scene load, Play or Stop, a camera switch
and a resize, but it never guesses a teleport from distance (Unity doesn't either:
a fast camera in a real game is no cut). So after jumping the camera (a respawn, a
level transition, a cutscene cut, a review shot from a new spot) call
`Camera.ResetHistory()`, URP's `resetHistory` (HDRP's `HDCamera.Reset`): the next
frame that camera's view draws is a new view's first, with no ghost of the old one
and the exposure snapped, and the camera entity and its children are drawn at this
tick's pose, not blended from the old spot (as `Transform.Teleport` would). Pass a
camera entity's id to cut a render-texture camera's view. The screen's view keys on
its base camera, so cutting an overlay camera of the stack starts no view over: it
only draws that camera and its children (a viewmodel gun) unblended for the tick. A
dead id or an entity with no camera is a no-op. It works in edit
mode, in Play and in the harness; for a converged TAA image of the new view in a shot,
add `settle` (`Harness.Screenshot(path, { settle = 32 })`, `docs/testing.md`).

**World ↔ screen (#429).** Screen points are **UI screen pixels** — bottom-left
origin, y-up, the frame of `UI.GetRect(id).screen` and the UI pointer (Unity's
screen space). `Input.GetMousePosition` alone is top-left, y-down: pick with
`MouseRay` rather than passing it to `ScreenToWorldRay`, which would mirror the
aim top to bottom. The screen is the
sim's (`UI.GetScreenSize`, a sim input: [`Video.md`](Video.md), *Determinism*), so the
answer is the same headless as in a window of that size.

- `WorldToScreen` projects a world point. Pass a canvas id to get that canvas's
  **reference units** instead of pixels (pixels ÷ its scale factor). `depth` is the
  distance in front of the camera along its view — `≤ 0` means **behind** it, where
  the point projects mirrored through the centre; `onScreen` is `true` only in front
  and inside the screen.
- `ScreenToWorldRay` is the ray through a screen pixel — feed it to
  `Physics.Raycast` to pick what is under a screen point, or use
  `UI.GetScreenSize()`'s centre for a crosshair.
- `MouseRay` is the ray under the cursor, the one a mouse pick wants (Unity's
  `ScreenPointToRay(Input.mousePosition)`): the pointer's position flipped into the
  screen's frame, or the screen centre while the cursor is locked, as the UI's
  pointer reads it. A game aimed with the cursor also frees and shows it
  (`Input.SetCursorLocked(false)`, `Input.SetCursorVisible(true)`), since Play
  starts it locked and hidden.

```lua no-run
local x, y, depth, onScreen = Camera.WorldToScreen(ex, ey + 2, ez, hud)
if onScreen then RectTransform.SetAnchoredPosition(label, x, y) end

-- A click picks what is under the cursor.
if Input.GetKeyDown("MOUSE0") then
    local hit, picked = Physics.Raycast(Camera.MouseRay())
end
```

For markers that follow an entity every tick, prefer a world anchor
(`RectTransform.SetWorldAnchor`) — the layout does this for you, with edge clamping.

### Debug view modes

Unity's scene-view *Draw Mode* and Unreal's *View Modes*: a camera draws one thing at a
time instead of its lit colour, so a screenshot answers "is it the material or the light?"
on its own. A mode is set **per camera**: `Camera.SetViewMode(id, name)` for a camera entity
(a render-texture camera too), `nil` for the main view, and `Editor.SetSceneViewMode(name)`
for the editor's Scene view (the free view camera, which is also the view a scene with no
camera entity shows). Then take the frame as any other: a harness screenshot
(`Harness.Screenshot`), the Game or Scene view. A `play` scenario calls it like any script, so it can
shoot the same view of a scene before and after a change and diff the two.

- **Dev builds only**, like [`Debug`](Debug.md): a shipped player has none of these
  functions and always draws `"Shaded"`.
- **The mode is a one-call debug setting, never saved: set it again after a load.** The
  Scene view's survives Play, Stop and every load. A camera entity's is kept by entity id:
  Stop after a plain Play keeps an edit camera's and drops one a Play spawned; a `"Single"`
  load, in edit mode or in Play, drops every camera entity's, `DontDestroyOnLoad` survivors
  included; an `"Additive"` load drops none. Stop after a `"Single"` load in Play brings the
  edit cameras back `"Shaded"`, or with the mode of a Play camera that had taken the id.
- **A camera stack draws in its base camera's mode**, its overlays included. In `"Wireframe"` and
  `"ShadedWireframe"` every camera of the stack gets its lines: an overlay's solids cover the base's
  lines where they draw, as they cover its image, and an overlay that draws nothing leaves them.
- **Post-processing is off** in every mode but `"Shaded"`: exposure, grading and
  tonemapping, bloom, TAA, motion blur, depth of field, SSR, SSIL and the volumetric fog, so
  a buffer reads as its value. SSIL's bounce reads the frame's own colour, which a debug
  view replaces, so it is off in the lighting modes too. SSAO stays: it is part of
  `"AmbientOcclusion"` and the indirect light. Fog is not applied, except in `"ShadedWireframe"`,
  which is the `"Shaded"` image (fog included) under its lines.
- Reflection probe captures and bakes always draw `"Shaded"`, whatever any camera's mode.
- **Data channels read as their value**: a pixel of `"Normals"`, `"Metallic"`,
  `"Roughness"`, `"AmbientOcclusion"`, `"IndirectSource"`, `"LightCount"`, `"LightmapDensity"`, `"LodLevel"`,
  `"MipLevel"`, `"Overdraw"` and `"ShadowCascades"` is the value times 255 in the
  PNG, not a colour the sRGB curve moved. Colour channels (`"Albedo"`, `"Emissive"`, the
  lighting modes) are linear colour, shown as the screen shows any colour.
- Only the scene's surfaces change: the sky draws as it does in `"Shaded"` (ungraded), except in `"Wireframe"` and `"Overdraw"`, where it is black.
  A transparent surface lays its value down as its blend mode lays its lit colour, without
  fog: an `Alpha` surface's value blends over what is behind it at its opacity (a
  refractive or absorbing one still bends and tints what shows through). Preserve specular
  does too in the material-channel modes; in the lighting modes it blends as its lit colour
  does in `"Shaded"`, its diffuse at its opacity and its highlights and reflections at full
  strength. `Additive` adds it at its opacity, `Premultiply` adds it over what is behind
  dimmed by its opacity (its colour is taken as premultiplied), and `Multiply` tints what
  is behind by it.
- Authored surface-shader blocks (`Shader.*`) splice into the lit colour, so a debug view
  shows the engine's material channels under them, not the block's look; `"ShadedWireframe"`
  is the exception, being the `"Shaded"` image under its lines.
- An **unlit** material shows its colour as albedo and emissive, normal as the
  geometric one, roughness 1, no light, and `IndirectSource`'s *none*.

| Mode | Shows |
|---|---|
| `"Albedo"` | the base colour after its map, detail map and decals, unshaded |
| `"AmbientOcclusion"` | the occlusion indirect light gets: the material's AO map times SSAO |
| `"DirectOnly"` | the direct lights alone (sun and local lights, after shadows) on a white, non-metal surface with the material's normal and roughness |
| `"Emissive"` | the emitted colour, after its map |
| `"IndirectOnly"` | the indirect light alone on that white surface: lightmap, light probes or proxy volume, flat ambient, and reflections. What a bake produced, alone: the best check of a bake |
| `"IndirectSource"` | a flat tint per source of indirect diffuse, shaded by facing: lightmap green (51, 204, 51), light probe blue (51, 102, 255), proxy volume magenta (230, 77, 230), flat ambient orange (255, 102, 26), surface cache yellow (255, 230, 51), unlit dark grey (26, 26, 26), sRGB at full facing. A static mesh that fell back to probes, or a dynamic one outside the probe field, shows at a glance |
| `"LightCount"` | the number of local lights the pixel's cluster lists, as a heat ramp from 0 to the cluster's cap of 32 (`render::clusters::MAX_CLUSTER_LIGHTS`), read as `"IndirectSource"` reads its tints: the ramp's value times 255 in the PNG. The stops are 0 dark grey (26, 26, 26), 8 blue (0, 0, 255), 16 green (0, 255, 0), 24 yellow (255, 255, 0) and 32 red (255, 0, 0), with a straight blend between them; a cluster at its cap may have dropped lights. It counts the lights listed, not those that reach the pixel, and directional lights are not in it. An unlit surface runs no light loop and shows 0 |
| `"LightingOnly"` | `"DirectOnly"` plus `"IndirectOnly"` |
| `"LightmapDensity"` | each static, lightmapped mesh drawn as a checker over its lightmap UVs at the texel size the next bake would give it: its `texelsPerUnit` times its `scale_in_lightmap`, after the packer's clamp to the page, so a density reads before a bake is spent and needs none. One texel a cell, alternating between full and 60% brightness, not antialiased. Green (70, 200, 70) is a normal size, blue (70, 110, 240) a size the bake raises to its minimum of 4 texels, red (230, 70, 70) one the packer held at the page's cap, texels lost to the clamp. A mesh no bake would light is flat grey (128, 128, 128): one not static, one with `scale_in_lightmap` 0, `receive_gi` on light probes, UVs enclosing no area, skinned, or unlit. The checker is shaded by facing as `"IndirectSource"` is. Densities are sized only while a camera draws this mode, so an edit to `texelsPerUnit` in `"Shaded"` costs nothing. |
| `"LodLevel"` | each mesh tinted by the LOD level its camera drew, its [`LODGroup`](LODGroup.md)'s or, in no group, its own generated one ([`Mesh`](Mesh.md#level-of-detail)), a flat tint shaded by facing as `"IndirectSource"` is: level 0 white (240, 240, 240), 1 green (70, 200, 70), 2 blue (70, 110, 240), 3 yellow (230, 210, 60), 4 and past red (230, 70, 70), a mesh with neither grey (128, 128, 128), sRGB at full facing. A renderer listed in two levels takes the one shown. The picture is the camera's own: two cameras at different distances each show their level |
| `"Metallic"` | metallic, 0 black to 1 white |
| `"MipLevel"` | the mip level the base colour map is read at, as the sampler picks it: the level follows the shorter axis of the texel-to-pixel footprint, held to the longer over 16 taps (the anisotropy clamp of `Trilinear`, the default filter), and held to the map's last resident mip, so a one-level map reads level 0 however far it is. There is no TAA bias: a debug view turns TAA off. A `Bilinear` or `Point` map is shown as if `Trilinear`, since the shader cannot see its filter. Triplanar shows its heaviest projection's level. The level is counted on the mips resident now, the ones the shader is bound to. The colours, with a straight blend between stops: below 0 magenta (255, 0, 255), the map stretched over its surface, too small for it; 0 dark grey (26, 26, 26), a texel to a pixel; 2 blue (0, 0, 255); 4 green (0, 255, 0); 6 yellow (255, 255, 0); 8 and above red (255, 0, 0). A level within 0.01 of 0 counts as 0. No base colour map is mid grey (128, 128, 128). An unlit surface shows its level too. Flat, not shaded by facing |
| `"Normals"` | the shading normal in world space, after its normal map, as `n * 0.5 + 0.5` (+X red, +Y green, +Z blue) |
| `"Overdraw"` | a heat map of the layers each pixel paid for: black for none, then the `"LightCount"` ramp's stops at 1 layer (13, 13, 140), 2 blue (0, 0, 255), 4 green (0, 255, 0), 6 yellow (255, 255, 0) and 8 and above red (255, 0, 0), the ramp's value times 255 in the PNG. Every fragment the camera's forward pass shades adds one layer: opaque and cutout surfaces count as that pass tests them (after the depth prepass where the camera has one, so only the nearest layer counts; in draw order against the depth so far where it has none), a cutout's discarded pixels not at all; transparent surfaces, sprite particles, mesh particles and ribbons count wherever they are not behind an opaque surface, each one a layer whatever its opacity. A surface with an authored shader is counted with its own vertex stage, moved UVs and cuts, so moved vertices and dissolved fragments count where they are drawn; its counting pipelines are built the first time a camera draws the mode (a hitch, never warmed), and a shader baked before the mode existed is counted as the standard one (so on a camera with a depth prepass, where that shader moves its vertices, its layer can be missed). Two limits stay: on a camera with a depth prepass, unlit surfaces and [`GrassRenderer`](GrassRenderer.md) clumps, which that prepass leaves out, are tested against the finished depth, so overlapping ones read 1 where the forward pass may shade several (read a grass's cost where `Debug.Stats().primed_passes` is 0: there each layer counts); and a debug view turns SSIL off, so a camera whose prepass only SSIL asks for is counted without one. The ramp replaces the whole frame: the sky and world-space UI do not show. The count is a pass of its own, only while a camera draws the mode: `"Shaded"` pays nothing |
| `"Roughness"` | perceptual roughness, 0 black to 1 white |
| `"Shaded"` | the lit, post-processed frame: the default |
| `"ShadedWireframe"` | the `"Shaded"` image without post-processing, with the triangles' edges drawn over it as `"Wireframe"` draws them, in hot pink (255, 89, 218 as sRGB), which reads on a light surface and a dark one |
| `"ShadowCascades"` | the sun's shadow cascade the pixel falls in, a flat tint per cascade, shaded by facing as `"IndirectSource"` is: cascade 0 red (230, 70, 70), 1 green (70, 200, 70), 2 blue (70, 110, 240), 3 yellow (230, 210, 60), none dark grey (26, 26, 26), sRGB at full facing. In a blend band (the last tenth before a split) the shadow mixes both cascades, more of the farther one towards the split; the tint shows the nearer. None is drawn past the shadow distance, or with no sun. A surface with Receive Shadows off, or unlit, shows its cascade too: the split is a property of the place |
| `"SurfaceCache"` | the light each patch of the surface cache keeps (`Graphics.md`, *Surface cache global illumination*), as a white surface under it would send it back, every other cell a fifth darker so the patches show, larger in each farther ring; dark grey (26, 26, 26 as sRGB at full facing) on a surface no patch is held for, and everywhere while the effect is off. The effect also runs under `"IndirectOnly"`, `"IndirectSource"` and `"LightingOnly"`, and under no other mode |
| `"Wireframe"` | the triangles' edges, white (243, 243, 243 as sRGB) lines on black, with no sky. A pixel is on a line where its triangle differs from a neighbour's, so a line is **one pixel wide** at any distance and on a grazing face, and a triangle another hides has none (the lines are depth-tested against the camera's own solids). It draws the mesh the camera drew: a skinned mesh in its pose, every instance, the LOD level shown (a broken LOD or a missing face shows at a glance), a cutout material's whole triangles, and transparent meshes as opaque ones. A face the camera culls (the back of a one-sided surface, or a mirrored mesh's, as `"Shaded"` shows it) draws no line and hides none. A surface shader's vertex blocks (`Shader.*`) are not run, so a waving mesh lines its unmoved shape; the GPU's occlusion cull does not run, so what the cull hid is drawn only if depth shows it. A dense mesh far away fills every pixel with lines. Needs the GPU's `primitive-index` feature (lavapipe and every desktop Vulkan adapter have it); without it the view draws no lines and a warning says so once |

```lua no-run
-- in a `play` scenario
Camera.SetViewMode(nil, "IndirectSource")
Harness.Screenshot("out/indirect_source.png")
Camera.SetViewMode(nil, "Shaded")
```

### Camera entities: projection and render textures (#430)

The functions above drive the **main view**. These take an entity id and tune that
entity's `CameraComponent` — the same fields as the inspector's Camera card. Getters
return `nil` without a camera; setters are then no-ops.

| Function | Signature | Returns |
|---|---|---|
| `Camera.GetProjection` / `SetProjection` | `(id)` / `(id, name [, size])` | `name, size` — `"Perspective"` (size `nil`) or `"Orthographic"`, in any case; an unknown name changes nothing (no error). `size` is half the view's height in world units (Unity's `orthographicSize`, at least 0.01; omitted keeps the current one, else 5) |
| `Camera.GetFieldOfView` / `SetFieldOfView` | `(id)` / `(id, degrees)` | the **vertical** field of view (Unity's `fieldOfView`), clamped 1–179 (NaN takes 1); a loaded value out of range reads back held. Always vertical, whatever the camera's FOV axis |
| `Camera.GetFovAxis` / `SetFovAxis` | `(id)` / `(id, name)` | `"Vertical"` (default) or `"Horizontal"`, in any case: the axis the inspector's Camera card shows and edits the field of view along (Unity's *FOV Axis*, #2038). Display only: it never changes the stored vertical value or what the camera draws. An unknown name is an error |
| `Camera.GetClipPlanes` / `SetClipPlanes` | `(id)` / `(id, near, far)` | `near, far` (Unity's `nearClipPlane` / `farClipPlane`): `near` is at least 0.01, `far` at least 0.01 beyond it; a NaN or infinite plane takes that bound. A loaded value reads back held the same way (and `near` at most 1e18, `far` at most `f32::MAX / near`). Depth runs reversed, as Unity runs it on modern graphics APIs, so a large `far` costs no precision up close: at `near` 0.1 and `far` 50 km, two surfaces a centimetre apart 20 km away still draw in order, without z-fighting |
| `Camera.GetRenderOrder` / `SetRenderOrder` | `(id)` / `(id, order)` | the stacking order (Unity's `depth`, default 0): screen cameras draw from lowest to highest, so a higher one composites on top |
| `Camera.GetClearFlags` / `SetClearFlags` | `(id)` / `(id, name)` | `"Skybox"` (default), `"SolidColor"` or `"DepthOnly"` — what the camera clears before it draws (Unity's `clearFlags`); any case, and Unity's `"Color"` / `"Depth"` too. An unknown name is an error |
| `Camera.GetBackgroundColor` / `SetBackgroundColor` | `(id)` / `(id, r, g, b)` | `r, g, b`, **linear** (Unity's `backgroundColor`; default `0.06, 0.06, 0.08`, the backdrop grey a first `DepthOnly` camera clears to). It shows **only under `SolidColor`**: `Skybox` always draws the sky over what nothing covers, and a first `DepthOnly` camera clears to the backdrop grey. Each channel floors at 0 and may exceed 1 (HDR); a NaN or infinite channel makes the colour 0, as `Light.SetColor` does. Alpha is always 1 |
| `Camera.GetCullingMask` / `SetCullingMask` | `(id)` / `(id, mask)` | the layers it draws, one bit per layer (Unity's `cullingMask`; default all). Any integer is kept to its low 32 bits, so `-1` (`~0`) is everything |
| `Camera.GetUseOcclusionCulling` / `SetUseOcclusionCulling` | `(id)` / `(id, bool)` | whether it skips the static meshes the scene's baked occlusion (Generate Lighting, #1714) says its cell cannot see (Unity's `useOcclusionCulling`; **default `true`**). A scene with no bake culls nothing by it, nor does an orthographic camera or one whose near plane is past 1 m; see `Lighting.md`, *Occlusion culling*. It also gates GPU occlusion culling (#1963), which needs no bake and culls in any projection: the opaque meshes this camera's own depth hides (`Lighting.md`, *GPU occlusion culling*) |
| `Camera.GetTargetTexture` / `SetTargetTexture` | `(id)` / `(id, name [, width, height])` | `name, width, height`, or `nil` for a screen camera; `nil` / `""` clears the target. Sides clamp to 1..4096; omitted ones keep the current size, else 256 |
| `Camera.GetTargetPostFx` / `SetTargetPostFx` | `(id)` / `(id, bool)` | full post-FX chain (default) or tonemap only; `nil` / no-op without a target |
| `Camera.GetTargetUpdateEvery` / `SetTargetUpdateEvery` | `(id)` / `(id, n)` | redraw every `n`th frame (≥ 1, default 1); `nil` / no-op without a target |

**Render textures** (Unity's `Camera.targetTexture` + `RawImage`). A camera with a
target leaves the screen stack and draws into a texture named `name`, from **its own
entity's transform**; anything that takes a texture path shows it as `"rt:<name>"` —
a UI `Image` (`Image.SetTexture(id, "rt:minimap")`) or a material map
(`Material.SetEmissiveMap(screen, "rt:securityCam")`) for an in-world monitor.

- **Frame order.** Texture cameras draw before the screen, in `render_order`, so the
  screen shows this frame's picture. A camera that sees a monitor showing its own
  texture sees *last* frame's picture there (no feedback hazard).
- **Shadows** come from the screen camera's cascades: near the player — where a
  minimap, scope or preview looks — they match the screen; beyond them the texture
  is unshadowed. Screen-space UI is not drawn into a texture.
- **Cost.** A texture camera draws only when an active Image or material references
  its texture, and only every `update_every` frames (the texture holds its picture
  in between). Its draws count in `Debug.Stats()` like any camera's, plus
  `render_texture_draws`.
- **Edit mode** (the Scene view) draws no texture cameras; play mode, the Game view
  and headless screenshots do.
- The texture is display-referred (8-bit sRGB, like a screen): post-FX is where HDR
  is resolved, so `SetTargetPostFx(id, false)` still tonemaps.
- **Post-FX settings are the camera's own** (#1434): a texture camera grades, blooms
  and anti-aliases with its entity's `PostProcessing` and FXAA, not the screen's,
  and with no volume of its own it is neutral. The screen uses its base camera's
  (`Graphics.md`, *Post-FX is per view*); stacked overlay cameras add none.
- A camera rendering from its own transform applies to **stacked screen cameras**
  too: every camera after the base one (the lowest `render_order`, whose pose the
  view camera supplies) renders from its own entity — parent a viewmodel camera to
  the player's head and it follows.

**A viewmodel stack** (Unity's camera stacking): the world camera keeps
`render_order` 0 and `"Skybox"`; the gun's camera draws after it with
`"DepthOnly"`, which keeps the world's colour and clears only depth, so the gun
never clips into a wall. Give the gun's layer to the viewmodel camera alone
(`Layers`, culling masks), and the viewmodel its own narrow lens. As in URP, a
stacked `"DepthOnly"` camera is an overlay: it runs no SSAO of its own and bins no
decals, so what it draws gets neither (`Graphics.md`, *SSAO*).

```lua with=viewmodelCam:Camera
Camera.SetRenderOrder(viewmodelCam, 1)
Camera.SetClearFlags(viewmodelCam, "DepthOnly")
Camera.SetFieldOfView(viewmodelCam, 55)
Camera.SetClipPlanes(viewmodelCam, 0.01, 100)
```

```lua with=minimapCam:Camera,minimapImage
-- A top-down minimap in the HUD's corner.
Transform.SetRotation(minimapCam, -90, 0, 0) -- looking straight down
Camera.SetProjection(minimapCam, "Orthographic", 40)
Camera.SetTargetTexture(minimapCam, "minimap", 256, 256)
Camera.SetTargetPostFx(minimapCam, false)
Image.SetTexture(minimapImage, "rt:minimap")
```
