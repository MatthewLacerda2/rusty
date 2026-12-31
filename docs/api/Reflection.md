## `Reflection`

Place **reflection probes** — the *specular* sibling of light probes. Each probe is a
capture position, a **volume** for parallax correction and blending (a box, which may
be turned, or a sphere: HDRP's two shapes), Unity's Reflection Probe settings, and a
path to its baked **cubemap** (a KTX2 file). A probe is **Baked** (the default) or
**Realtime**, Unity's two types: a realtime probe captures its cube while the game runs
([*Realtime probes*](#realtime-probes)).

Each loaded scene keeps its own reflection probes and cubes; these functions read and
write the **active** scene's, and the probes of every loaded scene are candidates for
an object and for the cubes kept on the GPU
([`Lighting`](Lighting.md#probes-per-loaded-scene)).

Positions and boxes are read and written in World space: after a
[floating-origin](Scene.md#the-floating-origin) shift, `Reflection.Get(i).position`
reads where the probe now stands, and `Add`, `Move`, `SetBox` and `Set` take World
positions; the scene file keeps them where they were authored.

**The volume (#1995).** A box probe's box is `boxMin`..`boxMax` turned by its
`rotation` about its `position` (HDRP's oriented box; there is no scale, the corners
carry the size); a sphere probe's is the sphere of `radius` about its `position`.
The volume is both what the reflection is projected against and where the probe
applies (its influence is the volume grown by `blendDistance`).

**Blending (Unity's *Blend Probes*).** Probes are picked **per object**, at the centre
of its world bounds. A probe's *influence* there is 1 inside its volume and falls
linearly to 0 at `blendDistance` past it. Of the probes that reach the object, ranked
by `importance`, then influence, then the nearer capture point, then the lower index,
the top two share its reflection: equal importance splits it by influence (so walking
through a doorway fades from one room's probe to the next), a lower-importance second
fills only what the first leaves (a small important box is drawn over the room around
it), and the sky takes whatever the probes don't cover. Every fragment of the object
projects against each probe's volume when that probe's `boxProjection` is on (the
standard Lagarde technique, so the reflection tracks the room as the camera moves),
a fragment outside the volume too: its ray's distance to where it leaves each slab of
the box (or the sphere) is taken as a magnitude, so the reflection is continuous
across every face, and a large object reaching past one of its two probes, a floor
under a row of turned boxes in a round room, shows no straight step where a box ends.
That projection is bounded: past the probe's influence volume (its volume grown by
`blendDistance`) it fades smoothly back to infinite projection over the volume's own
size (a box's half-diagonal, a sphere's radius), so the far end of a large floor keeps
a reflection that follows its direction instead of one blurry patch of the cube.
Only a probe with `boxProjection` off reflects the cubemap as if infinitely far away. An object no baked probe reaches reflects the global skybox, or
the scene's **fallback probe** when it names one (below).

**Normalised by the baked light (#1697).** A probe's cube shows its room as lit at the
capture point, so on its own a glossy floor in a dark corner would reflect the bright
room at full strength. Each bake therefore also stores the **irradiance** at the probe,
measured as a light probe there measures it: its capture's L2 SH, with the scene's
ambient (not the drawn sky) where the view escapes, which is what the lightmap's
escaping rays see too. The direct light of `Baked` lamps is not in it (the capture
sees what they light, never the lamps), so where a probe sits beside a lamp does not
change the room's reflections. Each pixel scales a probe's reflection by *luminance
of its own baked diffuse* ÷ *luminance of the probe's stored irradiance along its
normal*, held to **0–1** (UE's lightmap mixing, Frostbite's probe normalisation): it
removes leaks and never brightens, so a floor lit brighter than the light the probe
saw keeps its reflection whole. The stored side is floored at a quarter of the
probe's mean, so an L2 SH ringing below zero on the far side of one bright lamp
never saturates the scale, and both sides add a small bias, so a pixel and a probe
that both hold no light scale by 1. The pixel's baked diffuse is its lightmap on a
lightmapped surface and its light-probe SH on a dynamic object. Where there is neither
(no bake), or the probe was baked without the irradiance, the scale is 1; the sky is
never scaled. A bake capture never normalises, so what one probe's capture sees does
not depend on another probe's stored irradiance. Pointing a probe at another cube
(`SetCubemap`, `Set{ cubemap }`) drops its stored irradiance until it is baked again.
With no ambient at all, an upward floor under an open sky still darkens its sky
reflection, since only the surfaces' sheen of the sky is stored and the lightmap holds
none of it.
Light from `Mixed` and `Realtime` lights is in neither side: it shades live.

**Specular occlusion.** The whole environment reflection (probes, sky and SSR's hit)
is weighted by Frostbite's specular occlusion from the ambient occlusion, roughness and
view angle, as HDRP's `GetSpecularOcclusionFromAmbientOcclusion` has it. The occlusion
is SSAO's times the decals'; with SSAO off and no decal it is 1, and the baked
normalisation above is what darkens a corner.

**The fallback probe** (Unity's default reflection probe, `SetFallback`): one baked
probe a scene names takes the share the sky took: everything an object's probes leave,
all of it for an object outside every box. It stays resident wherever the camera is
(it is taken first, whatever the budget, and so is the nearest probe after it, so a
large fallback never evicts the camera's own room's probe) and is always slot 0 of
the resident probes. It is **never box-projected**, whatever its `boxProjection` says,
as Unity's default reflection probe isn't: it reflects as if infinitely far away,
since what reads it lies outside the room it captured. With several scenes loaded, only the **active**
scene's fallback is one, as Unity's active scene's environment reflection wins; another
scene's fallback is an ordinary probe until its scene is made active.
With none named, or the named one not baked, that share is the sky's. Naming a probe
makes it manual, and it stays manual through any edit (`Set{ manual = false }`, the
Inspector's *Manual*), so Generate Lighting keeps it; removing it, `Clear`, or loading a
scene that names none leaves the scene without one. A file naming two keeps the first.

**Settings per probe** (`Reflection.Set` / `Reflection.Get`, the scene Inspector's
*Reflection Probes* section, and the saved scene all carry every one):

| Field | Default | Meaning |
|---|---|---|
| `position` | — | `{ x, y, z }` capture point |
| `boxMin`, `boxMax` | — | `{ x, y, z }` box corners (normalized so min ≤ max), before `rotation` turns the box about `position` |
| `rotation` | `{ 0, 0, 0 }` | `{ x, y, z }` Euler degrees, as `Transform`'s: the box's orientation about `position`; a `Set` of the angles `Get` returned leaves it as it was |
| `shape` | `"Box"` | `"Box"` or `"Sphere"` (any other name is an error) |
| `radius` | `5` | the sphere's radius in metres (at least 0.01; read only by a sphere) |
| `cubemap` | `""` | the baked KTX2 file (empty until baked) |
| `boxProjection` | `true` | parallax-correct against the volume |
| `blendDistance` | `1` | metres past the volume the probe still reaches, fading out (0 = hard edge) |
| `importance` | `1` | a higher one is drawn over a lower one where they overlap |
| `resolution` | `nil` | face size, a power of two in 16–2048 (others round to the nearest); `nil` bakes at the scene default, and `Set` takes `0` to go back to it |
| `nearClip`, `farClip` | `0.05`, `1000` | the capture cameras' clip planes (far is kept past twice the near) |
| `shadows` | `true` | the capture renders shadows |
| `intensity` | `1` | brightness of the reflection, `0`–`8` |
| `fallback` | `false` | read-only in `Get`: this is the scene's fallback probe (set it with `SetFallback`) |
| `normalised` | `false` | read-only in `Get`: the bake stored this probe's irradiance, so its reflection is normalised by the baked light (re-bake a probe baked before it) |
| `mode` | `"Baked"` | `"Baked"` or `"Realtime"` (Unity's *Type*; case-insensitive, any other name is an error listing them): a realtime probe captures its own cube while the game runs (*Realtime probes*, below) and is always manual |
| `refreshMode` | `"EveryFrame"` | `"OnAwake"`, `"EveryFrame"` or `"ViaScripting"` (case-insensitive, any other name is an error listing them): when a realtime probe renders; a baked probe keeps it unread |
| `timeSlicing` | `"AllFacesAtOnce"` | `"AllFacesAtOnce"`, `"IndividualFaces"` or `"NoTimeSlicing"` (Unity's *Time Slicing*; case-insensitive, any other name is an error listing them): how a realtime probe's update spreads over frames |
| `fadeTime` | `0.5` | seconds a realtime probe's finished update takes to fade in, `0`–`10`; `0` swaps at once |
| `manual` | `true` from `Add`, `false` when placed | a bake's auto-placement keeps a manual probe as it is and re-places the others (`Lighting.md`, *Manual vs. placed*, #1737). It leaves a room to a manual probe only when that probe covers at least half of the room's box and is drawn with box projection. In a room covered by one with `boxProjection` off, or by the fallback, the bake still places its own probe, at importance `1`: give yours a higher `importance`, or the two share the room's reflection. A hand edit (`Move`, `SetBox`, `Set`, an Inspector field) makes a probe manual, so a tuned box survives the next bake, `local p = Reflection.Get(i); …; Reflection.Set(i, p)` included; `Set{ manual = false }` un-marks a probe that is manual already (on a placed one it is ignored, since a round trip carries the `false` it read), and unticking *Manual* in the Inspector does too |

**Scene defaults** live in the lighting settings (`Lighting.GetSettings()` /
`SetSettings{ reflectionResolution, reflectionBudgetMB, reflectionMaxProbes }`): the resolution a probe
without its own bakes at (**128**, Unreal's default (`r.ReflectionCaptureResolution`)
and the resolution Unity's Reflection Probe Inspector starts at; a Dust2-sized
level's 250 probes write about 31 MiB of cubes at it, 500 MiB at 512), the **memory budget** of resident cubes
(**256 MiB**) and the most probes `Lighting.Generate()` places (**512**). Each frame keeps the baked probes whose volumes are nearest the camera (a
volume the camera stands in counts as distance zero; ties go to the lower index), at most
256 cubes, while they stay within the budget: a cube that would pass it is skipped and
farther ones that fit are still taken; the nearest is always kept, and so is the
fallback probe (above). A realtime probe takes two of them (*Realtime probes*, below). They share one
texture whose face is the largest resident cube's, so a 128 cube costs 128 KiB there and a 512 one 2 MiB
(BC6H, a byte a texel, with its mips; 1 MiB and 16 MiB of half floats on a GPU without BC
compression and on a software renderer (lavapipe), where cubes are decoded when they load; `Debug.Stats().reflection_bytes`
is what the texture takes) and a smaller cube rides in its
lower mips. That
texture is the only copy of a resident cube (a file is read, copied in and dropped), and
it keeps two spare cubes inside the budget for the ones that just left range, so a
256 MiB budget shades with 256 cubes, the cap, at 128 or with 126 at 512 (254 and 14 in half floats), and pacing back and forth across its
edge reads nothing from disk. A full set and its spares, 258 cubes, takes about 32 MiB at 128 and
516 MiB at 512 (eight times that in half floats), so 256 cubes of 512 need a
`reflectionBudgetMB` of 516; fewer probes take only their own. A GPU whose texture arrays hold
fewer than 1,548 layers has a lower cap, a sixth of its layers less the two spares (40 cubes at 256). A cube is judged by
its file header before it is read, and once the budget is full no file is read at
all. A cubemap whose size is not a power of two up to 2048 is skipped with
a console warning (repeated after the next bake), and its objects reflect the skybox;
so is a half-float or 8-bit cube baked before BC6H probes, with a warning to re-bake it.
Probes may share one cubemap file; each keeps its own box. An object whose probes are
not resident blends the ones that are, or reflects the skybox.

Like light probes, reflection probes are a scene-level dataset (not a component),
addressed by **index** (0-based, in placement order); the whole set saves into the
`.scene` document (the cubemap itself is a referenced file, never inlined, exactly like
the skybox). `Bake` produces those cubemaps; until a probe is baked it has no cubemap
path and the runtime falls back to the skybox. `Move`/`SetBox`/`SetCubemap`/`Set`/
`Remove` on an out-of-range index are no-ops, and `Get` returns `nil`.

In `Set` and `Get`, `position`, `boxMin`, `boxMax` and `rotation` are tables with
named fields, `{ x = 10, y = 2.5, z = -4 }` (`rotation` as Euler angles in degrees),
never an array: `{ 10, 2.5, -4 }` raises an error.

| Function | Signature | Returns |
|---|---|---|
| `Reflection.Add` | `(x, y, z, halfX, halfY, halfZ)` | the new probe's `index` (box is centred on the position with the given half-extents; the probe is manual) |
| `Reflection.Move` | `(index, x, y, z)` | — (box stays centred on the new position) |
| `Reflection.SetBox` | `(index, minX, minY, minZ, maxX, maxY, maxZ)` | — (explicit parallax box corners; normalized so min ≤ max) |
| `Reflection.SetFallback` | `(index \| nil)` | `true`, or `false` for an index past the set (nothing changes) — name the fallback probe, or none with `nil`; any other loses the flag |
| `Reflection.GetFallback` | `()` | the fallback probe's `index`, or `nil` |
| `Reflection.SetCubemap` | `(index, path)` | — (point the probe at a baked cubemap KTX2 file) |
| `Reflection.Set` | `(index, { position?, boxMin?, boxMax?, rotation?, shape?, radius?, cubemap?, boxProjection?, blendDistance?, importance?, resolution?, nearClip?, farClip?, shadows?, intensity?, mode?, refreshMode?, timeSlicing?, fadeTime?, manual? })` | — (changes only the fields it names, each clamped to its range) |
| `Reflection.Get` | `(index)` | every field above as a table, or `nil` |
| `Reflection.Render` | `(index)` | Unity's `RenderProbe()`: queues a render of a realtime probe and returns its render id (a number), or `nil` for a probe that is not realtime or an index past the set. Any refresh mode takes it; `"ViaScripting"` renders only on it |
| `Reflection.IsFinishedRendering` | `(id)` | Unity's `IsFinishedRendering`: `true` once that render's new cube shows (when its fade begins), or once its probe was removed or turned baked before it rendered; `false` while it waits or is under way, and for an id never returned |
| `Reflection.Bake` *(dev-only)* | `()` | `true` if the bake ran, `false` if no GPU/software adapter was available (skipped, nothing written or removed) — the real prefiltered cubemap bake. With **no probes it is not a no-op**: it deletes every cube in the scene's `<scene file>.reflections/` folder and returns `true`. Refused with several scenes loaded (*Authoring several scenes* in `Scene.md`) |
| `Reflection.Remove` | `(index)` | — |
| `Reflection.Clear` | `()` | — (removes every probe) |
| `Reflection.Count` | `()` | probe count |

`Bake` is the real reflection bake (#245): for every baked probe (a realtime one is
left as it is, its fields and any cube it had) it captures the STATIC scene
to a cubemap from the probe's position (dynamic actors excluded) at its resolution,
through its clip planes, with or without shadows, in **HDR**: the radiance the forward
pass computes, with no grade, tonemap or clamp, so a lamp of radiance 40 is 40 in the
cube (#1696). It runs a GGX
importance-sample prefilter to build a roughness mip chain (mip ↔ roughness — a mirror
reads the sharp base level, a rough surface a blurrier one; each sample reads the
capture's mip its solid angle covers, so a small bright lamp blurs into a smooth glow
on rough metal instead of speckle), encodes every face and mip as BC6H unsigned float
(`BC6H_UFLOAT_BLOCK`, Unity's desktop format for an HDR cubemap, an eighth of half
floats; a 2×2 or 1×1 mip is one padded 4×4 block) into a **KTX2** file written to the scene's own folder (`<scene file>.reflections/reflection_probe_<i>.ktx2`,
as Unity keeps a scene's baked probes in a folder named after it, so two scenes in one
folder never overwrite each other's cubes; cubes there past the probe count are removed,
nothing outside it is touched), and points the
probe at it. Glossy surfaces inside the probe's box then reflect that baked cubemap,
parallax-corrected, with roughness selecting the mip — instead of the global skybox.
**A bake is reproducible**: the same scene bakes the same bytes, in one
process or another, whatever the order the probes bake in and whatever an earlier bake
left. A capture sees the static scene settled at time zero, as Unity's baked probes see
static content: game time (`camera.time`, see `Shader.md`) reads 0, so an animated
surface shader is captured at its rest state; no particle or ribbon is drawn; and
nothing carries over from a frame before (TAA, SSR, auto exposure, the occlusion cull's
last frame). Glossy surfaces *in* a capture reflect the sky alone, never a baked probe,
as Unity's default of one reflection bounce does: a cube a capture read would be the last
bake's, so every bake would differ from the one before. The bake
needs a GPU or software adapter (e.g. lavapipe); with none it skips gracefully and
returns `false` rather than erroring. It **errors** when the scene has probes and is
unsaved (there is nowhere to write the cubemaps), when a cubemap file cannot be written
or a stale one removed, and while the
editor's Generate Lighting or Bake Occlusion runs (see `Lighting.md`). It logs its progress, probe by probe, to stderr as it goes (#1667). It is **dev-only** (an authoring action driving a headless
renderer), so it is absent from ship builds. Save the scene afterward to persist each
probe's `cubemap_path` and its stored `irradiance` into the `.scene` document.

### Realtime probes

A probe whose `mode` is `"Realtime"` (Unity's Realtime type) captures its own cube on
the GPU while the game runs, never from a file, and its reflection follows what changes:
a lamp switched off, a door opened onto daylight, a moving object.

**What a capture sees** is the scene as the frame draws it: dynamic objects, realtime
lights, lightmaps and the other probes as the frame placed them (Unity's one reflection
bounce), through the probe's clip planes and its `shadows`, at its `resolution` (or the
scene's), in HDR with no grade or tonemap. It never sees a camera's post effects or view
mode. It culls nothing (neither the baked occlusion nor the depth cull applies to it).
On a GPU that stores cubes in BC6H, a colour channel under 2^-14 (0.00006 of linear light)
is stored as 0 or 2^-14, whichever is nearer.

**When it renders**, by its `refreshMode`, Unity's:
- `"OnAwake"` renders once when the probe's scene loads, when Play starts or stops, when
  the probe turns realtime, or when the number of probes changes (`Reflection.Add` or
  `Remove`, another scene loading or unloading beside it).
- `"EveryFrame"` renders every frame.
- `"ViaScripting"` renders only on `Reflection.Render(index)`; a script waits on
  `Reflection.IsFinishedRendering(id)`. Until its first render the probe shows nothing,
  and objects reflect what they would without it.

A probe that left the resident cubes (past the budget or the 256-cube cap, above) and came
back renders again, whatever its mode. Realtime probes update in the editor's views too, as
in Unity, and each render of the scene counts as a frame, so two open views update them twice
as fast. The render runs in the renderer, never the sim: a headless run with no adapter
renders none, and `IsFinishedRendering` then stays `false`, so a script that waits on it is
not replayable without a GPU. A headless run draws only when asked to, so a freshly loaded
scene shows a sliced probe's cube only after enough frames: give `Harness.Screenshot` a
`settle`, which draws on while an update is under way or waiting.

**Time slicing** (`timeSlicing`, Unity's). An update is six face renders and then the
prefilter, the blur that makes rough surfaces reflect softly; the shown cube changes only when
both are done. With room in the budget (six faces in a frame need `faces_per_frame` of 6 or
more; no seeded preset has it):

| `timeSlicing` | Frames | Each frame |
|---|---|---|
| `"AllFacesAtOnce"` (default) | 9 | six faces, then an eighth of the prefilter a frame |
| `"IndividualFaces"` | 14 | one face a frame, then an eighth of the prefilter a frame |
| `"NoTimeSlicing"` | 1 | all of it |

All six faces are taken from where the probe stood when the update began, so a probe that moves
every frame still finishes its updates, each a few frames behind it.
A lamp shadowed in one face is shadowed in all six: when the player's view takes back the shadow
atlas room of one the capture already shows ([`Light`](Light.md), *Shadows*), or the preset's `shadows`
or the atlas's size change, the faces are taken again, and the update ends that many frames later.

**One update at a time, within a budget.** The running quality preset's
`realtime_reflection_probes` ([`Graphics`](Graphics.md#quality-presets)) caps the face renders
a frame does over every realtime probe (`faces_per_frame`: `Low` 1, `Medium` 2, `High` 2). A
probe's whole prefilter counts as one more face, so a whole update costs seven: `"NoTimeSlicing"`
takes one frame only from 7, two at 6 and seven at 1, and a sliced one takes longer below 6
(on `High`, `"AllFacesAtOnce"` takes 11 frames and `"IndividualFaces"` 14).
The probes share one capture target, so one update is under way at a time, and the others wait:
the one due longest goes next, ties to the one whose volume is nearer the camera. A
`Reflection.Render` waits its turn the same way, and one asked while its probe's update is under
way gets the next update. With `active = false` no probe renders: each keeps the last cube it
finished, or shows the sky if it never finished one, and renders stay unfinished.

**What it costs**, measured on an RTX 2060 in a furnished room and on a Dust2-sized level of
primitives, in GPU milliseconds:

| Probe `resolution` | One face | Prefilter, per step (of 8) | The whole update in one frame |
|---|---|---|---|
| 64 | 0.05–0.8 | at most 0.4 | 3–4 |
| 128 | 0.1–0.8 | at most 0.55 | 3.5–5 |
| 256 | 0.1–1.1 | at most 0.9 | 5–7.5 |

So a sliced update stays near 1 ms a frame at 128 with the seeded presets.
`"NoTimeSlicing"` puts the whole prefilter in one frame whatever the budget, since the budget
counts it as one face and it costs several. A scene whose `reflectionResolution` is 512 gives
its realtime probes that size too: set a probe's own `resolution` to 128 (a face there costs
up to 1.6 ms). A face also costs CPU time, as any other view of the scene does: in a scene of
600 objects lit by a sun, about as much as drawing the scene's own frame. `render.realtime_probes` in
`make bench-scenes` is what the probes cost a frame.

**In the editor outside Play**, which draws only after input, it draws on until every due
update has landed, and until each `"EveryFrame"` probe has finished one begun since the last
input; then it rests.

**A probe's cubes are its own.** Removing a probe or unloading a scene ahead of it moves its
index, and its shown cube and update go with it. A change of the resident cubes' size or
number keeps them too.

**What restarts an update under way:** its probe's `resolution` changing, the probe being removed
or losing its cubes' room, a scene load (which also drops the shown cubes), Play or Stop (which
keep them), and `active = false`. Anything else, moving the probe included, is picked up by the
next update. A change in the number of probes doesn't restart one either: it finishes, and an
`"OnAwake"` probe then renders once more.

**The fade** (`fadeTime`, an engine addition). A finished cube fades in over the shown one over
`fadeTime` seconds of the game's unscaled time, so a paused `Time.timeScale` doesn't freeze it.
The probe's next update starts once the fade ends. It swaps at once when `fadeTime` is `0`, when
the probe showed nothing before, when it is `"EveryFrame"` with `"NoTimeSlicing"` (as Unity's
every-frame probe does), outside Play, and when the budget has room for only one of the probe's
cubes (the update is then written over the shown one).

**Scale 1.** A realtime probe is never normalised by the baked light (*Normalised by the
baked light*, above): it exists to show light the bake never saw, so its reflection is
taken as captured, as every probe's is in Unity. `Get` still reads `normalised` from the
stored irradiance, which only a baked probe uses.

**What a bake does to one.** Generate Lighting and `Reflection.Bake` bake no cube for a
realtime probe and leave its fields alone, and auto-placement neither places nor moves
one: turning a probe realtime makes it manual for good. A probe keeps the cube it was
baked with, so switching it back to `"Baked"` shows that cube, or the sky if it has none;
only if a Generate Lighting moved it to another index (placement dropped a probe before
it) does it lose that cube, whose file belongs to the new index.

**Memory.** A realtime probe holds two cubes of the resident budget (the one shown and
the one being written, or one where only one fits), and the first one allocates a capture
target of about 2.6 MiB at 128 texels, freed when the last realtime probe goes (`Debug.Stats().reflection_bytes`
counts both).
