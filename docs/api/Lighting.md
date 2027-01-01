## `Lighting`

**`Lighting.Generate()`** (#832) is Unity 5's *Generate Lighting* button: every bake a
scene has, in order, with the scene's own settings, and the result **written** — no
separate save. It bakes the lightmaps (`Lighting.BakeLightmaps`, below), then the light
and reflection probes (`Lighting.Bake`; a realtime reflection probe is left as it is,
`Reflection.md`, *Realtime probes*), so walls and actors are always lit by the same
bake, then the occlusion culling's PVS (*Occlusion culling*, below), and last the
[sound paths](Audio.md#sound-paths) of a scene that has some and has changed since. The editor's **"Generate Lighting"** button (the scene inspector) is this exact
path. The call returns when the bake is done (Unity's `Lightmapping.Bake`); the button
traces the light probes on worker threads, then bakes one reflection probe a frame,
so the editor and the MCP keep answering (Unity's `BakeAsync`, #1602). Both say the
light probes and each reflection probe in the console (`Baking reflection probe 3 of 12`).
**`Lighting.GenerateAsync()`** (#1999, Unity's `Lightmapping.BakeAsync`) presses that
button from a script: it starts the button's own job and returns at once, so prefer
it for a bake that may outlast the caller's patience, above all an MCP tool call
(Claude Code aborts a call that has sent nothing for 30 minutes, and a Dust2-sized
level bakes for longer). Poll **`Lighting.IsRunning()`** (Unity's
`Lightmapping.isRunning`) until it reads `false`, then **`Lighting.GetBakeStatus()`**
says how it ended (`done` with its summary, `failed` or `cancelled` with why, or
`refused` when it never started), and `Lighting.GetBakeReport(kind)` reads what it
wrote. It is refused, with an error, where the button is greyed out: during Play
(and once Play is asked for, `Editor.EnterPlay()` earlier in the line included),
while a bake runs (the button's, or a `GenerateAsync` not yet started), and on a
scene never saved. Only the editor window steps the job, so a host without one (the
headless `session` and `session-mcp` without `--attach`, the player, `play`) refuses
it with an error naming `Lighting.Generate()`, which bakes in the one call there.
The call only asks: the editor's next frame starts the job, within a frame of the
call. The job runs whether or not the window draws: with the screen locked or the
window minimised or covered, the editor still runs its frames, only without
painting, and steps the job on them, so a bake started from an agent runs to its
end. Such a frame can wait up to a second for the window before it is skipped, so
the bake's probe stage runs slower there; that the frames go on at all on a hidden
window rests on the GPU driver not
blocking, which has not been tried yet. The request belongs to
the scene it was made in, so `Scene.New()` / File ▸ New or a load before that frame
drops it and the status reads `refused` with why; it never bakes a scene you didn't ask about. It has no cancel; the card's Cancel button
stops the lightmap step.

**A bake and Play: whichever was asked for first wins** (#2042), and the other is
refused with a reason. Once Play is asked for, a bake is refused (above). While a
bake runs, or a `GenerateAsync` waits to start it (whenever `Lighting.IsRunning()`
reads `true`: Generate Lighting and Bake Occlusion alike), Play is refused: the Play
button is greyed out, its shortcut ignored, and its tooltip says why
(`Baking lighting: 42% — Cancel the bake to play`; the step's share once it counts
its work, `Baking lighting (probes)`, `(lightmap pages)` or `(occlusion)` for the
later steps, `Baking occlusion` for Bake Occlusion, and "wait for the bake to finish
to play" where the card has no Cancel, a `GenerateAsync` not yet started included), and
[`Editor.EnterPlay()`](Editor.md#play) errors with the same line. Cancelling,
finishing or failing the bake gives Play back. **Opening a demo is the exception**:
[`Editor.OpenDemo`](Editor.md#the-demo-timeline) is not
refused while a bake runs; the bake waits through the replay, as it waits through
Play, and resumes once the demo closes and the edit scene is back. Within one frame the order is the
order of the calls: `Lighting.GenerateAsync(); Editor.EnterPlay()` refuses the
`EnterPlay`, and `Editor.EnterPlay(); Lighting.GenerateAsync()` refuses the bake.
Against the Play button, the window's frame order decides: an attached agent's
command (`session-mcp --attach`) runs before the window draws, so a bake it asked
for greys out the button that frame; a line typed in the editor's console runs
after the draw, so a Play pressed that frame refuses its bake.
The two individual verbs stay for a script that wants only one of them. On a
`Shadowmask` scene (#1695) the lightmap bake records each masked light's channel and
only a probe bake writes the probes' occlusion on it, reading those channels from the
record and never assigning its own: so `Lighting.BakeLightmaps` warns once in the
console that the probes' occlusion is stale until `Probe.Bake()` or Generate
Lighting, and `Probe.Bake()` warns once when the record holds no channels (the
probes then carry no light's occlusion). Generate Lighting runs both, lightmaps
first.

| Function | Signature | Returns |
|---|---|---|
| `Lighting.Generate` *(dev-only)* | `([{ ignoreVramWarning? }])` | `{ lightmaps, lightProbes, reflectionProbes, occlusionCells, occlusionObjects, occlusionBytes, occlusionNeverCulled, saved }` (the occlusion fields `0` when nothing occludes, or when the level is too large to cull; a PVS kept unchanged reports its own counts, *Occlusion culling*, below). `ignoreVramWarning` bakes on the GPU past its free memory (*Choosing the backend*, below), here and in each call that takes it |
| `Lighting.GenerateAsync` *(dev-only)* | `([{ ignoreVramWarning? }])` | `true` once the editor's Generate Lighting job is asked for; returns at once (*Generate Lighting*, above). Errors during Play or once it is asked for, while a bake runs, on an unsaved scene, and in a host with no editor window to step the job |
| `Lighting.IsRunning` *(dev-only)* | `()` | `true` while the editor's Generate Lighting or Bake Occlusion runs, or a `GenerateAsync` waits to start it |
| `Lighting.GetBakeStatus` *(dev-only)* | `()` | `{ state, message }`: the editor's last background bake (the button's, `GenerateAsync`'s or the bake queue's). `state` is `idle`, `requested`, `running`, `done`, `cancelled`, `failed` or `refused`; `message` is its summary or why, `nil` until it ended; while the editor's bake queue runs it says where the queue is (`scene 2 of 3: assets/scenes/tower-bar.scene, lighting (lightmap pages) 42%`) |
| `Lighting.GenerateScenes` *(dev-only)* | `(scenes, [{ ignoreVramWarning? }])` | `{ scenes = { { path, state, reason, attempts, startedMs, finishedMs }, … }, failed }`: each scene baked in order, in this call (*Bake queue*, below). `scenes` is a list of project-relative paths, `"all"`, or `{ all = true, except = { … } }`; an ask that names no scene is refused, and an unfinished queue is left as it was |
| `Lighting.GenerateScenesAsync` *(dev-only)* | `(scenes, [{ ignoreVramWarning? }])` | `true` once the editor's bake queue is asked for; returns at once. Refused as `GenerateAsync` is, on unsaved changes to the open scene (with several loaded, any of them), and when it names no scene, which leaves an unfinished queue as it was |
| `Lighting.GetBakeQueue` *(dev-only)* | `()` | the queue file as `GenerateScenes` returns it, plus `owner` (the last process to run it), `running` (a live process bakes it now) and `unfinished`; `nil` when there is none, or when the file is unreadable (said in the console) |
| `Lighting.ResumeBakeQueue` *(dev-only)* | `()` | `{ resumed, message, scenes }`: the unfinished queue continued, in this call headless or by the editor's queue in the editor; `resumed` is `false`, with why in `message`, when there is no queue or it is finished |
| `Lighting.BakeOcclusion` *(dev-only)* | `()` | `{ cells, objects, occluders, neverCulled, bytes, tooLarge }` — only Generate Lighting's occlusion step (*Occlusion culling*, below), written beside the scene; the counts `0` when nothing occludes, and `tooLarge` (a boolean) `true`, with `cells` and `bytes` `0` and no PVS kept, when the level is too large to cull |
| `Lighting.GetSettings` *(dev-only)* | `()` | `{ lightmapper, texelsPerUnit, samples, directSamples, lightProbeSampleMultiplier, bounces, seed, directional, maxLightmapSize, denoiser, backfaceTolerance, samplesPerPass, prioritizeView, diffuseModel, mixedLightingMode, reflectionResolution, reflectionBudgetMB, reflectionMaxProbes }` |
| `Lighting.IsOutOfDate` *(dev-only)* | `()` | `false` when the lightmaps match the scene (or no bake recorded what it read), else a list of what changed since the bake, one `{ kind, name, what }` each: `kind` `"mesh"`, `"light"`, `"setting"` or `"environment"`; `name` the entity's name (`#id` when it has none or is gone), the setting's `GetSettings` name or `"environment"`; `what` `"moved"`, `"changed"`, `"added"` or `"removed"`, or `"old → new"` for a setting (*Out of date*, below) |
| `Lighting.SetSettings` *(dev-only)* | `({ lightmapper?, texelsPerUnit?, samples?, directSamples?, lightProbeSampleMultiplier?, bounces?, seed?, directional?, maxLightmapSize?, denoiser?, backfaceTolerance?, samplesPerPass?, prioritizeView?, diffuseModel?, mixedLightingMode?, reflectionResolution?, reflectionBudgetMB?, reflectionMaxProbes? })` | — |
| `Lighting.Bake` *(dev-only)* | `([probeSpacing])` | `true`, or `false` when the reflection probes were skipped for want of a GPU/software adapter (the light probes, traced on the CPU, bake either way); refused with several scenes loaded (*One scene loaded*, below) |
| `Lighting.BakeLightmaps` *(dev-only)* | `([texelsPerUnit], [samples], [bounces], [seed], [directional], [{ ignoreVramWarning? }])` | number of lightmaps written; with several scenes loaded, bakes them together and writes each scene's pages and file in edit mode, refused during Play (*Lightmaps per loaded scene*, below) |
| `Lighting.ClearLightmaps` *(dev-only)* | `()` | — |
| `Lighting.GetBakeReport` *(dev-only)* | `(kind)` | the last report the `kind` bake (`"lightmaps"`, `"probes"`, `"reflections"` or `"occlusion"`) wrote beside the open scene, as a table (*Bake reports*, below); `nil` when the scene is unsaved or that bake never wrote one; an unknown kind errors |

### Generate Lighting

- **Settings live with the scene** (Unity's Lighting Settings): the lightmapper, texels per unit, samples,
  direct samples, the light probe sample multiplier, bounces, seed, Max Lightmap Size, the denoiser, Backface Tolerance, the directional mode and
  the progressive bake's samples per pass and Prioritize View are saved in the scene file's
  `lighting_settings` block, so a rebake never asks for them again.
  `Lighting.SetSettings{ samples = 256 }` changes only the fields it names (each clamped
  to the editor's range: `0.25`–`64` texels per unit, `1`–`4096` samples, `0`–`4096`
  direct samples, `1`–`64` for the light probe sample multiplier, `1`–`16`
  bounces, `0`–`1` Backface Tolerance, Max Lightmap Size below; a NaN or infinite density takes
  the default `8` (a NaN or infinite tolerance its default `0.9`), and
  a file's out-of-range value is held the same way when the scene loads); the editor's card edits the
  same fields under the button. The reflection probes' defaults sit beside them:
  `reflectionResolution` (default `128`, Unreal's `r.ReflectionCaptureResolution` and the resolution Unity's Reflection Probe Inspector starts at, a power of two in 16–2048) and
  `reflectionBudgetMB` (default `256`, `8`–`2048`) and `reflectionMaxProbes` (default
  `512`, `1`–`4096`, the most probes auto-placement makes), edited in the scene Inspector's
  *Reflection Probes* section (see `Reflection.md`). A scene whose settings are all
  at their defaults leaves the block out of its file. `Lighting.BakeLightmaps` takes the
  same settings for every argument it is not given.
- **The lightmapper** (`lightmapper`, Unity's setting of that name) is what traces the
  lightmaps: `"Auto"` (the default), `"GPU"` or `"CPU"`, read in any case; an unknown
  name is an error and changes nothing. The editor's card has it as the **"Lightmapper"**
  dropdown. Every lightmap bake follows it (*Choosing the backend*, below).
- **The light probe sample multiplier** (`lightProbeSampleMultiplier`, Unity's *Light Probe
  Sample Multiplier*, default `8` where Unity's is `4`) is how many times `samples` a light
  probe traces: 512 rays over the sphere at the defaults. Too few shows as neighbouring
  probes that disagree. Over 16 lit rooms, against 32,768 rays, 512 leave an error of 2% of
  the mean irradiance (the median; 9% at the 95th percentile), 256 leave 3% (16%). It is the
  probes' alone, so changing it never puts the lightmaps out of date.
- **The denoiser** (`denoiser`, #1884, Unity's Lightmapping *Denoiser* and *Filter*) cleans the baked
  bounce: `"OIDN"` (the default), `"Filter"` or `"None"`, read in any case; an unknown
  name is an error and changes nothing. The editor's card picks it under the bake knobs.
  See *Denoising* under the lightmaps below for what each does and what OIDN needs.
- **The diffuse model** (`diffuseModel`, #1698) is how a lamp's direct light falls off
  across a surface, scene-wide: `"Lambert"` (the default, the physical `max(N·L, 0)`)
  or `"HalfLambert"` (the retro squared wrap `((N·L + 1) / 2)²`: a quarter of the light
  at the terminator, none only straight behind, and about a third more diffuse
  overall). The name is read in any case; an unknown one is an error, and a
  `SetSettings` call that raises changes nothing. The editor's card edits it under the
  bake knobs, greyed out while a bake runs. It is left out of the file at `Lambert`.
  - **Where it applies:** wherever a lamp lights a surface. Realtime shading, lightmap
    texels, the light probes' baked lamps (and `Probe.BakeAnalytic`'s sun), the surfaces
    a bake's bounce rays hit and those a reflection probe captures. So global illumination
    gets brighter under `HalfLambert` too; only the transfer from one surface to the
    next, and the sky, stay Lambert. Live lights follow a change at once, baked light at
    the next bake.
  - **Baked vs Realtime:** one lamp lights the side of a surface facing it the same
    either way. Past the terminator, under `HalfLambert`, they agree only when the live
    lamp casts shadows: a bake always traces a shadow ray, and from a point facing away
    from the lamp that ray hits the surface's own mesh, as a shadow-casting live lamp's
    shadow map does. A live point or spot lamp without shadows (`Light.SetCastShadows`,
    on by default; the sun always casts them) keeps the wrap's back-side light (fading
    from a quarter at the terminator to none straight behind); a baked or shadowed
    one cuts it to dark at N·L = 0, a hard step where the wrap still gives a
    quarter. A dynamic object lit through the probes beside it keeps the back-side
    light: a probe stores the lamp unshadowed at its own position. This step is a known
    limit of the opt-in retro mode; under `Lambert` there is nothing past the
    terminator to lose, and every path agrees.
- **The Mixed Lighting Mode** (`mixedLightingMode`, #1695) is Unity's scene-level
  *Lighting Mode*: what a `Mixed` light bakes. `"BakedIndirect"` (the default, left
  out of the file) bakes its bounce only; `"Shadowmask"` also bakes its static
  occlusion, into a shadowmask page beside each lightmap page
  (`<scene>.lightmaps/lightmap_mask_<page>_<tag>.png`, RGBA8, one channel per masked
  light) and into the light probes, so its static shadows hold past the shadow
  distance (see [`Light`](Light.md), *Shadowmask*). The scene file's `lightmaps` block
  records each masked light's channel (`channels`) and the lights that fell back to
  `Baked` (`fell_back`). The name is read in any case and an unknown one is an
  error; the editor's card edits it beside the diffuse model. A change takes effect
  at the next bake. Whether static casters also draw a masked light's realtime shadow
  is the quality preset's `shadowmask_mode` ([`Graphics`](Graphics.md#quality-presets)).
- **The result is written at once**, as Unity writes its lighting data asset: the
  lightmap pages, the probes' baked SH (`<scene>.lighting.json`), and the scene file's
  lighting fields (probe layout, reflection probes, lightmap set, settings). Only those
  fields of the file are rewritten: unsaved edits elsewhere in the scene **stay unsaved**,
  in the editor and on disk. A scene file loading would rewrite (a hand-edited one,
  say) is left untouched instead: `saved` is `false`, the editor marks the scene unsaved
  whether this call, an MCP call or the Inspector's button ran the bake, and saving the
  scene keeps the lighting. The file's lightmap set names only entities
  the file holds, as a Save's does: a lightmapped mesh that exists only in the unsaved
  edits keeps its lightmap in the scene, and the file gets its entry once the scene is
  saved. A file whose lightmaps name an entity it does not hold drops that entry on load,
  with one warning (a new entity could otherwise take its id and its lightmap), and the
  drop is not an unsaved edit.
- **Refused during Play**, as `Scene.Save` is (#1340): it writes the scene file, and the
  World then holds the play state. The editor's button is greyed out while playing.
- **Needs a saved scene** (the bakes write into folders named after its file,
  `<scene>.lightmaps/` and `<scene>.reflections/`); errors otherwise. The
  reflection probes need a GPU/software adapter and keep their old cubes without one, as
  under `Lighting.Bake`.
- **Reproducible**: run again on an unchanged scene, on the same lightmapper (and, on a
  GPU, the same adapter and driver), it writes the same lightmaps,
  light probes, occlusion and reflection cubes, byte for byte (a lightmap bake whose OIDN
  GPU device failed midway finished on the CPU's, and says so); only the bake reports
  beside them (`<scene>.bake/`, their times) change. A reflection capture reads no
  earlier bake's cubes and sees the scene at time zero (`Reflection.md`, *A bake is reproducible*).
- **In the editor** the lightmap step runs in the background (#808) with a progress
  bar and **Cancel**, and **progressively** (#1970, *Progressive bake*, below): the
  whole scene sharpens in place pass by pass. A cancelled run writes nothing and keeps
  the old lighting. When
  the lightmaps land they are applied (the reflection probes are captured under them), then the
  probe step runs (the light probes trace in the background, which is also where the materials' maps are
  read for their average colour, then each reflection probe takes a frame) and the console logs one summary line at the end.
  The probe step's placement is planned whole in the frame it starts: about 10 s in a
  release build on a Dust2-sized level (800 rooms, 200 m a side, 4 cores), 7 s of them
  finding the level's spaces, and about 30 s on a 1 km city of 50,000 objects, so the
  editor stalls that long once.
- **From a script it logs its progress** (#1667), as Unity's batch-mode bake does: the
  verb blocks its caller until it returns, so a `play` scenario or a `session-mcp` call
  cannot poll, and instead the bake prints a line to **stderr** at each step and every
  5 s within one. An MCP tool call that carries a progress token hears the same
  lines as `notifications/progress` (#1999, `docs/mcp.md`); whether that keeps
  the client's call alive is the client's choice, so prefer `GenerateAsync` there. `Lighting.Generate()` first names its steps (#1897):
  `[Lighting] steps: lightmaps → lightmap pages → light probes → reflection probes → occlusion`.
  Each line then starts with the time since the bake began (#1891), gives an ETA from
  the step's rate over its last 2 minutes (#1890: a texel's cost varies with the lights
  around it, so a rate since the step's start would drift) and, under `Generate()`,
  the steps still to come:
  `[Lighting] 26:02 lightmaps 41% (612/1501 meshes, 3.1M/7.6M texels), ~38 min left (then: lightmap pages, light probes, reflection probes, occlusion)`,
  then a line per lightmap page encoded (`lightmap pages 50% (6/12 pages encoded), ~30 s left`),
  `light probes 50% (1915/3830 probes), ~3 s left` and
  `reflection probes 19% (3/16 probes), ~4 min left`. At the end (#1891) it prints what
  each step took (`[Lighting] lightmaps took 1 h 4 min (7.6M texels)`, one line per
  step, plus the work between them: `writing lightmaps`,
  `probe placement` and `saving`; every second is in one line, so they add up to the
  total), the 15 lightmap
  meshes whose texels cost the most worker time, summed over every thread
  (`[Lighting]   Hall_Ceiling: 210.4k texels, 312.5 s, 673 texels/s`), and
  `[Lighting] done in 1 h 9 min`.
  The lightmap step's first line and the total also go to the console (so `play`'s
  `console.log` and the MCP reply keep them), beside the probe step's own `Baking …`
  lines; the lines in between, the step plan and the summary go to stderr only. A probe
  step with no probes of its kind prints nothing. `Lighting.Bake()`,
  `Lighting.BakeLightmaps()`, `Probe.Bake()` and `Reflection.Bake()` log the same way,
  without the step plan. A log never changes what is baked: the lightmaps are
  byte-identical with or without one.
- **The probes bake from a snapshot and apply at the end** (Unity's shape, #1602): the
  light and reflection probes, and the static scene the light probes trace, are copied when
  the probe step starts, and the probes' SH and
  cubemaps are applied in one step when it finishes. Adding, removing or moving a probe
  (or changing a reflection probe's resolution, clip planes or shadows) while it runs
  drops the bake with a console line: the probes keep their old lighting and the
  already-applied lightmaps are kept, with the scene marked unsaved; a probe step that
  fails for another reason (a cubemap that cannot be written) marks it unsaved too.
  Saving this one elsewhere drops it the same way; opening another scene drops it with
  nothing applied to the new one.
- **One scene loaded:** Generate Lighting (`Generate()`, `GenerateAsync()`, the
  button), Bake Occlusion, `Lighting.Bake()`, `Reflection.Bake()` and
  `Navigation.Bake()` are refused while several scenes are loaded, with an error naming
  the others, until a bake is split by scene (`Lighting.BakeLightmaps()` is: *Lightmaps
  per loaded scene*, below);
  `Lighting.GenerateScenes` bakes each one opened alone (*Authoring several scenes* in
  `Scene.md`, which says what one scene left after an unload bakes).
- **One bake at a time:** `Lighting.Generate()`, `Lighting.BakeOcclusion()`,
  `Lighting.Bake()`, `Lighting.BakeLightmaps()`, `Probe.Bake()` and
  `Reflection.Bake()` error while the editor's Generate Lighting, Bake Occlusion or
  bake queue is running.

### Bake queue

**`Lighting.GenerateScenes(scenes)`** bakes several scenes one after another, unattended:
each one alone, as its own Generate Lighting, and the queue picks up at the first
unfinished scene after a crash, an out-of-memory kill or a reboot. It is not Unity's
`Lightmapping.BakeMultipleScenes`, which bakes scenes *together* as one lighting set.

- **Which scenes.** A list of project-relative paths (as `Scene.Load` takes them), in
  the order given; `"all"`, every `.scene` file in the project sorted by path (the
  `cache/` folder and hidden folders left out), so every run bakes them in one order;
  or `{ all = true, except = { "assets/scenes/kolvik.scene" } }`. A path that names no
  scene is that entry `failed`, and the queue goes on. An ask that names no scene at
  all (an empty list, `except` without `all = true`, or `all` with every scene
  excepted) is an error naming the verb called, raised before anything is written, so
  an unfinished queue on disk keeps its resume point.
- **What a scene's bake is:** its navmesh first (`Navigation.Bake()`), when the scene
  has navigation (it keeps a navmesh, or a `NavMeshAgent` walks it), since the light
  and reflection probes are placed on its floor; then Generate Lighting; then the scene
  saved when the bake could only apply what its file refused (*Generate Lighting*,
  above). Each scene is read from its file beside the open one, so the caller's World,
  and a script running in it, are never replaced; the open scene is read again from its
  file at the end when the queue baked it. With several scenes loaded (or one left after
  an unload), `GenerateScenes` reads all of them again, in load order, the active one kept, when it baked any of them,
  and so does the editor's queue (`GenerateScenesAsync`) at its end, as Unity keeps the
  scene setup.
- **Refused** during Play (asked for included), while a bake or a queue runs, and when
  the open scene (with several loaded, any of them) has unsaved changes: save it first.
- **A failure goes on to the next scene.** A scene whose bake errors is `failed`, with
  why, and the queue continues; the call returns every scene's state, and the console
  ends with a summary line per scene.
- **The queue file**, `cache/bake-queue.json` in the project (gitignored with the rest
  of `cache/`), holds the scenes in order, each `pending`, `running`, `done` or `failed`,
  with its reason (or its bake's summary), how many times it was started and when it
  started and finished (Unix milliseconds). It is rewritten whole, through a temporary
  file and a rename in the same folder, before and after every scene. A file that is
  truncated, not JSON, or names a state the engine does not know is reported in the
  console and read as no queue. `Lighting.GetBakeQueue()` reads it.
- **One queue, one owner.** The process baking it holds `cache/bake-queue.lock`; the OS
  frees the lock when that process ends, a kill or a power cut included. A second
  process (the editor and `export --bake-resume`, two cron lines) is refused, naming
  the holder's process id.
- **Resume.** `Lighting.ResumeBakeQueue()` continues an unfinished queue; with none, or
  a finished one, it does nothing and says so in its return. A scene found `running`
  with the lock free was cut under its bake (the process died): it is baked again from
  its start once, and `failed` if it is found `running` again. A new
  `GenerateScenes` replaces an unfinished queue no process is baking. Resuming a scene
  partway through its lightmaps is not offered: a cut bake writes nothing, so the scene
  is the unit that resumes.
- **In the editor**, `Lighting.GenerateScenesAsync(scenes)` is the queue's version of
  `GenerateAsync`: it writes the queue and returns at once, and the editor opens each
  scene in turn, bakes its navmesh, and runs the Generate Lighting button's job on it,
  then opens the scene that was open at the start again. Poll `Lighting.IsRunning()`,
  which reads `true` from the request to the end, between two scenes included, and
  `Lighting.GetBakeStatus()`, whose message says where the queue is; it ends `done`,
  `failed` when a scene failed or the queue stopped with scenes left, or `cancelled`,
  with the summary. It is refused where
  `GenerateAsync` is, and on unsaved changes. The bake card's Cancel stops the scene in
  hand, which writes nothing as for one bake, and leaves it and the rest `pending`: a
  cancel is no failure and spends none of the scene's starts. Play is refused while
  the queue runs, with the same rule and tooltip as one bake (*A bake and Play*,
  above). An edit made to a scene while the queue bakes it is saved to its file when
  its bake ends, whatever the outcome, and so is a bake only a full save keeps (`saved`
  `false`, above): the scene is saved whole before it is recorded and before the next
  one opens. If that save fails the scene reads `failed` with why, and its lighting
  stays on the open scene, which stops the queue there as unsaved. Unsaved edits to a
  scene the queue did not open (one the user opened instead) stop the queue there,
  with the scene left open and the rest `pending`. "Unsaved" is the editor's mark,
  which only a save clears (*Editor*, *The unsaved mark follows the history*): a
  script's `Scene.Save()` is one, so an edit it saved holds back neither the start nor
  the next scene. The scene inspector's bake card shows the queue's position while it
  runs and, when an unfinished queue is on disk and no process bakes it, how many
  scenes are left with a **Resume** button (`Lighting.ResumeBakeQueue()`), disabled,
  as the verb is refused, while the open scene has unsaved changes.
- **From the command line**, with no window:
  `export --project <dir> --bake all --except assets/scenes/kolvik.scene` (or
  `--bake <scene>...`) and `export --project <dir> --bake-resume`. Each scene's line
  goes to stdout and the bake's progress to stderr; the exit status is `1` when a scene
  ended `failed`, after baking the rest, and `2` when the queue could not start, an ask
  that names no scene included (it prints why and leaves an unfinished queue as it was).
- **After a reboot.** The engine cannot start itself when the machine comes back: the
  queue file is what survives. Starting `export --bake-resume` at login is the OS's
  job, and the engine installs nothing: a systemd user unit
  (`~/.config/systemd/user/rusty-bake.service`, then
  `systemctl --user enable rusty-bake`):

  ```ini
  [Unit]
  Description=Resume the rusty bake queue

  [Service]
  Type=oneshot
  ExecStart=/path/to/rusty/target/release/export --project /path/to/game --bake-resume

  [Install]
  WantedBy=default.target
  ```


### Bake files and the scene save

A scene's bakes sit beside it in files of their own: `<scene>.occlusion`,
`<scene>.navmesh` ([`Navigation`](Navigation.md)) and `<scene>.soundpaths`
([`Audio`](Audio.md#sound-paths)). As Unity's lighting data is an asset a
scene save never rewrites, `Scene.Save()` writes one only when this scene baked since it
last read or wrote that path, or holds other bytes than it did then. So when another
process (a headless `session-mcp`, a second editor) re-bakes a scene while it is open,
saving the open one keeps the newer file, and the console says so once (`changed on disk
since this scene read it … the save keeps that newer bake, and the next load uses it`). A
scene that baked since still writes its own (the last write wins, and the warning says it
overwrote the newer file), and a bake that kept no PVS removes the file, newer or not
(the last write wins). A file removed outside the engine is written back when the scene
holds a bake (the console says so). A file refused on load (corrupt, truncated) is
rewritten or removed by the next save while it is still that file; a valid one another
process baked there since is kept, as after a load. One that could not be read at all is
left until the scene bakes. Generate Lighting writes the PVS file only once its PVS is
baked: a bake that stops before (an error, the editor closing) leaves the file as it was.
"Changed" is the file's length and content hash, so a same-length rewrite counts. Writes
are atomic and synced to the disk: a crash or a power cut leaves the old file or the new
one.

The keep-newer rule protects only a file written after this scene's own load of that
path. A save to a path the scene has no record for (File ▸ New, `Scene.New()` or Reset
Scene then a save over a baked scene, a *Save As* over another scene) replaces that path's bake
files with what the scene holds, and removes the ones it does not hold, as Unity drops a
replaced scene's lighting data.

The probes' SH sidecar, `<scene>.lighting.json`, is not under that rule: its entries
are index-aligned to the probe positions the scene document places, so it is written
with the document on every save (removed when no probe is baked). It carries the probe
count and a hash of their positions, and one saved for other probes than the document's
is refused on load with a warning (the probes load unbaked), so SH never lands on the
wrong probe. The lightmap pages and reflection cubemaps are written by their bakes
only, never by a save.

### Light and reflection probes

`Lighting.Bake()` (#246) auto-places light probes and reflection probes from the static
scene, then runs **both** probe bakes (`Probe.Bake` + `Reflection.Bake`) in one call: the
probe half of Generate Lighting, and the orchestration over the `Probe` and `Reflection`
namespaces, which stay available for manual placement. The placement is planned into
a copy: the scene keeps its old probes and their lighting until both bakes finish, and
then the new sets replace them in one step (as Unity's bake applies only when it
completes). A bake that is refused (no saved scene to write cubemaps beside), dropped
(the probes edited midway) or that fails (a cubemap that cannot be written) changes
nothing. Without a GPU/software adapter only the reflection probes are skipped: they keep
their old cubes, and the light probes are replaced and traced all the same.

**Auto-placement** (deterministic — a pure function of the static scene, no RNG/clock,
so the same level always yields the same layout). It reads two pictures of the level: both
kinds of probe fill its spaces, and the floor plan says where actors stand in them, which
ranks them.

- the **floor plan**: where actors stand. With a baked **nav surface** it holds only
  **reachable** floor: the **main floor**, always, which is the largest area joined
  by walking that is not an **elevated top** (an area lying over at least half of
  another area at least a quarter its size: a roof over its room, so an indoor level
  whose roof is larger than its room still probes the room, while a small sealed
  nook under the floor does not lift it); plus every area that holds a `NavMeshAgent`
  or `CharacterController` (a sentry on a roof adds the roof, never removes the
  floor); and what off-mesh links (drops, jumps) lead to from those. So wall tops,
  roof tops and crate tops no one reaches count for no actor. The rule still misreads a
  main floor over a basement at least a quarter its size as a top; an actor start
  on that floor adds it back.
  Without a nav surface the plan is rasterized from the static colliders' bounds
  (each cell's lowest top) and has no connectivity to read, so every floor in it counts, and only the lowest where storeys stack.
  Either way, **a liquid is not floor**: under a static, flat, `Transparent` mesh with
  no solid collider (a pool's water plane), the first floor below its surface is
  dropped when it is at least 0.3 m down, so no reflection probe captures from at or under the
  water. A floor further down (the storey under a rooftop pool) stays, and so does the
  floor under a puddle or grime quad laid just over it. A collider-less glass pane laid flat reads as a liquid
  too; give a skylight a collider.
- its **spaces**: the rooms, corridors, galleries, streets and crossings of its open air,
  found at **0.25 m** in all three dimensions and cut where the air narrows (a doorway, an arch, a street's mouth), so stacked storeys and tiers are spaces
  of their own. Air with no walls round it, over a roof or a plain, is **open air**. A
  larger level gets a coarser cell (0.9 m for a 1 km city); a gap narrower than two cells
  is no space. Solid are the active solid colliders (their triangles, filled where a shape is
  closed) and the opaque triangles of every static mesh whose entity has no solid collider,
  so a ceiling built as a render mesh roofs its room; water and glass, drawn transparent,
  are not. The inside of a closed solid and the air under the ground are no space.
- the spaces' **ranks**, told by a baked nav surface, for what gets probes first:
  1. **reached**: it holds floor an actor can get to, a waded floor under a liquid included;
  2. **seen**: a line of sight reaches it from a reached one through the doorways, arches and
     mouths between them. The next space past an opening always is; further on, a few lines
     are tried, from where actors' eyes are and the openings on the way to each opening of
     the far space and its widest place, so a view only through some other gap, or over a
     wall with no opening there, is missed;
  3. **the rest**.

  Light probes are sparser outside the first rank, and the reflection probe ceiling cuts the
  last first. With no nav surface, or one with no floor in any space, all spaces are of one
  rank. A rank is a whole space's, and a plain is one space with the level on it, so far
  open air thins by place instead (below).

- **Light probes** — after Unity's Adaptive Probe Volumes (#3295): the spaces' air is shared
  out in cubes, one probe to each, **at any height**, so an object beside a tower's upper
  storey, under a hall's ceiling or over a roof is lit from near it. The cubes are fine where
  the light turns and double away from there, by `probeSpacing` (default `4.0`, held to
  `1.0`–`16.0`):
  - **half the spacing** within that of a wall, up to 3 m over a floor actors stand on;
  - **the spacing** over the rest of those floors, and in a room or a street of the first
    rank within that of any surface;
  - **twice the spacing** elsewhere: the middle of a tall hall, the open air over a roof, a
    room actors only see into or never see. That is 8 m at the default, as far as a probe is taken to light (*GetBakeReport*,
    `reach`). The open air is a space up to 4 m from its surfaces, and past that there is
    no probe: an object higher up blends the nearest ones.
  - **doubling with the distance** over open air far from where actors are: cubes of 16 m
    where nothing of that is within 16 m, 32 m where nothing is within 32 m, and so on (at
    the default spacing), so a plain far larger than the level costs a handful of probes.
    *Where actors are* is the static solid **colliders**, the **manual light probes**, and,
    in a scene that holds a `NavMeshAgent` or a `CharacterController`, where each of those
    stands and the floor the nav surface gives them, waded floor included. With none of these nothing thins. A collider covering more than
    65,536 m² (256 m a side) is the ground under everything and does not count (the floor
    on it does, for a scene with an actor); a render mesh with no collider never does. So a
    scene that holds no actor, its ground wider than that, thins far from its other colliders
    and manual probes, though its nav surface covers the ground.
    A far object is past a probe's 8 m: it blends its four nearest probes however far they
    are, so it takes the light of a place tens or hundreds of metres off.

  No cube touches one a quarter its side in the same space or through an opening, so the
  spacing changes a step at a time. A probe stands at the free place nearest its cube's
  middle, 0.3 of the finest side (0.6 m) off every surface where the cube has such a place,
  and never under 0.3 m at any spacing. A cube with no place that clear gets none, and
  neither does one whose probe would crowd another that sees it (nearer than 0.8 of their
  cubes' mean side).
  - **Sealed hollows:** with a nav surface, a space that no opening joins to the open air or
    to a floor an actor reaches gets no light probe; neither does one sealed on every side whose
    whole floor is under water an actor wades. Without one nothing says who gets in, so each
    gets its own.
  - **Beside a wall.** A point blends its four nearest probes and does not ask what stands
    between, so through a thin wall it may take light from the far side. The spacing is what
    holds that down: along the walls actors pass, a wall thinner than half the spacing that
    has a probe by one side gets one by the other, about as near or nearer to the wall
    straight across, unless there is no free place for it there (a solid, a sealed hollow, a
    gap too tight), or a thing beside the wall, turned 30° to 45° to it, stands nearer to the
    first probe than the wall does. Things square to the wall (a crate, a bench) do not matter.
    `Lighting.GetBakeReport("probes")` measures it (a point is unreached when under half of
    its light comes from probes that see it); a wall that still leaks wants a manual probe
    on each side, or a smaller `probeSpacing`. In a space outside the first rank probes stand
    further apart, so this reaches further: an object in a room actors only see into may take
    light from outside it.
  - **No ceiling, a warning.** Nothing caps their count. A bake planned with more than
    250,000 says so in the console before it traces: the count, the size of the lighting
    file, the largest static meshes and the ways out (`probeSpacing`, and
    `Scene.SetStatic(id, false)` on far scenery). It still runs.
  - **What it costs:** 144 bytes a probe in memory, about 850 in `<scene>.lighting.json`,
    and its rays in the bake. A Dust2-sized level of 800 rooms gets about 19,700 (2.8 MB
    in memory, 10 to 20 s to trace on 4 cores in a release build), a 1 km grid of streets
    and towers about 270,000 (39 MB, a file of 230 MB). `probeSpacing` 8 is the knob for a
    level that needs fewer.
  - The layout has no regular grid, so objects blend the four nearest probes (`Probe.md`),
    found through a spatial index: about 1.5 µs a sample in a release build over 7,680
    probes, against 12 µs for a scan of all of them. A moving Light Probe Proxy Volume
    samples each of its points, so a 32³ one costs about 50 ms on every frame it moves.
  - With no static solid there is no space, and no probe is placed.
- **Reflection probes** — **one or more to a space** (#3294), whether an actor can walk
  there or not. Each box is **turned about the vertical to fit** its space: the turn is the
  walls' own direction, weighed by their area, and exactly none in a level square to the
  axes. A face stands on the wall most lines across the space meet, traced to the solid
  itself, not to the grid, so a crate or a pillar moves none; where there is no wall (a
  street's end, its open top) it stands at the end of the space.
  - **Splitting.** A box whose reflections of the space's own walls land more than **1 m**
    off on the average (the bake report's `error`, *GetBakeReport*), or that passes a wall
    by more than **2 m**, is halved across its longest side, and its halves again, as long
    as that helps by at least a fifth. A straight corridor is one box however long; a curved
    one, a bent one or a ring gets several, each turned along it. A face on no flat wall
    that still passes one by more than 2 m is pulled in to that.
  - **Capture point.** At eye height (**1.6 m**) over a floor of the floor plan, else
    anywhere in the space: of the places tried, the one that sees the most of its box's
    walls, nearer the box's middle where two see as much. It is free to be off the middle.
    It keeps **0.5 m** from every surface, water included; a space too narrow for that
    takes its clearest point, and one wholly under water gets no probe.
  - **Blend distance.** 0.15 of the box's smaller level side, and at most half the width of
    a doorway or mouth to the next space or to open air.
  - **Open air** shares one probe **without box projection**, at importance `0`, so the
    fitted ones (importance `1`) draw over it. It is captured outdoors, near the middle of
    where actors stand in the open.
  - A space under 8 m³ inside another's box (the nook under a ramp) gets none of its own.
  - `reflectionMaxProbes` is a ceiling the manual probes count against. Past it, split
    spaces go back to one box each, the lowest rank first and inside a rank those that lose
    the least by it, every face pulled in to pass no wall by more than 2 m (so round a long
    bend a box holds only part of the space). Then the lowest rank's boxes are left out
    first, the smallest first inside a rank; the open air's probe ranks as the best of the
    open air's spaces. One console warning says how many were wanted, placed and left out,
    how many spaces of each rank have none, and the middle of the largest of those. With
    the manual probes already at the ceiling, none is placed.

  A level re-baked with nothing changed gets the same probes. A wall moved inside it changes
  only the boxes of the spaces it touches and the open air's, unless the ceiling bites,
  where it can change which spaces are left out.

  **When to place by hand:**
  - a room whose mirror must be exact and that no box fits: a round hall, a cave;
  - a booth inside a larger room, whose box and the room's blend evenly;
  - an object that needs its own capture point;
  - a space the warning left out that matters, when raising `reflectionMaxProbes` costs too
    much: one seen only from afar, through a gap that is no doorway, or with no nav surface;
  - a thin wall that leaks light (*Beside a wall*).

  Mark that probe manual, and give a reflection probe a higher importance where its box lies
  inside another.

**Manual vs. placed** (#1737): every probe is either **manual** (`Probe.Add`,
`Probe.FillGrid`, `Reflection.Add`, the Inspector's *Add probe*, or marked with
`Probe.SetManual` / `Reflection.Set(i, { manual = true })` / the Inspector's *Manual*
box) or **placed** by this bake. A hand edit makes a probe manual: `Probe.Move`,
`Reflection.Move` / `SetBox` / `Set`, an Inspector field (except `Set{ manual = false }`
and unticking *Manual*, which say otherwise), so a tuned box survives the next bake.
Each bake **replaces the placed probes and keeps every manual one as it is** (position,
box, settings), and plans around them: a placed reflection probe whose box a manual
probe's volume (its turned box or sphere, not its bounds) covers by at least half is left
out (that room is the manual probe's), and no placed light probe lands within 0.8 of its
cube's side of a manual one that it sees; one behind a wall keeps none away. A manual reflection probe drawn without box projection (`boxProjection`
off, or the fallback) keeps only the open air, never a room: the bake places a fitted
probe there too, at importance `1`, so give yours a higher `importance` to draw it over
the room's, or the two share its reflection. A manual `FillGrid` keeps its trilinear grid
through any number of bakes. So a level can mix the two and still be regenerated after its
static geometry moves. A saved probe without the flag loads as placed. `Probe.Clear()` /
`Reflection.Clear()` still remove both kinds.

Like the individual bakes, it is **dev-only** and needs a GPU/software adapter; with none
the placement still runs but the bakes skip gracefully (returns `false`, never errors —
except reflections need a saved scene path: their cubemaps go in its own
`<scene file>.reflections/` folder, and a reflection bake that runs removes that folder's
cubes past the probe count, all of them when the scene has no reflection probes). Save the scene
afterward to persist the baked SH (`<scene>.lighting.json`) and the cubemap paths, or use
`Lighting.Generate()`, which writes them.

#### Probes per loaded scene

Each scene loaded with `Scene.Load(path, "Additive")` ([`Scene`](Scene.md)) brings
its own light probes and reflection probes, as in Unity: its `<scene>.lighting.json`
SH is checked against its own probes alone, so no scene's set is renumbered when
another arrives or leaves. The active scene's probes are the ones the `Probe` and
`Reflection` namespaces, the Inspector, a bake and a save see; the others wait with
their scene and come back when it is made active. An unload takes its scene's probes
with it.

- **Light probes are sampled as one field.** A point inside a set's grid
  (`Probe.FillGrid`) reads that grid, the first loaded scene's when two overlap; any
  other point blends the nearest probes of every loaded scene together, so an object
  standing between two scenes is lit by both. A point at a border changes light when
  its neighbour unloads (a scene unloads at the streaming range, far from the camera).
- **A change re-samples only what it can reach.** When a scene's set arrives, leaves
  or is edited or rebaked, the renderer re-samples the objects and Light Probe Proxy
  Volumes near it, and no other. A point blends its nearest probes, and the distance to
  the farthest of them grows by at most as much as the point moves, and only grows when
  probes leave: so with the changed set left out, a point (a proxy volume: its box's
  centre, its reach widened by twice its radius) whose reach falls short of the changed
  set's box, before and after the change, reads bit for bit what it read.
- **Reflection probes**: each scene's cubes stay in its own `<scene>.reflections/`
  folder, and each scene's `reflectionMaxProbes` caps its own placement. The cubes
  resident on the GPU are picked nearest the camera first across every loaded scene,
  under the active scene's `reflectionBudgetMB`. Only the active scene's fallback
  probe is one (`Reflection.SetFallback`, Unity's active scene's environment reflection
  wins); another scene's is an ordinary probe while its scene is not active.
- **Shadowmask occlusion is read from every loaded scene's probes.** Each scene's
  `Mixed` lights keep the channels their bake gave them, which join the World's
  (*Lightmaps per loaded scene*, below), so a probe's occlusion is read against its
  own scene's lights. A light that lost its channel on load (two overlapping lights on
  one channel) leaves its probes' occlusion in that channel to the earlier light.
- **Placement** plans for the active scene: its own static solids span the floor plan,
  only spaces about them get probes, and every loaded scene's solids stand on it,
  roof it and block it, so a neighbour's wall still occludes.

### Lightmaps

`Lighting.BakeLightmaps()` (#438) bakes per-texel lighting for **static geometry**: bounce
light, the sky, emissive surfaces (`Transparent` ones too), and the direct light of `Baked`
lights (see the light **Mode** in [`Light`](Light.md)). What a surface gives, tints or lets through by its
render mode and `render_face` is in [`Probe`](Probe.md): the probes trace the same scene. It is the lightmap half of Generate Lighting; the
editor's button runs the same bake as its first step, in the background (#808) and
progressively (#1970): the window stays live, a progress bar counts texels done (over
every pass) and then the pages it encodes ("Encoding page k of n"), and **Cancel** stops
the bake, during the trace or the encode, and keeps the previous lightmaps. The result
is applied when the bake finishes, byte-identical to the script verb's on the same
lightmapper; a bake whose
scene was swapped out meanwhile is dropped. Quitting the editor during a bake cancels it and
waits for it to stop first. The script verb itself stays synchronous
and one-shot, as does `Lighting.Generate()`. An argument left out takes the scene's
lighting settings (above), whose defaults are the ones listed here.

- **Progressive bake** (#1970, Unity's Progressive Lightmapper; the editor's Generate
  Lighting). The trace runs in passes over **every texel of the scene**, not mesh by
  mesh: each pass adds `samplesPerPass` paths (default `8`, `1`–`4096`; eight passes at
  the default 64 samples) to every texel, up to `samples`. After each pass but the last
  the live scene shows the lightmaps as they stand: the paths so far averaged, buried
  texels filled, the bounce cleaned for display by the `denoiser` setting, packed into
  pages. What a preview shows follows that setting: `"Oidn"` and `"Filter"` smooth the
  bounce with the Gaussian filter at the settings' radius (the trained denoiser runs on
  the last pass only, under `"Oidn"`); `"None"` shows the raw trace, as *Denoising*
  below says. A writer
  thread beside the bake stores them as `lightmap_preview_<bake>_*` pages in the scene's
  lightmap folder (uncompressed PNGs of one level, no BC encode, while the trace goes
  on; a page a pass left unchanged is not written again); a pass still unshown when
  the next is in is skipped and its pages removed,
  and while the writer is busy the bake builds no preview at all, so a pass that
  would only be dropped costs no filter pass. The card and the log say
  the passes done, the samples so far and the time left at the pace since the first
  pass (`[LightmapBake] lightmaps pass 3/8 (24/64 samples), ~3 min 5 s left`).
  **The finished bake's bytes are the one-shot bake's** at the same settings and seed:
  each texel keeps its own seeded stream and its running sums between passes, so the
  pass size never shows. Only a finished bake is written: a save during the bake
  writes the scene's previous lightmaps, never a preview, and **Cancel** puts them
  back and removes the preview pages. Edits during the bake reach those hidden
  lightmaps: a deleted entity leaves them and the preview, and
  `Lighting.ClearLightmaps()` clears them and the preview. A save writes no entry for
  an entity the scene no longer holds. Each shown pass costs a display filter and a preview write, so a smaller `samplesPerPass`
  refreshes more often and bakes a little longer. Until the first pass is done the
  card says `first pass`. The texels' state between passes
  is held once, updated in place.
  Rebaking on edit (Unity's *Auto Generate*) is not built yet.
- **Prioritize View** (`prioritizeView`, default `true`, Unity's setting of that name).
  The texels the **Scene view's** camera sees converge first: in its frustum, facing
  it (for an orthographic view, its view direction), with nothing static the camera
  draws in between (one ray per texel, before the first pass; a `"ShadowsOnly"` mesh
  hides nothing). The whole scene gets its first pass, so it shows at once; then the
  seen texels get all their other passes, each shown, then the rest get theirs. So a
  bake whose view sees part of the scene makes more steps than passes (`pass 3/15
  (8/64 samples, 24 in view)`), and the same paths in all. Only when each texel is
  traced changes, never the bytes; off, or with a view that sees all or none of the
  scene, every pass covers every texel.

- **Who gets one.** Every active, **static**, opaque mesh with a **second UV map** (the
  lightmap UV: glTF `TEXCOORD_1`, or one generated at import by the model's **Generate
  Lightmap UVs** setting, see [`Assets`](Assets.md#generate-lightmap-uvs)). Every built-in
  primitive carries one (the Sphere, Cylinder and Capsule through that same unwrap); an imported
  mesh without one keeps probe / ambient lighting, and the bake logs once how many static
  meshes were left out that way: *"N static meshes have no lightmap UV — enable Generate
  Lightmap UVs"*.
  Every static mesh still shades and bounces light onto the others, as its Mesh
  `cast_shadows` allows ([`Light`](Light.md#cast-shadows), one rule for every bake):
  an `"Off"` mesh blocks no light but still bounces, emits and is lightmapped; a
  `"ShadowsOnly"` one blocks light but bounces, emits and receives nothing. A surface
  bounces its material's colour as one average per material: the base colour times its
  base-colour map's average, darkened by its occlusion map's average at its
  `OcclusionStrength` ([`Material`](Material.md)), so a recess's shade bakes the same
  bounce whether the albedo or the occlusion map carries it. A `Cutout`'s averages leave out the
  texels its base map clips. A mesh's vertex colours,
  where its material asks for them (`vertex_colors`), multiply that average where a ray lands, not
  averaged; an opaque surface's alpha is not read. A material
  that names a surface shader bounces and emits what the shader draws, point by point
  ([`Probe`](Probe.md), *A surface shader is baked as it draws*). A mesh at
  Scale In Lightmap `0` (below) gets no lightmap and reads the light probes. Dynamic objects keep
  the light probes; bake those with `Lighting.Bake()` so both read the same lights.
- **What it bakes.** A deterministic path tracer, on the GPU or the CPU (*Choosing the backend*, below): `samples` (default `64`, enough for OIDN, below) paths
  per texel, `bounces` (default `5`, where Unity starts at `2`, so a level lit only by its bake reaches rooms the sun never does) surfaces deep, seeded by `seed` (default `0`) — the
  same scene and seed always write byte-identical lightmaps on the CPU, however many cores
  ran it (on any machine under the `"Filter"` denoiser; on one machine under OIDN, or with a
  surface shader in the level, whose colours the GPU draws). On a
  GPU they repeat byte for byte on one adapter and driver; another GPU, or the CPU, bakes
  the same light within the noise of its `samples`, not the same bytes.
  Each surface a path lands on aims one shadow ray at one source picked from the lamps
  in range and the emissive surfaces near it, by how much each could light it (#1883,
  Unity's Progressive Lightmapper does the same): a level with 150 lamps bakes about as
  fast as one with a few, and a small bright emissive panel bakes smooth instead of
  speckled. Past the second bounce a dim path may end early (Russian roulette), which
  changes only the noise. What the bake converges to changes in one way: a strong
  emitter (emission past about 10) lights its surroundings brighter than before, since
  its light now arrives through those aimed samples rather than through bounce paths
  the per-path clamp (Blender's *Clamp Indirect*) cut down. Each path is still clamped,
  the texel's own sample of an emitter included, so the pool right beside a very
  bright emitter still bakes under its true value.
  `texelsPerUnit` (default `8`) is the lightmap resolution per world unit, times each
  mesh's **Scale In Lightmap** (below). A mesh's lightmap follows its surface area at that
  density, from 4 texels square up to the largest map one atlas page holds with its
  ring: `maxLightmapSize − 8` (1016 at the default 1024, #1704). A map above half the page
  leaves the rest of it to smaller maps. The bounce is then cleaned by the denoiser
  (*Denoising*, below); baked direct light never is, so a point, spot or directional light's shadows stay sharp; an Area
  light's (#1674) are soft, its rectangle integrated over `directSamples` or more jittered
  points per texel. `directSamples` (#2355, Unity's *Direct Samples* beside `samples`,
  its *Indirect Samples*) defaults to `0`, which follows `samples`. Its points round up
  to a square (`n` points take a `⌈√n⌉ × ⌈√n⌉` set), and how it costs depends on which
  side of 50 it sits. **From 50 up** (a set of 64 points or more) each panel is first
  probed with 20 shadow rays: one to each corner (aimed just inside it, so a recess's
  walls meeting its edge don't block them) and one to a point picked in each of 4 × 4
  blocks of the full set. Mixed (a penumbra), the rest of the set casts its rays, the
  probe's points counting among them, so a penumbra costs the full set plus the four
  corners. All seen, the rest of the set is taken as unshadowed, and 4 more of its
  points, one in each quarter of the panel, cast their rays to confirm it (24 rays a
  panel); all hidden, it is taken as giving nothing, and 32 more points, two in each
  block, spread over rows and columns its other points left, confirm that (52 rays).
  Those two costs hold whatever `directSamples` is, so above 50 the setting only prices
  penumbrae. **Under 50** there is no probe and every panel casts every point of its
  set, so `49` costs more than `64` on a floor that is mostly lit or mostly shadowed,
  and only about `25` or under is cheaper than the probe there. Lowering it trades
  penumbra quality for penumbra speed; it is not a general speed knob.
  The first confirming ray that contradicts the verdict drops it, and the texel casts
  the rest of the set from fresh points, keeping the 16 block points the probe already
  cast: the full set's estimate with those 16 kept, never a weighted mix, so a wrong
  verdict that a check finds costs rays, not speckle. Since those 16 all agreed with
  the dropped verdict, such a texel reads a shade lighter under a thin occluder (or
  darker beside a thin opening) than a plain full set would, by about their share of
  the set. A panel partly below the receiver's horizon is judged, and confirmed, by
  the points whose light reaches the receiver only; the rest cast nothing. What it can
  still lose is a shadow or a sliver of light from an occluder or an opening too thin
  for those two dozen or so points to find (a pipe under a panel, a narrow slit), and
  only on the texels where all of them missed it; such a texel is off by at most that
  occluder's or opening's share of the one panel's light. Measured straight under a
  1.2 × 0.6 m panel at 256 points, a rod across it 1/8 of its width keeps its shadow on
  95% of texels, and a slit 1/16 of its width lets its light through on 98%.
  A texel buried inside other geometry (floor under a crate) is filled from its neighbours rather than baked black (*Backface
  Tolerance*, below). No GPU is needed; it runs headless.
- **Choosing the backend** (`lightmapper`, Unity's *Progressive GPU* and *Progressive CPU*).
  - `"Auto"` takes the GPU when the machine has one, and the CPU when it has none or only
    a software adapter (lavapipe). Whether the GPU is busy does not count. When the GPU
    fails midway (an allocation refused, the device lost), the bake starts again on the
    CPU, with a console warning naming the failure.
  - `"Auto"` also takes the CPU, and says why, when the GPU could never hold the bake
    (*GPU memory*, below) or when the bake's state on a GPU passes the machine's own RAM
    (*Memory*, below: a CPU bake keeps far less).
  - `"GPU"` takes any adapter, a software one included, and fails with the reason when
    there is none, it could never hold the bake or it fails midway.
  - `"CPU"` never looks for a GPU: for the same bytes on any machine, or a GPU a game needs.
  - A scene where no mesh takes a lightmap has nothing to trace: it is reported as the CPU's
    whatever the setting, and no memory check holds back its probes or occlusion.
  - **The light probes never follow it**: they are traced on the CPU whatever it says
    (`Probe.md`), a few seconds' work at Dust2 size.
  - The adapter is the one the engine renders headless on: `WGPU_ADAPTER_NAME` picks another.
  - **How fast.** On an RTX 2060 against 8 CPU threads, a level of 5.4 million texels and
    50 Area lights at 256 samples took 64 s against 349 s. Both figures and the next were
    measured with OIDN on the CPU; a GPU bake now denoises on the GPU too (*Denoising*).
    With `"OIDN"` on the CPU, few samples gain less: a Dust2-sized level at 64 samples
    took 28 s against 52 s, and 5.5 s against 35 s with `"None"`.
  - **The window keeps drawing** during a GPU bake, slower, since both share the GPU: a level
    that draws in 19 ms alone took about 115 ms a frame.
  - **Which one ran, and why**, is in the console (`lightmapper CPU (Auto: there is no
    GPU)`), in `Lighting.GetBakeStatus()`'s message once done, and in the lightmap bake
    report (`lightmapper`, *Bake reports*, below).
- **GPU memory.** Before it starts, a GPU bake estimates its peak from what it uploads (the
  scene's ray tree, its lights and emitters, one pass's texels, the driver's own share,
  and under `"OIDN"`, where an OIDN GPU device opens, the denoiser's: up to about 1.1 GB, by
  `maxLightmapSize`), erring high. The static triangles set it, then the lights: texels go up a chunk at a time,
  so lowering `texelsPerUnit` does not lower it, nor does `maxLightmapSize` but for the
  denoiser's row.
  On an RTX 2060 a bake took between a third and two thirds of its estimate.
  - **Past what the GPU has free**, the bake does not start: a blocking call errors,
    `GenerateAsync` reads `refused`, a bake queue's scene `failed`. The message names the
    estimate, what is free, what holds the peak and what to do: free some (close what
    else holds it, or bake fewer static triangles), set `lightmapper = "CPU"`, or ask again with
    `{ ignoreVramWarning = true }`, the last argument of every call that starts a lightmap
    bake (`Lighting.BakeLightmaps(nil, nil, nil, nil, nil, { ignoreVramWarning = true })`).
    With it the bake runs on the GPU and the message is a console warning. A bake queue
    keeps it for all its scenes, resumed ones included. The editor's button always bakes,
    with the warning.
  - **Past all the GPU has**, `"Auto"` bakes on the CPU and says so; `"GPU"` is refused,
    flag or not. So too when one buffer passes the largest the GPU takes (the static
    triangles', 48 bytes each: about 89 million where that is 4 GB).
  - Free memory is the driver's own figure (`VK_EXT_memory_budget`), which counts what other
    programs hold. A driver without it is checked against its total alone, and the console
    says the free amount is unknown.
- **Backface Tolerance** (`backfaceTolerance`, #1949, Unity's setting of that name,
  default `0.9`, `0`–`1`). Each texel shoots 32 probe rays of its own; it is
  *valid* when at least that share of them reach a front face or escape. A texel
  below it sits inside geometry (a floor texel under a crate, one inside a wall): its
  light is dropped and it is filled from the valid texels of **its own chart** (the
  UV island it lies on), never from a chart packed beside it in the map, so a texel
  at a floor's edge never takes the dark underside next to it. The probes are a fixed,
  seeded budget apart from `samples`, so a texel is valid or not the same way at 16
  samples and at 4096. `0` keeps every texel; `1` drops any that sees a back face.
  **One-sided geometry counts as inside:** a floor under a single quad roof sees
  only the roof's back, so at `0.9` its texels are dropped and filled from the
  floor's lit part beyond the roof. `render_face = "Both"` changes nothing here: such a
  sheet bounces and emits from its back, but the back still counts as one, so that a closed
  `Both` prop marks the texels inside it like
  any other, and what is left of a one-sheet `Cutout` (a fence laid flat) counts too, though
  its holes do not. Close such geometry (a box, not a plane), or lower the tolerance for that
  scene. A
  chart with no valid texel at all (a box's face resting on a floor or against a
  neighbour, which is ordinary content) is filled from the charts beside it, as
  before, and the bake log says how many in one info line, never a warning.
- **Denoising** (#1884). Only the bounce (indirect light, and a directional bake's
  directions) is cleaned, chart by chart; the direct light stays as traced.
  - `"OIDN"`: Intel **Open Image Denoise 2**'s `RTLightmap` filter, a network trained
    on lightmaps, then the `"Filter"` Gaussian below, as Unity runs its denoiser and
    then its filter (OIDN alone leaves a faint mottling on flat walls at low
    samples, which the Gaussian takes out). At `64` samples the pair comes as close
    to a converged bake as the Gaussian alone did at `128` (within a point of mean
    relative error, measured on a primitive interior, #1884), in about 60% of the
    time, so it is the default and `64` the default `samples`. OIDN is a native library the machine must have, the way
    Blender is for a `.blend`: **Arch** `pacman -S openimagedenoise`, elsewhere the release from
    `github.com/RenderKit/oidn/releases`, unpacked anywhere with the `RUSTY_OIDN`
    environment variable naming its folder (or the library file). rusty opens it when
    a bake asks, never at build time, so a machine without it still builds, runs and
    bakes: the bake warns once, naming what to install, and only filters, which at
    `64` samples is blurrier and blotchier (raise `samples`, or pick `"Filter"` to
    silence it). Installed mid-session, the next bake finds it; no restart. Each bake
    worker denoises its own lightmaps on an OIDN device of one thread, and lightmaps
    are taken largest first. Once fewer are left than workers, one past 128² also
    takes the idle workers' cores; the thread count never changes the bytes. Its
    output may differ in the last bits between CPUs (its SIMD path), never between
    runs on one machine.
    **A bake that runs on the GPU denoises there too** (Unity's Progressive GPU does the
    same; no setting): OIDN's own CUDA, HIP or SYCL device, the first that opens, which
    the official release ships beside the CPU one (a distribution's package may need
    another for it). Each lightmap is copied to the device and back; the workers share
    the one device. Its bytes may differ from the CPU device's. Where none opens (no such
    library, another vendor's card) or one fails midway, the CPU device cleans the rest,
    said once in the console and in the bake report's `denoise`. An `"Auto"` bake that
    loses the GPU and starts again on the CPU denoises on the CPU.
  - `"Filter"`: an edge-aware Gaussian, 3 texels wide (Unity's indirect filter), that
    never crosses a crease. Byte-identical on every machine.
  - `"None"`: the raw trace, grain and all.
  A logged bake (`Lighting.BakeLightmaps()`, `Lighting.Generate()`) says which device
  OIDN ran on, its worker time and how many lightmaps it cleaned, in a line of its own in the
  summary: it runs inside the lightmaps step.
- **Memory.** A script's bake (one-shot) peaks at what it keeps plus what is in
  flight, never every texel's working data at once. It keeps each finished lightmap
  as the texels its UV islands cover, not its whole square: 16 bytes a covered texel,
  16 more for a directional bake and 16 more for a shadowmask one, so a mesh whose
  islands fill a tenth of its square keeps a tenth of it. In flight are the meshes
  its workers are tracing (about 112 bytes a covered texel each, one mesh per core at
  most) and the ones being assembled (about 256 a texel of their squares; a map
  past 512² is assembled one at a time, so two large maps finishing together wait
  on each other rather than both being held; smaller ones are assembled side by
  side, and the estimate below counts each at its square); a mesh's
  texels are rasterized only when the bake reaches it. OIDN cleans each lightmap
  with at most 512 MB of scratch (a larger one is cleaned in overlapping tiles;
  measured on 1016² maps, byte for byte what one pass gives; a larger map, cut
  into more tiles, is expected to give the same picture without a seam, which
  nothing has checked byte for byte), and the lightmaps
  being cleaned at once share 2 GB, so its share does not grow with the cores.
  Then the pages are made one at a time: each is composed (its lightmaps' squares
  filled again, which is when a map's edge is dilated and the rest of its square
  filled), encoded and written to a scratch folder in the project's `cache/`
  (`cache/lightmap-spill/`, gitignored and never exported; on the project's disk,
  so the final write only links the pages into `<scene>.lightmaps/`; the project
  is the nearest folder above the scene holding a `project.rusty` or an `assets/`
  folder, and only a scene in no project at all spills into the system's temp
  folder, which may be memory, where the page stage is not bounded), and a
  lightmap is let go once its page is composed; so the page stage holds one page
  (about 128 bytes a page texel) and one map's square at a time. The scratch
  folder is removed when the bake ends, written, cancelled or failed. One a bake
  killed by a quit or a power cut left is removed by the next bake of any scene
  of the project: each bake holds a file lock on its own folder, which the system
  drops with the process, so a folder whose lock is free is a dead bake's. The editor's bake (progressive) also keeps every
  texel's sums between passes, about 116 bytes a covered texel, and a bake on the GPU about
  304, a script's included. So a bake's memory
  grows with `texelsPerUnit`² and `maxLightmapSize`² (the largest map and the
  page), and with the scene only by its lightmaps' covered texels. Before it
  starts, a bake estimates its peak from those (erring high) and warns, naming
  what holds the peak (finished maps, in flight, OIDN, pages) and the settings to
  lower, when it passes the memory the machine has free (`MemAvailable`); it is
  refused with the same message when it passes all the machine has (a GPU bake under
  `lightmapper = "Auto"` goes to the CPU first, and is refused only past that too). Both are held to the process's memory
  cgroup (v2) when one caps it (`systemd-run -p MemoryMax=…`, a container's
  limit): the cap is the total, and what is free is the cap less what the cgroup
  uses (its inactive file cache counted free). Its last console line and its
  report (`peakResidentMB`, below) say the process's peak resident memory, which
  in a headless bake is the bake's. With glibc, a bake also pins
  the allocator's mmap threshold at its default (128 KiB), so every large block
  the bake frees goes back to the system at once; glibc has no way back to its
  adaptive threshold, so this lasts for the rest of the process (an editor
  session after its first bake), at the cost of a page fault per large
  allocation.
- **Max Lightmap Size** (`maxLightmapSize`, Unity's setting; the editor's
  **"Max Lightmap Size"** under the Generate Lighting button). The atlas page's edge in
  texels, a power of two from `32` to `4096`, default `1024`; any other value is held to
  the next power of two in that range, when set and when a scene file is loaded. It caps
  both the page and, through it, the largest lightmap a mesh can get. A bake that would
  take more than **256 pages** (the most a lightmap array holds, whatever the GPU) is refused before
  it encodes, with a message naming the page count: raise Max Lightmap Size, or lower
  `texelsPerUnit` or Scale In Lightmap. The scene keeps its previous lightmaps. A scene
  file that already holds more pages than that loads unlit by lightmaps, with a
  warning, until it is rebaked.
- **Scale In Lightmap** (Unity's *MeshRenderer* setting, #1704): a per-mesh multiplier
  on `texelsPerUnit`, the Mesh component's `scale_in_lightmap` field (default `1`, `0`–`64`),
  written with `Component.Set(id, "Mesh", { scale_in_lightmap = 2 })`
  ([`Component`](Component.md)), read with `Component.Get`, shown in the Inspector's Mesh
  card and saved with the scene and its prefabs (a file without it reads `1`). A hero
  prop takes more texels, clutter fewer, without changing the scene's density. At `0`
  the mesh gets **no lightmap** and reads the **light probes** at runtime, as in Unity,
  while still blocking and bouncing light in the bake as its `cast_shadows` says (a coarser
  `LODGroup` level aside, below). A
  value read from a file is held to the same range when the scene or prefab loads.
  Before a bake, `"LightmapDensity"` ([`Camera`](Camera.md)) shows the texel size each mesh would
  get from `texelsPerUnit` and this field, so a density is chosen without spending one.
- **Receive Global Illumination** (Unity's *MeshRenderer* setting): where a static mesh
  takes its baked indirect light from, the Mesh component's `receive_gi` field,
  `"Lightmaps"` (the default, and what a file without it reads) or `"LightProbes"`,
  written with `Component.Set(id, "Mesh", { receive_gi = "LightProbes" })`, read with
  `Component.Get` (always written), shown in the Inspector's Mesh card and saved with the
  scene and its prefabs. A `LightProbes` mesh is lit as a mesh at Scale In Lightmap `0`
  is: no lightmap texels, its ambient from the light probes of every loaded scene around
  it, while it still blocks and bounces light in the bake (a coarser level of a `LODGroup`
  does not: the finest stands for it). It keeps its Scale In Lightmap
  for when it is set back to `Lightmaps`. Use it for a piece baked without lightmaps, or
  for clutter too small to be worth texels.
- **Directional** (#810, Unity's *Directional Mode*). By default the bake also stores,
  per texel, the **dominant direction** its light arrives from and how strongly it leans
  that way (its *directionality*: 1 when it all comes from one side, 0 when it comes
  evenly from everywhere). The bounce's directions are smoothed by the same filter as its
  colour. At runtime a lightmapped surface reshapes its baked light by how its
  **normal-mapped** normal faces that direction, so bumps, tiles and panel seams read
  under baked light as they do under realtime light (a surface without a normal map
  keeps its baked diffuse exactly as a non-directional bake gives it). Where `Baked`
  lights supply a quarter or more of a texel's light the direction is theirs (eased
  toward the mean of all its light below that), so there a normal map reshapes the
  texel's bounce by the lamp too. Each texel also stores its **lamp share**, how much
  of its light is `Baked` lights' direct light from one way, which gives a glossy
  surface one specular highlight from those lights ([`Light`](Light.md), #1695) and
  none from sky or bounce; a non-directional bake has none. `directional = false` (or the editor's
  **"Directional lightmaps"** checkbox under the Generate Lighting button) skips the direction pages
  to save their memory; the colour lightmaps are byte-identical either way.
- **At runtime** a lightmapped surface takes its ambient term from the lightmap instead
  of probes or the flat sky gradient, and skips the realtime direct light of `Baked`
  lights (it is in the map). `Mixed` lights stay realtime on it; their bounce is baked.
  Lightmapped copies of one prop still draw as one instanced call.
- **Where the files go.** The lightmaps are packed into square **atlas pages** (the
  smallest power of two that holds them all, up to Max Lightmap Size, then as many pages
  of that size as it takes; a gap in a page is filled before another opens, #1694). Each page is a
  `lightmap_<page>_<tag>.ktx2` in `<scene file>.lightmaps/` (old pages there are removed
  first): BC6H HDR light, a byte a texel, with two mips, which the renderer picks between
  by distance; each lightmap sits in a 4-texel ring of its own edge light, in a cell
  aligned to 16 texels, so no compressed block and no texel of any of the three levels
  ever mixes two lightmaps. An RGBM-encoded PNG of the same
  name sits beside it: what a GPU without BC compression loads, and a picture an agent
  can open. A directional bake writes a `lightmap_dir_<page>_<tag>.ktx2` beside each
  page, packed exactly like its colour page: RGB the direction scaled by its
  directionality, each component `x` stored as the byte `128 + 127·x` (so 0 is
  exact), and A the lamp share (0–1). It is plain RGBA8 (`R8G8B8A8_UNORM`, four bytes
  a texel) with the bake's two mips, uploaded as it is stored, never block-compressed:
  BC7 put a lamp's direction up to 5° off a texel, which a polished surface's baked
  highlight showed as a sawtooth edge (#1996). The texture importer leaves that folder alone
  (`Assets.md`). Encoding takes time after the trace, most of it the irradiance page's
  BC6H and its PNG: a 2048² page pair about 3.3 s on four cores (2.9 s without its
  direction page), a 4096² pair about 14 s (11 s); a level whose biggest meshes reach
  the default 1016 cap fills about three 4096² pairs, so about 40 s (#1704). A 4096²
  page pair takes about 105 MiB of GPU memory (21 MiB without its direction page), and
  direction pages take four times what BC7 did, so a dense directional bake can reach
  memory: a Dust2-sized level's direction pages take about 47–74 MiB at 8 texels a unit
  but 0.75–1.2 GiB at 32. Each page array (colour, direction, shadowmask) may take at
  most **1 GiB** on the GPU, every level of every page (`MAX_ARRAY_BYTES`: wgpu names no
  texture-memory limit, so it is a constant); past it the load is refused with a
  warning naming the pages and the scene is left unlit by lightmaps, so rebake with fewer
  texels a unit. 8 texels a unit already keeps the baked highlight sharp. The editor's Generate Lighting
  encodes the pages and compresses their PNGs on its worker and only writes the finished
  files on the frame, so the window stays live. The scene stores the page list and, per entity, its page and
  scale/offset (Unity's lightmap index + scale/offset), and the lights the bake took
  in (every active `Mixed` and `Baked` light above intensity 0, Unity's
  `Light.bakingOutput`), which
  SSIL leaves out because their bounce is baked (`Graphics.md`, *Screen-space
  indirect lighting*), so **save the scene** after
  `Lighting.BakeLightmaps()` to keep them (`Lighting.Generate()` writes them itself). Needs a saved scene path (errors otherwise). `Lighting.ClearLightmaps()`
  drops the references (the files stay until the next bake).
- **Out of date** (Unity's Lighting window). A lightmap bake records what it read in the
  scene file's `lightmaps` block (`inputs`): each baked static mesh's world matrix and
  shape (its triangles, normals, lightmap UVs, its vertex colours where a material shows them, its material runs and what the bake
  reads of each material: colours, emission, alpha, a Cutout's cutoff and where its map lies,
  the texture each map names, not a texture's pixels, a surface shader's name, params, textures
  and the UVs it reads, not its module; its Cast Shadows, Scale In Lightmap and Receive Global Illumination),
  each taken light's matrix and baked fields (type, mode, colour, intensity, range, cones,
  area size), the environment (the ambient mode and colours, the skybox path and look and the
  procedural sky, an Ambient light), and the settings it baked with. When the scene no
  longer matches, the lightmaps are **out of date**: they still draw, nothing is refused,
  and a rebake brings them back. The console says it once when a scene loads stale and
  once more each time an edit changes the answer, never every frame (`shop.scene:
  lighting is out of date (3 lights moved, texelsPerUnit 12 → 9); run
  Lighting.Generate()`); `Lighting.IsOutOfDate()` lists it for an agent or a scenario,
  and the editor marks it beside **Generate Lighting**, the hover naming what changed.
  A static mesh moved, re-shaped, recoloured or made dynamic, a baked light moved,
  re-tuned, switched to `Realtime` or deleted, a static mesh or baked light added, a
  setting or the environment changed: each makes it out of date. A dynamic object moved,
  a material renamed, and `samplesPerPass` or `prioritizeView` (which only order the
  work) or `lightmapper` (the same light within noise) do not, nor does `filterRadius` when both the bake and the scene use the `None`
  denoiser, the one that ignores it; neither does a texture repainted under the same path.
  With several scenes loaded, each scene keeps its own bake's record and saves only its
  own, a scene whose meshes all took probes included. A bake of several scenes reads the
  active scene's settings and environment (as Unity's), but records each other scene's
  own as they stood, since its file is checked against those when it is opened alone, so
  a fresh joint bake leaves every file up to date. A scene's environment counts only its
  own lights: an Ambient light in another loaded scene lights the joint bake, but it is
  that scene's input, held by that scene's record, so editing it marks that scene out of
  date, not the active one. The settings and environment are
  checked against the active scene's record (an edit of another loaded scene's settings,
  environment or Ambient light shows when that scene is active or opened alone, and at
  export), a new
  static mesh is not counted (it may be another scene's), and a mesh a scene's file
  records but no longer holds is not reported removed while that scene is loaded
  additively. A scene baked before the engine recorded a bake's inputs, or never baked,
  never reads out of date in the editor; **exporting the game does refuse it** (below). The editor's Generate Lighting records the scene as it was when the bake
  started, so an edit made while it runs leaves it out of date. `Lighting.BakeLightmaps`
  given its own settings records those, so it reads out of date until the scene's
  settings match them (`texelsPerUnit 2 → 8`). Reflection probes are not
  tracked: their capture renders the whole scene, which no digest here holds.
- **Exporting checks every scene it ships** (`make export`, the `export` binary's
  `--out`): a scene under `assets/` whose static meshes take lightmaps fails the export
  when it has no recorded bake or reads out of date, each named on its own line with what
  changed, as does a scene that cannot be read. Unity only warns here; rusty fails,
  since an agent exports unattended. Bake them (`export --bake all`, Generate Lighting),
  or pass `--allow-stale-lighting` (`make export ... ARGS=--allow-stale-lighting`) to ship
  them as they are, with the same lines as warnings.

#### Lightmaps per loaded scene

Each scene loaded with `Scene.Load(path, "Additive")` brings its own lightmaps, as
Unity appends an additive scene's to `LightmapSettings.lightmaps`: its pages join the
World's after those already loaded, and its entities' pages are offset past them. An
unload takes its pages out and frees them on the GPU (`Debug.Stats().lightmap_bytes` falls);
the other scenes' lightmaps draw as they did.

- **One page array for every loaded scene.** The renderer binds each kind of page
  (colour, direction, shadowmask) as one texture array, each scene's pages at its own
  layers, so a draw and an SSR ray hit read any scene's page by its index. A load or
  an unload rebuilds the array on the GPU: the scenes already bound are copied from
  the old array, never read from disk again, and only the arriving scene's pages are
  read (on a worker, in a window; its objects draw without their lightmap until they
  land). The array's layers take the largest page any loaded scene has: a scene baked
  with smaller pages sits in its layers' corner, so it costs as much GPU memory as a
  page of the largest. Bake the scenes a game loads together at one *Max Lightmap
  Size* to waste none. The caps stay whole-World: 256 pages and 1 GiB an array, over
  every loaded scene; a World past them binds no lightmap and says so once (a streamed
  piece fading out does not count: its pages bind only while they fit). A scene
  whose pages are of another format (a preview beside a final bake) draws without its
  lightmap until it is rebaked. A scene with no direction pages draws non-directional
  beside a directional one; one with no shadowmask reads its `Mixed` lights unmasked.
- **A bake gathers every loaded scene and writes per scene**, as Unity bakes the
  loaded scenes together: `Lighting.BakeLightmaps()` traces every loaded scene's static
  geometry and lights, so a wall in one scene shadows and bounces onto a floor in the
  next, and writes each scene's pages into that scene's own `<scene>.lightmaps/` folder.
  Each scene's file keeps only its own pages, entries and channels, its pages counted
  from 0. Every loaded scene must have a file (errors otherwise). It runs in **edit
  mode**, where scenes load together (*Authoring several scenes* in `Scene.md`): there
  the bake also writes each loaded scene's lightmap entries into its file on disk (that
  field only: other unsaved edits stay unsaved), and a folder's old pages are removed
  only once its file names the new ones, so no file names a page that is gone; a file
  that cannot take them (one that cannot be rewritten field by field) keeps its old
  pages, with a warning to save that scene. To bake a streamed map piece by piece, in
  edit mode: load a piece and its neighbours, bake, save the piece, unload, move on.
  **During Play**, a bake with several scenes loaded is refused (nothing can be saved
  there): bake in edit mode. Generate Lighting, which also bakes probes and occlusion,
  stays one scene at a time (*One scene loaded*, above).
- **Shadowmask channels are assigned over every loaded scene's lights** at bake time
  (a directional light first, so it keeps one channel for the whole World). Scenes
  baked apart can give two overlapping `Mixed` lights across their border the same
  channel: on load, the later-loaded light loses only its channel and draws live, its
  static shadows cast in real time instead of read from its shadowmask, so nothing goes
  dark; a console warning names both. It loses the channel for that run only: a save
  writes the channel its own bake gave it back into its scene's file, so the scene
  opened alone still draws it shadowmasked. Bake the scenes loaded together to give it
  a channel again.

**Blender export.** The lightmap UV is the mesh's **second UV map**: add one in *Object Data
Properties → UV Maps*, unwrap it with no overlapping islands (*Lightmap Pack*, or *Smart
UV Project* with some island margin), keep the first map for textures, and export glTF 2.0
with *UVs* enabled — Blender writes the second map as `TEXCOORD_1`. Or skip all that and
tick the model's **Generate Lightmap UVs** (Unity's checkbox): rusty unwraps one at import.

### Occlusion culling

Unity's *Occlusion Culling* (#1714, part 2): Generate Lighting bakes, from the static
scene, which static meshes each cell of the level may see, and a camera with
`use_occlusion_culling` on (the default; `Camera.SetUseOcclusionCulling`, the Camera
card's *Occlusion Culling* box) skips the static meshes its cell cannot see. It changes
no pixel: a mesh it skips is one no ray from the camera's cell reaches.

- **What takes part.** rusty has one static flag, so a static mesh is both of Unity's
  `StaticEditorFlags`: an opaque one (no surface shader) is an **occluder and an
  occludee**; a Transparent, Cutout or custom-shader one, one in a `LODGroup`, one
  with a max draw distance or min screen size, and a light's gizmo are **occludees
  only** (what draws of them changes, or a view passes through them), and a
  `plant_sway` one is hidden only while its strength is 0: the bake sampled it at
  rest, and its top may lean out from behind a wall. A far picture (`impostor`) is sampled
  as its eight cards, and the drawn one stands up to 22.5° from the nearest of them. Dynamic,
  skinned, shadows-only and inactive meshes take no part and are always drawn.
- **Cells.** A uniform grid of 2 m cubes over the bounds of the static meshes it can
  cull, one cell of margin round them, coarser cubes past 16384 cells sampled (or 65536
  in all), up to 4 m (a Dust2-sized level, 200 × 200 m on two storeys, takes 3.9 m when
  every cell is sampled). A level that needs larger cells is **not occlusion-culled**:
  Generate Lighting's console line says so, and bakes no PVS; a larger world is
  loaded in pieces, each baking its own (*Per loaded scene*, below). A camera outside
  every cell culls nothing.
- **Per loaded scene** (#2505). Each loaded scene keeps its own PVS: an additive
  `Scene.Load` brings its `<scene>.occlusion` with it, and Generate Lighting and Bake
  Occlusion bake the active scene's alone, its grid over that scene's static meshes,
  occluded by them only. A scene's PVS hides only that scene's own objects, from
  cameras in its own cells: a camera outside its grid culls nothing of it, and
  another scene's objects are never hidden by it (the GPU's Hi-Z test,
  *GPU occlusion culling*, culls across scenes). So loading or unloading a neighbour
  never makes a scene's PVS wrong or switches it off; an interior keeps its PVS
  however the world around it streams. A PVS spanning scenes (a piece's walls hiding
  a neighbour's objects) is not built.
- **Which cells are sampled** (#2328, as Unreal places its precomputed-visibility
  cells): only those a camera can be in. A cell is *standable* when it reaches the
  air within the **play height** over a walkable floor, the floor reaching out to
  the walls by the navmesh's agent radius (the walkable surface stops short of them
  by it), so a player against a wall stands in a sampled cell. The play height comes
  from the scene's navmesh settings: `agentHeight` plus the larger of `jumpHeight`
  and 1 m (`JUMP_ALLOWANCE`), never under 3 m (`MIN_PLAY_HEIGHT`: a navmesh baked
  for a small agent still has a camera riding the player, or over their shoulder),
  3 m with the defaults. The cell holding a shadow-casting point, spot or area light
  is sampled too, since its shadows cull by that cell's row; so is the cell of every
  `Camera` in the scene, active or not (a fixed, overhead or cutscene camera above
  the play height keeps its PVS; one moved within its cell keeps the bake, to
  another cell re-bakes it); and so is the ring of cells round each, which the
  dilation (below) reads. The floor is the scene's navmesh, every walkable span,
  while it is baked and current for the scene (the editor keeps it so as you edit;
  one a scene edit has outdated is not read). A headless session's edit frame does
  not sync the navmesh as the editor does: there call `Navigation.Bake()` before
  `Lighting.Generate()` to sample only where a camera can be. With
  none, every cell is sampled, as before this existed, and the console line says
  `no fresh navmesh: every cell sampled; bake the navmesh to sample only where a
  camera can be`. No floor is guessed from the colliders: a guess that missed a
  storey or a building's inside would cull less there than sampling every cell. A
  navmesh that marks no cell of the grid falls back to every cell too, with a
  console warning, and its console line says `the navmesh marks no cell where a
  camera can be: every cell sampled; re-bake the navmesh over the level`; one that covers a small share of the level is still used,
  its share in the bake report's `floorCoverage`, so a partial navmesh shows. Every other cell (the air under a high roof, over a courtyard, under the
  ground floor) **sees every object**: a camera there, a spectator or a camera a
  script moves above the play height, is culled by nothing from the PVS, as outside the
  grid, and the GPU's Hi-Z test still culls. A standable cell keeps exactly what it
  would with every cell sampled. A light a script moves at runtime into an unsampled
  cell culls no shadow caster by the PVS there. Unity's authored Occlusion Areas, the
  developer's override of the play height, are not built yet. Each cell keeps what any
  point in it may see: rays from seeded points to points on each mesh. A cell larger
  than 2 m is sampled as 2 m cubes, six points each, so the eye's density is the same
  at every cell size. The points on a mesh are its extremes and a lattice laid on its
  triangles at most 1 m apart, kept at one per half-metre cube of space, so their
  count follows the mesh's surface area, not its triangles (a 2000-triangle prop gets
  about the points a box of its size does), and a long wall seen through a doorway is
  aimed at wherever the doorway shows it. A point on a one-sided triangle that faces
  away from a sampled cube is skipped. Most rays are never cast (#1714, part 3): an
  occluder face that hides a group of meshes, a mesh, or some of its points from a
  cube or from one of its points proves their rays stopped, and the faces on one
  plane that draw the same side count as one (Unity's occluder fusion, for coplanar
  faces): a floor of tiles, a wall built of pieces with its doorways left open. A
  seam fuses where it falls on the quarter-metre grid of world units, as a modular
  level's do; a slit between two faces is seen through however thin, down to float
  noise, and faces fuse only at one depth (to float noise), never a millimetre
  apart. The faces' triangles fuse whatever their order or triangulation (#1981):
  edges two faces share corner for corner join them. So a wall tessellated into
  triangles that share their vertices, as an exporter writes one mesh (a shared
  corner the same position, bit for bit, once in world space), hides what a box
  does, short of its edges: there it fuses to the quarter-metre texel, where a
  box's whole face is proved exactly. An edge welded only to float noise, or a
  T-junction, is left a seam, which fuses less and is never wrong.
  Each cube tries first the faces that last stopped one of its rays.
  These proofs are exact, so they change how fast a cell bakes, not what it keeps.
  Every cell
  then also takes its 26 neighbours' sets, and cells that see the same set share one
  row. The bake is a pure function of the scene and a fixed seed: the same bytes at
  any thread count.
- **What it can miss, and what it never culls.** A gap that shows less than about a
  metre of a mesh may hide it (points are sampled, not every ray), at every cell size
  the grid allows. A mesh too large to sample (over 4096 points, about 4000 m² of
  surface: both sides of a 600 m wall 3 m high) or with a vertex or a transform that is
  not finite is never culled: it is kept in sight of every cell, lays no cell (a
  ground slab never coarsens the grid), and Generate Lighting's console line and
  `occlusionNeverCulled` count it.
- **Cost** (release build, 4 threads, primitive levels of 10 m rooms on two
  storeys, a doorway in every wall, two crates and a 1150-triangle sphere in each):
  the bench at Kolvik's size (5 × 5 rooms, 397 static meshes, 4704 cells of 2 m) bakes
  in about 4–5 s into 277 KB; a Dust2-sized level (20 × 20 rooms, 6344 meshes, 14580
  cells of 3.9 m, each sampled as eight 2 m cubes) in about 12 minutes into 11.8 MB,
  with the process peaking under 0.6 GB, about what the occluders' BVH alone takes
  (part 2 took some 8 hours on that level). Fewer cores take longer in proportion.
  These figures sample every cell. What costs is the cells under the ground floor
  and across a storey's slab, where only many faces together hide what is past them;
  a level with a floor samples only the cells over it, and the bake report's
  `layerSeconds` says what each layer of the grid took.
  A level of imported meshes costs about what one of boxes does: a 6 × 6 town of
  tessellated one-mesh buildings on bumpy ground (5120 cells of 2 m) bakes at
  about 700 cells a second, its box-built twin at about 550 (#1981; it was 78
  before tessellated faces fused). Moved and scaled off round coordinates
  (6125 cells), the town bakes at about 560 cells a second against its twin's
  650, casting 2.2 times the rays: a tessellated wall fuses to the texel at its
  edges and openings, where a box's own face is proved exactly. A cell's cost grows with the meshes the level
  holds, slowly where they crowd (5.6 times the meshes, about half the rate) and
  about in proportion to the level's floor area.
  At runtime a camera costs one cell lookup, and each static mesh
  a map lookup and a bit test; a static mesh moved or edited re-checks that mesh alone.
- **Baked alone** by `Lighting.BakeOcclusion()` or the scene inspector's **"Bake
  Occlusion"** button beside Generate Lighting (#1958; Unity bakes occlusion from its
  own window): the same step on the open scene, written beside it, with no lightmap
  or probe touched and the scene file left as it is. Refused as Generate Lighting is:
  in Play, while the editor's bake runs, and for a scene never saved. A level whose
  full Generate takes most of an hour re-bakes its PVS in what *Cost* above says:
  seconds for the primitive bench at Kolvik's size, minutes for a Dust2-sized
  level. (Kolvik itself took 20 minutes before #1981; its time since is not yet
  measured.)
- **Kept when unchanged** (#2348): Generate Lighting re-bakes no PVS when nothing
  its bake reads changed since the PVS the scene holds was baked: the same static
  meshes, in the same order, each with the same fingerprint (*A bake older than the
  scene*, below) and occluder flag, baked by the same version of the bake, from the
  same sampled cells (#2328: the same floor source and play height, and the same
  cells over its floor and holding a camera or a shadow-casting light). A lamp moved
  (a shadow-casting one within its cell), a light's intensity changed or a probe
  added keeps it; a shadow-casting light or a camera moved to another cell, a changed
  agent or jump height, or a navmesh re-baked so a camera reaches other cells,
  re-bakes it. A kept PVS's file stays too,
  byte for byte: it is exactly what a re-bake would write (the bake is seeded). The
  kept PVS owns its file as a bake does: one another process wrote there since is
  overwritten with it, and the warning says so. The step then takes about the time to
  fingerprint the static meshes (no triangle is gathered); `Lighting.Generate()` logs
  `[Lighting] 9:41 occlusion unchanged, kept` as its step line, and the editor's
  Generate Lighting's summary line reads `Generated lighting: 3 lightmap(s), 12 light
  probe(s), 2 reflection probe(s), occlusion unchanged, kept; saved` (or `; save the
  scene to keep it` in place of `; saved` on a scene not yet saved). The
  `occlusion` bake report keeps the PVS's counts, its stages `skipped: unchanged` and
  then `write` (when the file is written beside the scene), and `Lighting.Generate()`
  returns the kept PVS's counts. The report's `settings` carry the bake's `version`,
  bumped whenever the bake would write other bytes for the same objects, so an engine
  update re-bakes. A scene
  with no PVS, one baked from anything else, or a level too large to cull bakes as
  before. **`Lighting.BakeOcclusion()` and the "Bake Occlusion" button always re-bake.**
- **Runs** as Generate Lighting's last step, after the lightmaps and probes are
  written into the scene, so a bake dropped or failed during it (the scene closed or
  reloaded, another opened) loses none of the lighting: in the editor on a worker
  thread, with its cells on the card's bar, so the editor and the MCP keep answering;
  `Lighting.Generate()` bakes it in line and logs `[Lighting] occlusion 62%
  (2260/3645 cells)` lines like the other steps.
- **Stored** beside the scene as `<scene>.occlusion` (a small binary file, written
  by the bake, and by a save only by the rule in
  [*Bake files and the scene save*](#bake-files-and-the-scene-save)). A file that
  is truncated or out of range is refused on load with a warning, and nothing is
  occlusion-culled, and the next save removes or rewrites it. A file another
  version of the bake wrote is refused by its version, read first: `<file> is an
  older occlusion bake (version 1, this build writes 2): nothing is
  occlusion-culled until it is re-baked (Generate Lighting or Bake Occlusion)`; a
  file from before the version field (whose first number is its object count) is
  told as `an occlusion bake from an older engine, which wrote no version`, however
  many objects it holds. One that is there but
  cannot be read (a permission) also culls nothing, with a warning, and the next save
  leaves it in place.
- **A bake older than the scene** never hides what is there: a static mesh moved,
  re-shaped (the bake hashes each mesh's triangles, corner by corner), given a
  material that occludes or faces differently (opaque or not, a surface shader, its
  Render Face), added to or taken out of a `LODGroup`, or made dynamic since is
  drawn, a mesh added since is drawn, and if an occluder changed so, or was removed
  or deactivated, nothing of that scene is occlusion-culled until the next Generate Lighting or
  Bake Occlusion. The console says so once, and again if an occluder changes after
  it said only meshes did. Only what the bake reads counts (#1958): a material
  renamed, and a re-export that stores the same triangles in another vertex order,
  keep the bake. The bake reads the live material library and the next load reads
  the file's, so a material a script defined in memory that the scene file lacks
  keeps the bake only when it reads as the default does (opaque, front faces); one
  that is two-sided, Cutout, transparent or has a surface shader does not. So
  `Lighting.Generate()`, `Lighting.BakeOcclusion()` and the editor's two buttons
  warn once, naming the keys, when the file lacks, or holds otherwise, a material
  the baked meshes draw: save the scene so its materials are written. A runtime `Scene.Load` that moves the level's
  ids out of a `DontDestroyOnLoad` entity's way moves the bake's with them.
- **Per camera.** Each perspective camera reads its own position's cell: the base
  camera, a stacked or viewmodel camera, a render-texture camera. An orthographic
  camera (a minimap) sees from a whole plane, not its eye, and a camera whose near
  plane is past 1 m (half a cell) clips walls away, so neither culls by occlusion.
  Reflection bakes cull nothing. A camera whose culling mask leaves out an occluder's layer sees past
  it, so it culls nothing by occlusion. A selected mesh the editor's outline rings is
  always drawn.
- **Per light** (#1714, part 4): a shadowed point or spot light reads the cell its
  own position stands in, and leaves out of its shadow maps the static casters that
  cell cannot see. The camera's view plays no part (a caster the camera cannot see
  may still cast into view). A caster hidden from the light is behind a wall the
  same map draws, so its shadow is the same without it, with the camera's caveat
  (*What it can miss*): a caster the light sees only through a gap showing less
  than about a metre of it may be left out, and lose its shadow through that gap.
  Unlike a camera's miss, which comes back as the camera moves, a still light's
  cached tile keeps it until the light moves or a static caster changes. So a light culls nothing by occlusion while a
  baked occluder casts no shadow (`Mesh` cast mode `Off`) or has no GPU buffers, when
  it is shadowmasked under `Shadowmask` (its walls are in the mask, not the map), or
  stands outside every cell; the sun's cascades never do. It pays where a light's
  map is drawn: a moving shadowed light (a carried flashlight, a swinging lamp) every
  frame, a still one when its static bake re-bakes.
- **See it** in the editor (Unity's *Visualization*): select a camera that culls by
  occlusion, and the Scene
  view outlines the cell it stands in (yellow) and every static mesh the bake hides
  from it (red). `make editor-capture ARGS="--select <camera>"` renders the same.
- **Measure** with `Debug.Stats().occlusion_culled` (per frame, summed over the
  camera views) and `shadow_occlusion_culled` (over the shadow views).

### GPU occlusion culling

Unity 6's *GPU Occlusion Culling* (#1963): with no bake, wherever the camera stands
(outside the baked cells, in the editor's Scene view far from the play area), a
camera with `use_occlusion_culling` on leaves undrawn the opaque meshes that what it
drew hides. The quality preset's `gpu_occlusion_culling` turns it `"On"`, `"Off"`, or, in every seeded
preset, leaves it to each camera (`"Auto"`, below; [`Graphics`](Graphics.md), *Quality*). It changes no pixel: a mesh it skips
is wholly behind depth the camera drew this frame.

- **Auto** (#3182). Each camera culls while that saves enough triangles, counted over its
  opaque passes (a camera with SSAO, SSIL or the surface cache draws each solid twice, once
  for its depth), or a large share of the camera's (#3190). It turns on at **1.5 million** saved
  a frame, or at **40%** of its triangles where that is at least 300,000. It turns off once it
  saves under **1 million** and also under **30%** (or under 240,000), so a camera at the edge does not flip. On the RTX 2060 and Ryzen 5 3400G the numbers come from,
  at 1080p, a city saved 5.3 million and 6 ms of GPU time, about 1.1 ms a million, where the
  cull costs the CPU 1.1 to 3 ms; a dense level saved 0.33 million, half of what it draws, and
  0.8 ms a frame; an indoor level saved 0.23 million, a quarter, and lost 0.2 to 1 ms.
  - **Off, it tries the cull for one frame**: on the second frame after a scene load, a new
    camera or a cut (`Camera.ResetHistory`), then at most every 120 frames, and only once the
    view or the triangles in it have changed since the last trial. A camera with under
    300,000 triangles to draw, or under 32 mesh entities' draws, never tries. A cut leaves a
    cull that is on as it is. One turned off for having too little in view (a glance at the
    sky) had no trial fail, so it tries again on the second frame with enough in view, without the wait.
  - **It reads counts, never time.** A frame's counts are read exactly three frames after it, so
    the same frames cull on a slow and a fast machine, and in two runs of one path.
  - **A switch changes no pixel**: on the frame it happens as on every other, the image is the
    one `"Off"` draws, two surfaces at exactly the same depth included.
  - **It decides per camera**: a viewmodel overlay or a render texture's camera answers for
    itself. `Debug.Stats().occlusion_cameras` says which culled, and why the others did not
    ([`Debug`](Debug.md)).
- **How.** Two phases per camera, the standard way: the meshes it drew last frame
  draw their depth first; that depth is reduced into a pyramid of farthest depths;
  every opaque mesh's bounds are tested against it on the GPU, at the pyramid level
  where its screen rect spans at most 2×2 texels; the camera's passes then draw the
  ones that passed. A mesh that came out from behind a wall this frame is drawn this
  frame. A mesh whose bounds cross the camera's near plane is always drawn.
- **Beside the bake.** The baked PVS (*Occlusion culling*, above) still runs first
  where it is usable, as Unity keeps Umbra next to the GPU Resident Drawer: what its
  row hides is never tested. Where the bake is missing, older than the scene, or the
  camera stands outside every cell, the GPU test alone culls.
- **What takes part.** Opaque and Cutout meshes, static or not; a skinned mesh is
  tested with its posed bounds. Only what the SSAO depth prepass draws hides
  anything: lit solids, a Cutout texel clipped, a custom shader's own cut or moved
  vertices. A Transparent mesh hides nothing and is always drawn, as are a mesh
  whose bounds aren't known yet, a mesh particle, a selected mesh the editor's
  outline rings, and a mesh whose custom shader cuts, scrolls or moves its
  vertices (`vertex_waves` swells rise out of the mesh's own bounds, so a water
  plane behind a low rim would vanish though its crests show; it still hides
  what is behind it, and so does a swaying tree).
- **Which cameras.** Each camera view, its own: the base camera, a stacked or
  viewmodel camera, a render-texture camera, the editor's Scene view. Unlike the
  bake, an orthographic camera and one whose near plane is far out cull too: the test
  reads the depth the camera drew, so a wall its near plane clips away hides
  nothing. Probe and reflection bakes, and a GPU without indirect first-instance
  draws, cull nothing this way. Nor, under `"On"`, does a camera whose cull would test fewer than 32 mesh
  entities this frame (a viewmodel camera drawing a gun), unless it draws a
  clustered mesh (*Per cluster*, below) with `gpu_cluster_culling` on: culling so
  few costs more than it could hide, so it draws them all, as with its
  `use_occlusion_culling` off. Under every setting, `"Off"` included, a camera that draws fewer
  than 32 opaque instances starts its forward pass from a depth prepass of them where depth
  priming runs, so overlapping arms and gun shade each pixel once. The cull's floor counts the mesh entities the cull tests
  (mesh particles, a vertex-moving material and an outlined object are never
  tested, so they do not count), not whether the camera is stacked, so an
  overlay showing the whole level still culls.
- **Cost.** Per camera, a depth-only draw of last frame's set, a compute reduction
  of the depth, and one compute test per opaque mesh; the draw calls stay the same
  (indirect). That first depth is kept: the depth prepass (SSAO's or SSIL's, or,
  with neither, the one that primes the forward pass where depth priming runs)
  then draws
  only the late set, what the test found visible that the first draw left out, so
  a still view pays for its depth once (#2336). The meshes still go through the CPU's frustum and size culls first.
- **Per cluster** (#1968), the culling half of UE5's Nanite: a static mesh of at
  least 4096 triangles is split at import into clusters of up to 124 triangles,
  each with its bounds and normal cone, kept with the model. After its whole mesh
  passed the test above, each cluster is tested on its own, by the frustum, by
  whether every triangle in it faces away, and by the same pyramid, and only the
  ones that pass are drawn: the half of a canopy or a building shell a wall hides
  is left out. A cluster crossing the near plane is always drawn; a two-sided or
  back-faced material, or a mirrored or non-uniformly scaled instance, takes no
  facing test; a skinned mesh is never split. A mesh whose custom shader moves
  its vertices is split and reordered at import like any other, but the instance
  test never judges it, so its clusters are never tested and it keeps one
  instanced draw; mesh particles likewise. It changes no pixel either. A
  camera drawing a split mesh culls by cluster however few entities it shows,
  past the instance floor of *Which cameras* above: one big shell gains by
  cluster whatever the count. It is its own switch, the
  preset's `gpu_cluster_culling` (off in every seeded preset), and does nothing
  on a camera `gpu_occlusion_culling` leaves off: a preset that wants it everywhere names both
  ([`Graphics`](Graphics.md), *Quality presets*). A split mesh is
  drawn once per instance, not instanced, so many copies of one big mesh cost a
  draw each; past a per-camera budget (8M indices) a batch is tested whole. Every split
  mesh resident in the session shares one cluster table and one index pool, each
  held under the GPU's storage-binding limit (128 MiB on most devices: about 33.5M
  indices or 2M clusters in all): the meshes of the scenes loaded now, since a load
  that replaces the scene releases the meshes only the scene before used. So the
  limit is on the total, not on one mesh: a mesh that would pass it logs `does not
  fit the cluster pool under the device's storage binding limit; it is drawn whole`
  and is culled only as a whole instance until a later load's release frees room,
  when it is leased again (the next upload of a mesh only a preview or a mesh
  particle draws). `Debug.Stats().cluster_pool_bytes` reads what is leased.
- **Measure** with `Debug.Stats().occlusion_cameras`, `hiz_tested`, `hiz_culled` and `hiz_late` (read
  back a frame or so late), and `cluster_tested` / `cluster_culled` for the clusters;
  `draw_calls` and `triangles` count what its passes drew, phase one's depth apart in
  `hiz_depth_triangles` and the per-instance draws of a clustered batch in
  `cluster_draws` (#2387). What it
  costs is `gpu_passes.occlusion` and, in a bench, its parts' rows
  (`gpu.occlusion.<part>`, `render.occlusion.<part>`, [`docs/testing.md`](../testing.md)).

### Bake reports

Every bake writes what it measured and what it found **beside the scene** (#1980), one
JSON file per kind: `<scene>.bake/lightmaps.json`, `probes.json`, `reflections.json`,
`occlusion.json`, `navmesh.json` ([`Navigation.md`](Navigation.md)) and `soundpaths.json`
([`Audio.md`](Audio.md#sound-paths)). The next bake of
that kind overwrites it, so two bakes compare by copying the file between them;
Generate Lighting writes the ones for the steps it ran. Only a bake writes one, never a
scene save; nothing reads them at runtime, and an export leaves the `.bake` folder
behind. A report that cannot be written is a console warning, never a failed bake. A bake
of an unsaved scene (`Lighting.Bake()` before the first save) writes none.
`Lighting.GetBakeReport(kind)` returns the file as a table, so a scenario can assert on a
bake: `assert(Lighting.GetBakeReport("occlusion").visibility.culledFraction >= 0.4)`.
A value the bake could not measure is `null` in the file and `nil` in the table. A report is
read as written, in authored coordinates, whatever the floating origin has shifted the World by.

Every report opens with the same fields:

| Field | What it holds |
|---|---|
| `kind` | the report's kind |
| `engine` | the engine commit that baked it (the one the project file records) |
| `timestamp` | when it was written, Unix seconds |
| `threads` | what the bake ran on: the CPU workers it used for `lightmaps` and `occlusion` (every core; `"gpu"` for lightmaps traced on one) and for `probes`, `1` for `navmesh` (one thread), `"gpu"` for `reflections` (a GPU capture) |
| `stages` | `{ name, seconds }` per stage, in order; `wallSeconds` is their total |
| `settings` | the settings the bake used |
| `inputFingerprint` | a hash of every input the bake read, hex: the same scene and settings give the same one, and a change to anything the bake reads (for the probes and reflections: the static geometry, its vertex colours, its materials' colours, emission and textures, the lights, ambient, sky, skybox, fog, the lightmaps and the lighting settings, and where each probe stands; for the reflections, also each probe's volume, blend, importance, projection, fallback flag and capture settings) gives another |
| `outputBytes` | the bytes it wrote (for the light probes, the SH they carry: their sidecar is written with the scene's lighting) |

Then each kind's own:

- **`lightmaps`:** `lightmapper` (`{ ran, adapter, why }`: `"GPU"` or `"CPU"`, the GPU's name
  or `nil`, and why that one), `maps`, `pageSize`, `pages` (`{ page, maps, occupancy }`, the share of
  the page's texels its maps cover), `meshes`, slowest first (`{ entity, name, page, size,
  texels, charts, seconds, texelsPerSecond, lightsInReach, requestedDensity,
  actualDensity }`: `seconds` is worker time over every thread, `nil` on the GPU, which traces every mesh at once, the densities are texels
  per metre asked for (texels per unit × Scale In Lightmap) and got), `zeroScaleInLightmap`
  (the meshes left out at Scale In Lightmap 0), `receiveLightProbes` (the meshes left
  out because their Receive Global Illumination is `LightProbes`), `denoise` (`{ charts, seconds,
  device, fallback }`, `nil` without OIDN: `device` is `"GPU"` or `"CPU"`, and `fallback`
  says why a GPU bake's denoise ran on the CPU, `nil` otherwise), `peakResidentMB` (the process's peak resident memory when the bake
  finished, `nil` where it cannot be read: in the editor it counts the editor's own)
  and `lights` (`{ index, kind, position, range, bakesDirect, texelsInReach }`).
  A light is in reach of a mesh when the mesh's bounds meet the sphere of its range (a
  directional light reaches every mesh): a spot light's cone is not read.
  `invalidTexels` (the backface texels the bake filled) is `nil`: only the tracer knows it.
- **`probes`:** `count`, `manual`, `bounds` (`{ min, max }`), `settings.samples` (the rays
  each probe traced), `sampling` (`"grid"`, trilinear, or `"nearest"`, the four nearest
  blended: there is no tetrahedral mesh, so no tetrahedra to count), `farObjects`
  (`{ count, list }`: the active dynamic drawn objects whose centre (as the renderer takes
  it: the mesh's local bounds under its world matrix, halved) is over
  8 m from the nearest probe, farthest first, each `{ entity, name, centre, nearest }`)
  and `fit` (*How well the probes fit*, below).
- **`reflections`:** `count`, `probes` (`{ index, position, shape, boxMin, boxMax,
  rotation, radius, resolution, importance, manual, bytes, seconds, overlaps }`, `shape`
  `"Box"` or `"Sphere"`, a box carrying `boxMin`, `boxMax` and `rotation` (a quaternion,
  `[x, y, z, w]`) and a sphere `radius`, `resolution` the face size the bake rendered at,
  `overlaps` the probes whose volume (the turned box or the sphere) this one's overlaps)
  and `picks`: **which
  probe each active drawn object reflects**, at its bounds' centre as the renderer takes
  it (the mesh's local bounds under its world matrix) (`{ entity, name, centre, probe, weight,
  second, secondWeight }`, `probe` `nil` for the sky). The picks rank the scene's whole
  set: a probe the memory budget leaves out at runtime is not skipped here.
  `fit` says how well they stand (*How well the probes fit*, below).
- **`occlusion`:** `cells`, `bakedCells` and `unbakedCells` (of them, the cells
  sampled and the cells left seeing every object), `floorSource` (`"navmesh"` or
  `"everywhere"`: where the bake found the floor, *Occlusion culling*),
  `navmeshMissed` (`true` when a current navmesh marked no cell of the grid, so
  every cell was sampled), `floorCoverage` (the share, 0 to 1, of the static meshes'
  footprint the navmesh's floor covers; `nil` when the bake had no floor, a kept one
  too), `settings.playHeight` (how far over the floor a camera can be, metres, from
  the navmesh settings; 0 with no floor), `cellSize`, `tooLarge`, `rows`, `dataBytes`,
  `objects`, `occluders`, `neverCulled`, `occluderTriangles`, `biggestOccluders`
  (`{ entity, name, triangles }`, at most 20) and `visibility`, taken over the cells a
  camera can be in (every cell when every cell was sampled; the air left seeing
  everything is not counted, so a level culls in these figures as a bake of every
  cell reports it): `cells` (how many it counts), `meanVisible` and `maxVisible`
  (objects such a cell sees), `culledFraction` (the share of the objects such a cell
  culls, on average), `alwaysVisible` (how many objects every such cell sees; the never
  culled are among them) and `alwaysVisibleNames` (at most 20). `neverCulled` is a count with no names of its own:
  which objects the bake could not sample is known only inside it. `cellSeconds` (`{ mean,
  max }`) is the time a cell took to sample, and `slowestCells` the 20 slowest, slowest
  first (ties to the lower cell): `{ cell, centre, seconds, visible }`, `cell` its index in
  the grid, `centre` its middle, `seconds` its time to the microsecond and `visible` the
  objects its PVS row sees. `layerSeconds` is each grid layer's time, bottom layer first:
  `{ layer, minY, maxY, cells, seconds, mean }`, the heights it spans and the sum and mean
  of its cells' times, so the air over a floor is costed apart from the floor's own. A cell
  runs on one worker, so its time is that worker's, read on
  the platform's clock: the sampling itself never reads one, and a timed bake writes the
  same PVS as an untimed one. All three are `nil` when no PVS was kept, or when the bake was
  not timed cell by cell, as for a PVS Generate Lighting kept unchanged, whose
  bake stage is `skipped: unchanged`.

**How well the probes fit.** The `probes` and `reflections` reports carry `fit`: numbers that
judge a level's probe placement, manual probes included, without looking at a picture. **Lower is
better in every one.** They come from the static drawn geometry and the probes alone, by the ray
tracing the CPU bakes use, with no seed, so the same scene gives the same numbers. What they
cost is the report's `fit level` stage (tracing the level and laying the points) and its `fit`
stage (judging the probes).

The probes are judged at fixed points, one a square metre of surface up to 8,192 surface points:
on the surfaces that face open air, and over each floor point two in the air, one at an actor's
eyes (1.6 m) and one somewhere up the air to the ceiling (under the sky, to 3 m over the level's
top). Open air is the air joined to a floor an actor could start on: the inside of a solid, the
space under the ground and the roof of a sealed building are left out. A mesh's closed surface is
a solid even where its material draws both faces (`"Both"`); an open
`"Both"` sheet is judged on both its sides.

| Field | What it holds |
|---|---|
| `reach` | `{ points, unreached, surfaces, air }`: how many points, the share of them (0 to 1) that **no fitting probe serves**, and that share of the surface points and of the air ones; `nil` with no such points. A **reflection** probe fits a point inside its volume (the turned box or the sphere, 0.1 m of slack). The **light** probes fit where at least half of the light blended there comes from probes that see the point and stand within 8 m |
| `error` | `{ median, p95, worst }` in metres, **over the points reached**; `nil` when none is |
| `throughWalls` | `reflections` only: `{ median, p95, worst }`, metres **a projected box's face passes a wall** that stands before it; `nil` with no projected box |

- **A reflection's `error`:** four mirrored rays a point. Each is traced from the point, and
  again from the probe's capture point in the direction the shader samples its cube (box
  projection, its fade and the blend of two probes included): the error is the distance between
  the two places met, so it counts the box, its turn and the capture point together. A probe with
  **no box projection**, and the scene's fallback probe (`Reflection.SetFallback`), which is drawn
  without it whatever its setting, samples the ray's own direction and is judged by the same
  distance: near zero for a far wall or the sky, metres in a room. No ray counts for more than 50 m; one
  where only one of the two meets the sky counts 50.
- **The light probes' `error`:** the distance to the nearest probe that sees the point.
- **Read `error` beside `unreached`:** a probe taken away can lower the error, since its points
  leave it. A box wrong on one side alone moves `p95` and `worst`, not the median.
- **Where they mislead:** a drawn object picks its probes once, at its bounds' centre, while the
  points pick each their own, so a large floor under several probes looks worse than `error` says.
  A pillar from floor to ceiling reads as a wall in `throughWalls` (a crate does not). A mapped
  Cutout stands solid. A room made of one closed box whose faces look outward, seen from inside
  through `"Both"`, reads as a solid and is not judged. Air sealed off from every floor with 1 m of room is never judged. Over a
  city the points are tens of metres apart: a small room's fault can fall between them.

A stage baked in the editor a step a frame (the reflection probes) counts the frames between its
steps too. Lists of "heaviest first" keep the top 20; the counts hold them all.

### Environment

The scene's sky and ambient light (#1612), Unity's `RenderSettings.skybox`,
`ambientLight`, `ambientIntensity` and `ambientMode` with its sky, equator and ground
colours (#1647), the panorama's exposure, rotation and tint, Unity's *Skybox/Panoramic*
(#3257), and the procedural sky's look (#1620),
Unity's *Skybox/Procedural* tint and ground with HDRP's *Cloud Layer* coverage and
opacity. They are the scene file's `skybox_path`, `skybox`, `ambient_color`,
`ambient_intensity`, `ambient` and `sky` blocks, the same fields the editor's **Scene
Settings** panel (the Inspector with nothing selected) edits, through the same
write: **save the scene** to keep a change. Unlike the bakes they are in every build,
so a game script can drive them too (a day cycle, a mood change); a change made
during Play goes back on Stop, as every scene edit does.

| Function | Signature | Returns |
|---|---|---|
| `Lighting.GetSkybox` | `()` | the panorama's path, `""` for the procedural sky |
| `Lighting.SetSkybox` | `(path, [{ fade = seconds }])` | — (*A sky that fades in*, below) |
| `Lighting.ApplySky` | `(sky, [light])` | — (*A baked sky*, below) |
| `Lighting.GetSkyboxExposure` | `()` | number |
| `Lighting.SetSkyboxExposure` | `(exposure)` | — |
| `Lighting.GetSkyboxRotation` | `()` | degrees, from `0` up to `360` |
| `Lighting.SetSkyboxRotation` | `(degrees)` | — |
| `Lighting.GetSkyboxTint` | `()` | `r, g, b` |
| `Lighting.SetSkyboxTint` | `(r, g, b)` | — |
| `Lighting.GetAmbientColor` | `()` | `r, g, b` |
| `Lighting.SetAmbientColor` | `(r, g, b)` | — |
| `Lighting.GetAmbientIntensity` | `()` | number |
| `Lighting.SetAmbientIntensity` | `(intensity)` | — |
| `Lighting.GetAmbientMode` | `()` | `"Color"`, `"Gradient"` or `"Skybox"` |
| `Lighting.SetAmbientMode` | `(mode)` | — (an unknown name errors) |
| `Lighting.GetAmbientSkyColor` | `()` | `r, g, b` |
| `Lighting.SetAmbientSkyColor` | `(r, g, b)` | — |
| `Lighting.GetAmbientEquatorColor` | `()` | `r, g, b` |
| `Lighting.SetAmbientEquatorColor` | `(r, g, b)` | — |
| `Lighting.GetAmbientGroundColor` | `()` | `r, g, b` |
| `Lighting.SetAmbientGroundColor` | `(r, g, b)` | — |
| `Lighting.GetSkyZenithColor` | `()` | `r, g, b`, or `nil` while it follows the ambient colour |
| `Lighting.SetSkyZenithColor` | `([r, g, b])` | — |
| `Lighting.GetSkyHorizonColor` | `()` | `r, g, b`, or `nil` while it follows the zenith |
| `Lighting.SetSkyHorizonColor` | `([r, g, b])` | — |
| `Lighting.GetSkyGroundColor` | `()` | `r, g, b`, or `nil` while it follows the zenith |
| `Lighting.SetSkyGroundColor` | `([r, g, b])` | — |
| `Lighting.GetCloudCoverage` | `()` | number, `0`–`1` |
| `Lighting.SetCloudCoverage` | `(coverage)` | — |
| `Lighting.GetCloudOpacity` | `()` | number, `0`–`1` |
| `Lighting.SetCloudOpacity` | `(opacity)` | — |

- **The skybox** is an equirectangular panorama image, its path written as the
  Scene Settings panel takes it (`"assets/textures/sky.png"`). Without a `fade` the next frame loads it and re-captures the
  sky's reflection cube from it, so reflections follow. `""` (or `nil`) goes back to
  the procedural sky (below). A path that loads
  nothing draws the renderer's fallback texture, as it would from the scene file.
  An `.hdr` or `.exr` ([`Assets`](Assets.md)) is linear radiance and keeps its full range on
  screen, in reflections and in the `"Skybox"` ambient (up to a cap, below), so its sun is far
  brighter than its clouds. An 8-bit image is sRGB, shown on screen as its bytes are, and holds
  nothing above 1.
- **The panorama's look**: every texel is multiplied by the **exposure** (default `1`, clamped
  to `≥ 0`; the editor's slider stops at Unity's `8`) and the **tint** (default white; Unity's
  neutral tint is mid grey, rusty's is white, linear RGB, each channel `≥ 0`). The **rotation**
  turns the sky about Y, in degrees, wrapped into `0`–`360`, counterclockwise seen from above as
  Unity's does and as a `Transform`'s yaw does: to keep a directional light on the sun drawn in
  the sky, add the same degrees to the light's yaw. A NaN or infinite value changes nothing. All three act
  on the sky drawn, what reflects it, the `"Skybox"` ambient and the bakes that read them, over HDR and
  8-bit images alike; the product is held at `65504`, the brightest a frame holds. A change
  re-captures the reflection cube once, so a script that turns the sky every frame re-captures
  it every frame; the ambient follows with no new projection of the image. **The procedural sky
  reads none of the three**, and a scene at the defaults leaves the `skybox` block out of its file.
- **The ambient colour** is linear RGB, each channel clamped to `≥ 0`; a colour with
  a NaN or infinite channel is refused and changes nothing. **The intensity** scales
  it, clamped to `≥ 0` (NaN or `math.huge` reads as 0; the editor's slider stops at
  `5`, a script may go past it). A new scene's colour is `0.45, 0.55, 0.70` and its
  intensity `0.42`; in `"Color"` mode the two together are the flat hemispherical
  ambient a surface takes where no baked probe or lightmap reaches. The procedural
  sky is tinted by the colour alone: the intensity dims or brightens what the ambient lights,
  never the sky itself, as Unity's `ambientIntensity` leaves the skybox. An active **Ambient**
  light entity, when the scene has one, overrides both (see [`Light`](Light.md)),
  and the mode below with them: it always lights as `Color`.
- **The ambient mode** is Unity's *Environment Lighting → Source*. `"Color"` is the
  hemisphere above: the colour on up-facing surfaces, fading to a
  quarter of it on down-facing ones. `"Gradient"` (Unity's `AmbientMode.Trilight`)
  takes three colours instead: **sky** on up-facing surfaces, **equator** on
  sideways ones and **ground** on down-facing ones, blended by how much a surface
  faces up or down. The intensity scales all three. The colours follow the ambient
  colour's rule (linear RGB, `≥ 0`, a NaN or infinite channel refused) and are kept
  in the other modes; their defaults are the default colour's hemisphere at its top,
  middle and bottom, so at default colours `"Color"` and `"Gradient"` light a scene
  the same. `"Skybox"` (Unity's `AmbientMode.Skybox`, the default, as in Unity)
  lights the scene from the sky itself: the panorama (`SetSkybox`) when
  one is set, else the procedural sky below, projected into three SH bands
  (Unity's *ambient probe*), so an HDRI's blue zenith and warm horizon light up-
  and sideways-facing surfaces with their own colours. The intensity scales it; the
  sky on screen stays as drawn. The projection is made once per change of the sky
  (a different panorama path, the panorama file or its import settings rewritten, a
  procedural setting) and never saved; a rewrite is seen as a texture's is: one the
  engine makes, or one the editor's file watch sees, while a shipped game re-reads
  nothing; a scripted ambient colour tinting the procedural sky re-projects
  nothing. A panorama lights with the radiance it is drawn
  with: an HDR one's as stored, an 8-bit (or 16-bit PNG) one's decoded from sRGB, unless its
  import settings turn `srgb` off. One that cannot be read lights as the procedural sky does.
  **A texel's luminance counts for at most `1000`** (`AMBIENT_TEXEL_CAP`), its hue kept, in the
  image's own units, before the exposure. A sun disc is a directional light's to cast: at full range
  it would light the scene a second time, and ring in the three bands. Under the cap a disc of the real
  sun's size (0.53° across) adds about `0.02` to a surface facing it, while whatever else a
  sky holds, where plain sky is near `1`, stays below the cap and lights at its value. The cap bounds a texel, not the disc: one drawn 5° across
  at `1000` or more still adds about `2`, so draw a sun small, or dimmer. A panorama authored in absolute units, its plain sky
  in the thousands, is flattened by the cap: scale its values down in the file, not with the exposure. A scene in `Skybox` mode
  with default gradient colours leaves the `ambient` block out of its file. Lightmaps and light probes, both Generate Lighting's (`Probe.Bake`)
  and the analytic fill (`Probe.BakeAnalytic`), bake from the same ambient, so an
  open lightmapped or probe-lit surface takes the light an unbaked one facing the
  same way does: exactly in `Color` mode, in `Skybox` mode while the sky's three
  SH bands stay non-negative, and in `Gradient` up to a slight smoothing at the
  horizon (the bakes carry three SH bands, as Unity's ambient probe does). A sky
  with one dominant bright region (a sun-white top over a black ground) rings below
  zero on the far side; the bakes clamp each ray at zero, so a baked surface turned
  away from that region comes out slightly brighter than an unbaked one, which
  clamps once (straight down under that sky: about `0.07` against `0`). As in Unity, light probes and lightmaps bake against this
  ambient, never against the sky the camera draws (#1668): in `Color` and
  `Gradient` the sky reaches surfaces only through reflections (reflection probes
  capture it), so a panorama scene lights its probes and lightmaps from the flat
  ambient, not from the HDRI; in `Skybox` the ambient *is* the sky's light, so the
  HDRI lights unbaked, lightmapped and probe-lit surfaces alike (#1675). But, as
  in Unity, **a changed mode or colour reaches baked surfaces only at the next
  Generate Lighting**: dynamic objects and unbaked surfaces show it at once.
- **The procedural sky** is drawn when no panorama is set: a ground → horizon →
  zenith gradient under a cloud layer. Each colour is linear RGB (channels clamped
  to `≥ 0`; a NaN or infinite channel is refused and changes nothing) and
  **optional**: unset (the default, or a setter called with no arguments) the
  zenith is the ambient colour, the horizon the zenith lifted 60% toward white,
  and the ground a quarter of the zenith, so a scripted ambient colour still tints
  them every frame. A set colour stays put whatever the ambient does.
  **Cloud coverage** (default `0.5`) runs from `0`, a clear sky, to `1`, overcast;
  **cloud opacity** (default `0.6`) from `0`, no clouds, to `1`, solid ones. Both
  clamp to `0`–`1`; NaN or `math.huge` changes nothing. The defaults draw the sky
  rusty has always drawn, and a scene at its defaults leaves the `sky` block out of
  its file. What a surface reflects follows: the sky's reflection cube is re-baked
  once per change, so a script that changes a setting every frame re-bakes every
  frame (the ambient colour never re-bakes it), and reflection-probe bakes capture
  the sky as drawn. In `Color` and `Gradient` mode the ambient a surface takes is
  the ambient colour (or the gradient's colours), not the sky's: the sky's colours
  light nothing, as Unity's skybox lights nothing in those modes. In `Skybox` mode
  they are the light (clouds included, by their average brightness).

### A sky that fades in

**`Lighting.SetSkybox(path, { fade = seconds })`** brings the new sky in over that many seconds in place
of a cut. The image is read off the main thread and the old sky stays until it is ready, so the
game does not stop for it. `GetSkybox` answers the new path from the call on.

- **All the sky feeds fades together**: the sky drawn, the `"Skybox"` ambient, what reflects the sky and
  the surface cache's rays that miss. Each sky's reflection cube is captured once and the two are
  mixed, so a fade costs a small pass a frame and no capture, unless the script changes the new
  sky's look every frame. A baked probe or lightmap keeps the light it was baked with, as with any change of sky.
- **Each sky keeps its own exposure, rotation and tint**, and a procedural one its colours and clouds. `SetSkyboxExposure`,
  `SetSkyboxRotation` and `SetSkyboxTint` set the new sky's from the call on, so **call `SetSkybox`
  first**, then set its look: a look set before the call lands on the old sky, at once.
- **It runs on game time**: slowed by `Time.SetTimeScale`, held by a pause.
- **A call during a fade starts from what is on screen**, with no jump. Up to four skies are drawn at once: a call
  that would need a fifth drops the faintest. The path already set starts no new fade.
- **With no `fade`, or `0`, it cuts**, during a fade too, and loads the image in the frame that draws it. Outside
  Play no time runs, so every call cuts. `""` fades to the procedural sky.
- **A file that is missing or no image keeps the old sky**, with one console warning, until another sky is set
  or something ends the fade (below), when the missing-texture sky is drawn; the same call may be made again once
  the file is there.
- **A scene load ends it** on the scene's own sky, an additive one included, so in a streamed world a
  piece that lands cuts to the new sky; so do Play, Stop and `Scene.SetActiveScene`. Nothing of a fade is saved.
- The old image leaves the video memory when the fade ends, unless something else draws it.

A NaN, infinite or negative `fade`, one that is no number, and any other option are errors, and change nothing.

A day cycle, its skies made ahead by `Texture.BakeSky`:

```lua no-run
local hours = {
    { at = 6, sky = "assets/textures/dawn.hdr", exposure = 1.2 },
    { at = 10, sky = "assets/textures/noon.hdr", exposure = 1.0 },
    { at = 18, sky = "assets/textures/dusk.hdr", exposure = 1.2 },
    { at = 21, sky = "assets/textures/night.hdr", exposure = 2.0 },
}
local SECONDS_AN_HOUR = 60
local clock, current = 6, nil

return {
    Update = function(id, dt)
        clock = (clock + dt / SECONDS_AN_HOUR) % 24
        local now = hours[#hours] -- before the first hour it is still night
        for _, h in ipairs(hours) do
            if clock >= h.at then now = h end
        end
        if now ~= current then
            -- the first sky of the game cuts in, the rest take half an hour
            Lighting.SetSkybox(now.sky, { fade = current and SECONDS_AN_HOUR / 2 or 0 })
            Lighting.SetSkyboxExposure(now.exposure)
            current = now
        end
    end,
}
```

### A baked sky

**`Lighting.ApplySky(sky, [light])`** puts a sky that `Texture.BakeSky` made in the scene,
with the table it returned ([`Texture`](Texture.md), *A sky from a place and a moment*), or
that table read back from JSON. It writes:

- the **skybox** (`sky.path`), and its **rotation**, to `0`: the panorama has its north in it;
- the **ambient mode**, to `"Skybox"`;
- the directional light's world **rotation**, **colour** and **intensity**, from `sky.sun` or
  `sky.moon`, whichever `sky.light` names.

The drawn sun adds a little to the ambient on top of that light, up to the cap above: at a clear
noon a white surface facing it takes about 0.03 more from a 4096 × 2048 sky and 0.05 from a 1440 × 720
one, where the light itself gives 0.45. `sun_disc = false` leaves it out. A drawn full moon stays under the
cap, so the ambient takes all its light a second time, softly: bake with `moon_disc = false` where
moonlit surfaces look too bright.

**Under a full cover** (`overcast`, `rain`, `storm`) the light's intensity is almost 0 and the ambient carries the scene,
soft and shadowless, as it is outdoors: at noon it is several times dimmer than a clear one, so raise the exposure rather than the light.

The skybox's exposure and tint, the ambient's intensity and the fog are left alone, and
each value stays an ordinary scene value, free to change afterwards. `light` is the entity to
turn; `nil`, as a lookup that misses answers, or one with no `Directional` light is an error,
and nothing changes. Left out, it is the
**brightest active directional light**, as Unity picks its sun (its colour's luminance times
its intensity; the first of equals), so name it where a scene has two: a sky after
sunset leaves the sun's at almost 0, and one with neither body up sets 0. With none, the rest is set and the console warns.
A scene whose lightmaps or probes are baked needs its lighting generated again, as after any
change to its sky or to a baked light (*Lightmaps*, *Out of date*).

```lua no-run
local sky = Texture.BakeSky({ latitude = 48.9, longitude = 2.4,
    datetime = "2026-10-04T18:45:00+02:00" }, "assets/textures/paris.hdr")
Lighting.ApplySky(sky, Scene.FindEntityByName("Sun"))
Lighting.SetSkyboxExposure(1.5) -- the light keeps its own intensity
local r, g, b = table.unpack(sky.horizon)
Graphics.SetFogColor(r, g, b)
Scene.Save()
```
