## `Editor` — **dev builds only**

Mirrors Unity's `EditorApplication.isPlaying` (#1360): enter and leave Play from a
script, the console or an agent, so a play-test needs no one to press Play (by
hand: the header's Play button, or **Ctrl+P**, which enters and
leaves Play from wherever the keyboard is, a text field or the Game view holding
the cursor included, as Unity's does). Registered
only under the `dev` Cargo feature, like [`Debug`](Debug.md); a shipped game (the
`player` build) has no `Editor` namespace. A **standalone** run in a dev build (a
dev-built `player`, the `play` harness) has no edit mode to switch to or from, as
Unity's `EditorApplication` doesn't exist in a player: there `EnterPlay` and
`ExitPlay` refuse, return `false` and warn in the console.

| Function | Signature | Returns |
|---|---|---|
| `Editor.EnterPlay` | `()` | `true` when it asked to enter Play; `false` (a no-op) when already playing or already asked to (by a script, or the Play button this frame), or in a standalone run. Errors while a background bake runs or is asked for (*Play*, below) |
| `Editor.ExitPlay` | `()` | `true` when it asked to leave Play; `false` (a no-op) in edit mode or when already asked to, or in a standalone run |
| `Editor.IsPlaying` | `()` | `true` while the world is in Play |
| `Editor.OpenDemo` | `(path)` | `true` when it asked the editor to open the demo at `path` on the Game view's timeline; `false` (a no-op, warned) outside the editor window |
| `Editor.SeekDemo` | `(tick)` | `true` when it asked the open demo's replay to go to `tick`; `false` outside the editor window |
| `Editor.PauseDemo` | `([paused])` | `true` when it asked to pause (default) or, with `false`, play the open demo; `false` outside the editor window |
| `Editor.DemoTick` | `()` | the open demo's current tick, or `nil` with none open |
| `Editor.DemoLength` | `()` | how many ticks the open demo holds, or `nil` with none open |
| `Editor.SetGizmo` | `(name, on)` | `true` when it set gizmo `name` (a Scene-view one, or the Game view's `"GameGizmos"` or `"Stats"`) on or off; `false` (a no-op, warned) for an unknown name or outside the editor window |
| `Editor.GetGizmo` | `(name)` | whether gizmo `name` is drawn; `nil` (warned) for an unknown name |
| `Editor.SetSceneViewMode` | `(name)` | — : the Scene view (the free view camera) draws debug view mode `name` from the next frame, Unity's *Draw Mode* menu ([`Camera.md`](Camera.md), *Debug view modes*). An unknown name is an error listing the names |
| `Editor.GetSceneViewMode` | `()` | the Scene view's view mode name, `"Shaded"` unless set |
| `Editor.InspectReflectionProbe` | `(index)` | — : makes reflection probe `index` (0-based, as `Reflection.*` counts) the inspected one, as opening its card in the scene inspector does: its card opens, any other closes, and the Scene view draws its volume (*Scene-view gizmos*). It holds until cleared, its card closed, probes removed (`Reflection.Remove`, `Reflection.Clear`, the card's **Remove**), Generate Lighting moving it, or the scene changing (a load; Stop puts back edit mode's). An index past the probes is an error (`no reflection probe <i>: the scene has <n>`), and nothing changes. `make editor-capture ARGS="--inspect-reflection-probe <i>"` does the same |
| `Editor.ClearInspectedReflectionProbe` | `()` | — : no reflection probe is inspected, as closing its card does |
| `Editor.InspectedReflectionProbe` | `()` | the inspected reflection probe's index, or `nil` |
| `Editor.SetGameViewSize` | `(width, height)` | `true` when it gave the Game view a fixed size of `width × height` pixels; `false` (a no-op, warned) for a side that is not a whole number from 1 to 8192 (NaN included), or outside the editor window; a missing or non-numeric argument is an error, as `SetGizmo`'s |
| `Editor.SetGameViewAspect` | `(width, height)` | `true` when it gave the Game view the largest `width:height` size inside its panel; `false` as `SetGameViewSize` |
| `Editor.SetGameViewLowResolution` | `(on)` | `true` when it set "1x on HiDPI" (Unity's *Low Resolution Aspect Ratios*) on or off; `false` (warned) outside the editor window |
| `Editor.ResetGameViewSize` | `()` | `true` when it put the Game view back to *Free Aspect* with "1x on HiDPI" off; `false` (warned) outside the editor window |
| `Editor.RestoreBackup` | `(backup)` | the scene's path, once it wrote the scene backup `backup` into its scene's file (*Scene backups*, below); then `Scene.Load` that path. Errors in Play, for a backup that does not parse (the scene's file is left alone), for a file outside a backup folder, and for a backup of a scene never saved (`Scene.Load` the backup, then `Scene.Save(path)`) |
| `Editor.DismissBackup` | `(backup)` | — : turns the scene backup `backup` down, and every older backup of its scene, so the next open no longer offers them (*Scene backups*, below); a newer one is offered again. Errors for a file outside a backup folder |
| `Editor.SetBackupPruning` | `(on)` | — : whether old scene backups are deleted (on by default), kept in `project.rusty` under `"backups": { "prune": … }` in the editor and the session |
| `Editor.GetBackupPruning` | `()` | whether old scene backups are deleted |
| `Editor.GetGameViewSize` | `()` | `{ mode, width, height, low_resolution }`: `mode` is `"Free"`, `"Aspect"` or `"Fixed"`, `width` and `height` the aspect's or the size's (absent for `"Free"`) |
| `Editor.SplitScene` | `(path, cell)` | the world manifest's path, once it cut the scene file at `path` on a 3D grid of `cell` (a number, or an `{x, y, z}` table, in metres) and wrote its pieces, base and manifest beside it (*Splitting a scene for streaming*, below). Errors for a missing or unreadable scene and for a cell not finite and positive on every axis, writing nothing |
| `Editor.BakeStandIns` | `(manifest, options?)` | how many stand-ins it wrote, once it baked each piece of the streamed world at `manifest` and listed them in it. `options` is `{budget, atlas}` (*Baking stand-ins*, below). Errors, writing nothing, for a manifest or piece that cannot be read and for an option out of range |
| `Editor.BakeImpostor` | `(id, name, options?)` | the id of the entity showing `id`'s far picture, once it drew the object from eight sides and added the picture as its `LODGroup`'s last level; `nil`, changing nothing, without a GPU or software adapter. `options` is `{height, atlas}` (*A far picture of an object*, below). Errors in Play, for an object that shows no mesh or a skinned one or whose `LODGroup`s are several under it, a name that is not letters, digits, `_` and `-`, and an option out of range |
| `Editor.BakeRayMesh` | `(id, name, options?)` | the id of the entity that names the shape, once it wrote a simple trunk and crown in `id`'s bounds for rays to hit in its place (*A shape for rays to hit*, below). `options` is `{fill}`. Errors in Play, for an object that shows no mesh or a skinned one or whose `LODGroup`s are several under it, a name that is not letters, digits, `_` and `-`, and an option out of range |

### Scene-view gizmos

Unity's Gizmos menu and `GizmoUtility.SetGizmoEnabled` (#1909): the toggles in the
Scene tab strip, beside **Scene** / **Game** (and the Game tab's one), from a script
or an agent. The same set
draws in the window and in `make editor-capture` (its `--gizmo <Name>=on|off`
flag, `docs/testing.md`).

| Name | Toggle | Draws | Default |
|---|---|---|---|
| `"UI"` | **UI** | the screen-space canvases over the scene, and the rect tool on them ([`ui.md`](../ui.md)) | on |
| `"LightProbes"` | **Light Probes** | a cross at each light probe, tinted by the light it baked | on |
| `"ReflectionProbes"` | **Reflection Probes** | each reflection probe's capture point (a mirror ball), and the parallax volume (its turned box or its sphere) of the inspected one, whose card is open in the scene inspector's **Reflection Probes** section (`Editor.InspectReflectionProbe`, above): a probe is no GameObject, so its open card is its selection, and Unity draws a probe's bounds on selection | on |
| `"Colliders"` | **Colliders** | every collider's real shape (box, sphere, capsule, cylinder, hull and mesh edges) in Unity's green, triggers paler; the **selected** object's colliders draw with it off too, as Unity's do (#1882) | off |
| `"NavMesh"` | **NavMesh** | the baked navmesh as translucent cyan over the floor: its polygons, each on its detail mesh (a tile an edit-mode rebake touched shows the polygons last built until it is rebuilt), holes where the agent radius erodes it; kept on the GPU in 32-cell tiles: a rebake (a dragged crate, a moving carving obstacle) re-uploads only the tiles it changed, and a full bake, an area-cost edit or a restored navmesh rebuilds it whole (#1910). Scene view only, as Unity's | off |
| `"GameGizmos"` | **Gizmos**, on the **Game** tab's strip | Unity's Game-view Gizmos: every collider and the `Debug.Draw*` lines over the game frame, through the main (base) camera of its stack (#1882) | off |
| `"Stats"` | **Stats**, on the **Game** tab's strip | Unity's Game-view Stats (#2205): over the image's top-right, the frame's FPS and frame ms, the sim's ms per tick, the renderer's CPU ms, the GPU ms (or, while its first times are still on their way, "not measured yet", and on an adapter without timestamps, that it has none), draw calls, triangles and the four heaviest `gpu_passes`: the table `Debug.Stats{ window = 60 }` returns ([`Debug.md`](Debug.md)). It folds that table only on frames it shows (the toggle on and the Game tab open), so closed or behind the Scene tab it folds nothing; the frames are recorded either way. Without the `dev` layer only the FPS and frame ms show | off |

- Names are exact (case-sensitive). The set lasts the editor session, as Unity's
  does per user; a new editor starts from the defaults above.
- A set takes effect at the next frame, as the toggle's click does, and
  `Editor.GetGizmo` reads it back at once.
- A **selected** Area light draws its rectangle and an arrow out of its lit
  face, whatever the toggles, as Unity shows a light's shape on selection: the
  selected GameObject's and every descendant's, as Unity draws a selected
  object's children's gizmos (a lamp's root selected shows its panel); any other
  draws nothing. The `Debug.DrawLine` / `Debug.DrawRay` lines
  ([`Debug.md`](Debug.md)) always draw.
- `"GameGizmos"` is the Game view's own **Gizmos** toggle, as Unity's is: it draws
  what `Harness.Screenshot(path, { gizmos = true })` draws, and
  `make editor-capture ARGS="--game --gizmo GameGizmos=on"` captures it. Not while
  TAA upscales the view (a render scale below 1 with TAA on): the console says so
  once.

```lua
Editor.SetGizmo("NavMesh", true)
Editor.GetGizmo("LightProbes")   -- true
```

### The Game view's size

Unity's Game view resolution menu (#2207): the dropdown on the **Game** tab's strip,
after **Gizmos** and **Stats**, from a script or an agent. It picks what the Game view
renders and lays out at:

| Choice | Size |
|---|---|
| *Free Aspect* (the default) | the panel's own physical pixels, as before |
| `16:9`, `16:10`, `4:3` (`SetGameViewAspect`) | the largest size of that ratio inside the panel |
| `1920x1080`, `1280x720` (`SetGameViewSize`) | exactly that, whatever the panel |
| a custom size or aspect a script set | listed in the dropdown while it is the choice |
| **1x on HiDPI**, a checkbox in the dropdown | *Free Aspect* and the aspects sized by the panel's points instead of its pixels: a Retina panel shows the game at the 1x density. A fixed size stays fixed |

- **One size, read by everything.** Anything but *Free Aspect* draws the frame
  letterboxed in the panel (black bars) and scaled to fit, as a demo replay is. The
  scene's render targets (times the render scale), the post chain, TAA's output,
  `UI.GetScreenSize` and the UI layout, `Input.GetMousePosition` and
  `Camera.MouseRay` all use the Game view's size, so a click on the letterboxed
  image lands where it is drawn, and a click on a bar is outside the screen.
- **A fixed size is a pixel count**: `Video.GetDisplayScale` reads `1` for it (a
  game pixel is whatever the letterbox makes it on the panel, not the window's
  density), and so it does with **1x on HiDPI** on. A `"match_display"` render
  scale then renders natively at that size: `1920x1080` on a Retina panel runs the
  scene at 1920x1080, not at half of it.
- **The editor's, not the project's**: the setting lasts the editor session, as
  Unity's per-user Game view does, and nothing is saved. A demo open on the
  timeline replays on the size it recorded; the dropdown waits until it closes.
- `Editor.GetGameViewSize` reads a set back at once; the window takes it at its
  next frame boundary and draws at it on the frame after, so a script reads the new
  `UI.GetScreenSize` a frame or two later.
- **The Scene view renders as before**, at its own panel. Its **UI** overlay (and
  the rect tool on it) lays the screen canvases out at the Game view's size, as
  Unity draws the canvas at the Game view's resolution: boxed in the Scene image at
  that aspect ratio, so an element anchored to an edge is drawn and dragged where
  the game shows it. A canvas backdrop blur in that box samples the whole Scene
  image, not the box.
- `make editor-capture ARGS="--game --game-view 16:9"` captures it
  (`docs/testing.md`).

```lua
Editor.SetGameViewSize(1920, 1080)
local view = Editor.GetGameViewSize()  -- view.mode == "Fixed", view.width == 1920
UI.GetScreenSize()                       -- 1920, 1080 once the window has drawn it
Editor.ResetGameViewSize()               -- back to the panel
```

### Undo

There is no Undo: to take a change back, edit it back, or reload the saved scene (`Scene.Load`).

### The unsaved mark

The editor's title shows `*` once an edit-mode change
lands, whether a hand edit or an `eval` line made it. What writes nothing to an entity
or the scene's settings leaves it off: a fold, a selection, an Inspector widget set to
the value it shows, a Transform set to where it is. Any other write raises it, even one
that ends where it began (a slider dragged back, a name set to itself), as Unity marks a
scene dirty at any change. An edit in Play leaves it off. A bake that applied what the file could not
take (`Lighting.Generate` reading `saved = false`) raises it too, whoever ran it.
Only a save clears it: the editor's, or a script's `Scene.Save`, which writes the same
document and bake files; a save that fails, and anything that only looks (a card, a
status poll), leave it standing.

### Play

**The same transition as the Play/Stop button.** A call only *requests* it; the
engine takes the request at the next frame boundary, exactly as it takes the button.
So on the line that calls `Editor.EnterPlay()`, `Editor.IsPlaying()` is still `false`;
in the next reply's command it is `true`. That holds **per reply**: lines sent
together, before the first reply, can all run in one frame, before the transition.
Requests made in one frame do not stack: a later one replaces an earlier one, so
`EnterPlay()` then `ExitPlay()` in the same frame leaves edit mode as it was. Leaving Play restores the edit-mode snapshot, as
Stop does: edit-mode changes made before Play come back, play-mode ones are gone.
A gameplay script may call `Editor.ExitPlay()` too (Unity allows it); Play ends after
that frame.

**A bake refuses Play, and Play refuses a bake: whichever was asked for first wins**
(#2042). While the editor's Generate Lighting, Bake Occlusion or bake queue runs, or a
`Lighting.GenerateAsync()` or `GenerateScenesAsync()` waits to start it
(`Lighting.IsRunning()` reads `true`),
`Editor.EnterPlay()` errors with the line the greyed-out Play button's tooltip shows
(`Editor.EnterPlay: Baking lighting: 42% — Cancel the bake to play`); cancel the
bake or wait for `IsRunning()` to read `false` (a `GenerateAsync` not yet started
has no Cancel: its line says to wait). `Editor.OpenDemo` is the exception: it is not
refused, and the bake waits through the replay and resumes once the demo closes
([*The demo timeline*](#the-demo-timeline)). Once Play is asked for,
`Lighting.GenerateAsync()` errors instead. In one line the calls' order decides:
`Lighting.GenerateAsync(); Editor.EnterPlay()` refuses the `EnterPlay`
([`Lighting`](Lighting.md), *A bake and Play*).

**Globals do not survive the switch.** Each Play and each Stop builds a fresh Lua VM
([`index.md`](index.md#driving-a-headless-session)), so the command after the switch
runs in the new one: set what it needs again.

**The play-test loop** (the attached window and the headless session alike), one
command per reply:

```lua
Time.Pause()                 -- first: Play starts with no wall-clock frame
Editor.EnterPlay()           -- the next command runs in Play
Input.Press("W")             -- drive the game
Time.Step(30)                -- advance 30 fixed-dt frames
Debug.Snapshot()             -- read the result (or `snapshot` over MCP)
Editor.ExitPlay()            -- back to the authored scene
Time.Resume()                -- last: the next Play (the button too) runs live
```

Pause **before** entering: the window otherwise runs real-time frames between
`EnterPlay` and the first `Time.Step`, and the run stops being the same every time.
Paused, the window enters as the headless session and the harness do. A pause
outlives Stop, so **resume after** leaving, or the operator's next Play is frozen.

The headless session never advances on its own: after each command it runs one
paused frame, which takes a Play/Stop request and runs the steps `Time.Step` queued.
`Time.Step` needs `Time.Pause()` first there, as in the window. An error that frame
logs (a script's `Awake`/`Start`/`Update`, a Lua init failure) comes back with the
reply, as engine warnings do: `Editor.EnterPlay()` answers `true` for the request,
and the warnings say whether the scripts it started ran.

## Scene backups

Unity backs up the open scenes into `Temp/__Backupscenes/` on entering Play, and offers
them after a crash. rusty keeps a short history instead of one slot: the editor window
writes a backup of each open scene with unsaved edits **on entering Play** and **every
120 seconds** while a scene reads unsaved, each one a new file written atomically, never
over the scene. A save leaves them alone. Nothing is written at the moment of a crash:
the scene may be mid-change there. A headless session writes none. A backup holds the
bytes a save of the scene would write. With one scene open it costs the frame only what
changed since the last backup, except the first after opening it, or a
Stop, which reads the whole scene; with several loaded, each one with unsaved edits is
read whole, and after a Stop, a bake or Set Active Scene so is every
other, in every backup until the next save. The comparison with each scene's file, the
text and the write happen off the frame. A scene with no edit since it was opened or saved
gets no backup. One whose edits were all edited back, so it matches its file again, gets none
either, and its backups up to the last one this run took are no longer offered: restoring
one would bring the reverted edits back. A crash backup an earlier run left stays offered
while this run has taken none of that scene.

- **Where:** `cache/scene-backups/<scene>/<unix milliseconds>.scene` under the project
  root, `<scene>` being the scene's path with `/` written `%2F` and `%` written `%25`
  (`assets%2Fscenes%2Flevel.scene`), or `untitled-<unix milliseconds>` for a scene
  never saved, one folder per run of the editor or session. A backup
  holds the scene document only: its baked lighting, probes and navmesh stay in the
  scene's own sidecars.
- **Pruning:** a backup more than 2 days old is deleted when the next one is written
  and on opening the project, but a scene's 10 newest are always kept, so the backup
  the offer names is never deleted; each run's `untitled-…` folder counts as a scene
  of its own, and is removed whole once it is empty, or once its newest backup is
  more than 2 days old and no longer offered (saved or dismissed).
  `Editor.SetBackupPruning(false)` keeps them all.
- **The offer:** on opening a project, each scene's newest backup whose edit may be
  lost is offered: a dialog in the editor window (**Restore** or **Dismiss**), and a
  warning in the log naming the backup's path, which is what an agent session sees. A
  backup counts from when it was taken (its file name), so a save made while it was
  still being written holds its edit. The offer ends when the scene's file is saved
  after the backup was taken, when a scene never saved (or saved under another name)
  is saved with Save As or `Scene.Save(path)`, when a backup opened with `Scene.Load`
  (or restored in the dialog) is saved that way, which ends it, its older ones and the
  backups written since it was opened, or when the backup is dismissed. Saving this
  run's never-saved scene leaves an earlier run's untitled backups offered. A backup of
  a scene whose file is gone is offered until it is dismissed.
- **Restore** writes the backup into the scene's file and loads it, so the scene's
  sidecars are read as they were saved; from a script,
  `Scene.Load(Editor.RestoreBackup(path))`. A backup of a scene never saved opens
  unsaved, for a Save As. A backup that does not load leaves the open scene as it was
  and stays offered.
- **Dismiss**, or `Editor.DismissBackup(path)`, turns that backup and its older ones
  down; a newer one is offered again. Neither deletes a file.

```lua no-run
Scene.Load(Editor.RestoreBackup("cache/scene-backups/assets%2Fscenes%2Flevel.scene/1765500000000.scene"))
Editor.DismissBackup("cache/scene-backups/untitled-1765400000000/1765500000000.scene")
```

## The demo timeline

A demo (`saved/demos/*.demo`, [`docs/testing.md`](../testing.md) *Demos*) opens in
the **editor window** and plays on the Game view with a timeline: play/pause, a scrub
bar with the index's `Debug.Mark`s on it, the tick readout and a close button. The
calls above are those controls (Unity's Profiler/Timeline scrubbing a capture), and
take effect at the next frame, like `EnterPlay`; only the editor window has a
timeline, so a headless session or a standalone run refuses them. A `true` only
means the request was taken: a `SeekDemo` or `PauseDemo` with no demo open, or a
tick at or past the demo's length, is reported in the console at that frame and
changes nothing.

- `Editor.OpenDemo(path)` loads the demo's scene, replays it on the editor's world
  and stops on tick 0. Refused while Play is on (stop it first) and for a demo with
  no ticks or whose scene file is gone; the reason goes to the console. The edit
  scene you had (unsaved edits included) comes back on close.
- The replay plays at the speed it was recorded: each tick takes the `dt` it was
  recorded with (a 144 Hz recording plays at 144 ticks a second), and it holds on
  the last tick, where Play (the button or `Editor.PauseDemo(false)`) starts it
  over. Scrubbing back
  replays from the start (`Harness.SeekDemo`'s rule), so a drag over a long demo
  costs more the further back it goes.
- **Read-only.** The Game view takes none of the editor's input; the replay's recorded
  input is the only input. Edits made by hand in the Inspector or hierarchy during
  playback are not blocked and make the replay diverge, as in any Play.
- The Game view keeps the size the demo recorded (the UI lays out on it), drawn
  letterboxed in the panel; a demo recorded headless plays on its video resolution.
- **Your files are left alone.** The replay starts from the save data, settings,
  quality preset, seed and clock the demo recorded, but on a store bound to no file:
  nothing it does reaches `saved/storage.json`. Closing gives the editor back its
  own, as they were.
- Closing, by the timeline's button, by Stop or by quitting the editor, leaves the
  replay, puts the edit scene back and resumes recording Play sessions. There is no `CloseDemo`: it is
  `Editor.ExitPlay()`.

## Splitting a scene for streaming

`Editor.SplitScene(path, cell)` turns one authored scene into a streamed world: a base
scene that is always loaded, one piece per grid cell, and the world manifest
(`*.world.json`) naming them, the format the world streamer reads. It reads the scene's
**file**, not the open World, so save first; it works in edit mode and in Play alike.

```lua no-run
Editor.SplitScene("scenes/city.scene", 64)                       -- 64 m cubes
Editor.SplitScene("scenes/city.scene", { x = 64, y = 16, z = 64 }) -- floors of 16 m
-- "scenes/city.world.json"
```

- **Where each GameObject goes.** One with world bounds (its own `Mesh` or `Collider`)
  goes to the cell holding its bounds' centre; everything else (lights, cameras, script
  holders, empties) goes to the base, with the scene's navmesh, light and reflection
  probes. A cell with nothing in it writes no piece.
- **What loads right only in one file stays in one**, placed by its members' bounds
  together (the cell of their union's centre, or the base when none has bounds): a model
  instance whole, since a load rebuilds a model instance's missing parts and a piece holding
  only some would come back with them duplicated; a prefab instance whole, since a load
  re-applies its source only to the members the file holds under their root, so a member cut
  away from its root would stop following its source; an object with everything hung from
  its bones and below them, since the skeleton is rebuilt from its `Mesh`; and an object
  with an `Animator` with its whole hierarchy.
- **The hierarchy reads the same.** A file lacking an object's parent (or any ancestor)
  holds a copy of it as a *pivot*: the same name and transform, active and static state,
  and no component. The same ancestor may be a pivot in several pieces.
- **A piece's box** in the manifest is the union of its objects' world bounds, not the grid
  cell, so an object crossing a cell line is still inside its piece's box.
- **The files**, beside the source: `<scene>_base.scene`, `<scene>_<x>_<y>_<z>.scene`
  (signed cell indices: the cell from `(x·cell.x, y·cell.y, z·cell.z)` up) and
  `<scene>.world.json`. A split overwrites the files of an earlier one, and leaves an
  earlier one's pieces it no longer writes (another cell size) in place.
- The manifest it writes lists **no stand-ins**: a new cut needs a new bake
  (*Baking stand-ins*, below).
- Each piece keeps the scene's settings and only the library materials and meshes its
  objects use; the base keeps the whole library. Lightmaps and occlusion culling are not
  carried: generate lighting again on the streamed world. A reference between two files (a joint, an LOD
  group naming an object cut elsewhere, or held there only as a pivot) is not written, as
  across any two scenes, and the console warns once per reference.

### Baking stand-ins

A streamed world's far pieces are absent until it has
[stand-ins](Streaming.md#stand-ins). `Editor.BakeStandIns(manifest, options?)` bakes one for
each piece the manifest lists, saves it as `<piece>.scene.hlod` beside the piece and rewrites
the manifest to name it. The manifest's path is read as `Streaming.Open` reads it: absolute or
relative to the project root, with its files inside the project.

```lua no-run
Editor.SplitScene("assets/scenes/city.scene", 64)
Editor.BakeStandIns("assets/scenes/city.world.json")                          -- 128
Editor.BakeStandIns("assets/scenes/city.world.json", { budget = 0.05, atlas = 512 })
```

| Option | Default | What it is |
|---|---|---|
| `budget` | 0.02 | the share of a piece's triangles its stand-in keeps, 0 to 1, never under 12 |
| `atlas` | 256 | the atlas's side in texels, a whole number from 32 to 4096, rounded up to a power of two |

- **It reads the piece files**, not the open World, so save and cut first. It works in edit
  mode and in Play; a world already open keeps what it read at `Streaming.Open`.
- **Only Static objects are merged** ([`Scene.SetStatic`](Scene.md)): active, visible,
  unskinned meshes, an `LODGroup` at its finest level. What can move is absent from the far
  view. A piece that shows none gets no stand-in: no file, and no `stand_in` in the manifest.
- **It removes what no longer stands for anything**: the `.hlod` file of a listed piece that
  now shows nothing, and those of an earlier cut's cells (`<world>_<x>_<y>_<z>.scene.hlod`
  beside the manifest) that the manifest no longer lists.
- **A piece that cannot be read or baked fails the whole bake**, which leaves the world as it
  was. The same pieces and options give the same bytes.
- **Bake again after any change** to a piece or its materials: nothing notices a stale one.
- It runs on the calling thread and returns when done. A surface shader is drawn on a headless
  renderer; with no GPU or software adapter it bakes as its material's own colours, and the
  console says so.
- A world under `assets/` ships its stand-ins with `make export`.

## A far picture of an object

`Editor.BakeImpostor(id, name, options?)` draws an object from eight directions around it and
adds the pictures as the last level of its [`LODGroup`](LODGroup.md): far away, a tree is one
flat card that shows the side nearest to the camera. It returns the picture's entity, a child of
the entity with the `LODGroup`, named `Impostor`, or `nil`, changing nothing, without a GPU or software adapter.

```lua no-run
local oak = Scene.Instantiate("assets/models/oak.glb")
Editor.BakeImpostor(oak, "oak")                                  -- takes over under 10% of the screen
Editor.BakeImpostor(oak, "oak", { height = 0.15, atlas = 2048 }) -- again: replaces the first
Scene.SavePrefab(oak, "assets/prefabs/oak.prefab")               -- every copy shares the one picture
```

| Option | Default | What it is |
|---|---|---|
| `height` | the last level's threshold, or 0.1 where that is 0 | the screen height under which the picture shows, over 0 and at most the threshold of the level before the last |
| `atlas` | 1024 | the side in texels of the image holding all eight, a whole number from 128 to 4096, rounded up to a power of two |

- **What is drawn** is the group's finest level, or without an `LODGroup` every mesh under
  `id`, which then gets a group with them as its first level. An imported file's root has its group
  on a child (`oak.glb` with `Oak_LOD0` and `Oak_LOD1`): that one is used when it holds all the
  file shows. With several groups under `id`, or meshes beside one, it is refused: bake each
  group by its id. The object's own rotation and scale do not
  matter: the picture is taken upright, and follows the object. The picture's own level has
  threshold 0, so it is never culled by size; `LODGroup.SetLevelHeight` changes that, and
  `LODGroup.SetFadeMode(id, "CrossFade")` fades it in.
- **What it writes:** `assets/impostors/<name>.glb` (the card's mesh),
  `<name>_base_color.png` and `<name>_normal.png` beside it, the shader `impostor`
  ([`Shader`](Shader.md)) and the library material `<name>_impostor`. `make export` ships
  them. The same object and options give the same bytes on one adapter and driver.
- **It keeps** the base colour, the shape and the normals, so the sun's side is right at any
  hour. Metallic and roughness are one number each, averaged over what the pictures show, maps
  included. Specular and light through a leaf (`Material.SetTransmission`) are the object's
  materials' own numbers averaged by area, their maps left out. Emission, and what a surface
  shader does to the colour, are not kept.
- **It takes from the object's meshes** their layer, Static where all of them are, and Cast
  Shadows `Off` where most of their area has it. A `"ShadowsOnly"` mesh in the finest level is
  not in the picture, but the picture then casts for it, whatever the others have.
- **In baked light** it reads the light probes (its `receive_gi` is `"LightProbes"`), and
  Generate Lighting leaves it out of the lightmaps' rays: the object's own mesh stands for it.
  A copy you instantiate yourself has the default, `"Lightmaps"`; set it the same way on a static one.
- **It takes no shadow** (`receive_shadows` is off on its material): the card stands in the
  middle of the object, where the object's own shadow falls. It casts one, turned to face each light.
- **Its limits.** It shows the nearest of the eight pictures and does not blend between them, so
  it changes at once as the camera goes round. It stands upright: from straight above it is seen edge
  on, and under a light straight above its shadow is a line. It does not sway, unless its
  material wears a shader with `plant_sway` after `impostor`; baking again keeps that shader and its
  parameters, and writes the material's other fields anew.
- **Copies draw together** when they share the mesh and the material: place a prefab, or
  `Scene.Instantiate("assets/impostors/oak.glb::oak")` with `Material.Set(id, "oak_impostor")`.
- Edit mode only. An object with no visible mesh, or with a skinned one, is refused. Bake again
  after any change to the object: nothing notices a stale picture.

## A shape for rays to hit

The engine gives each mesh of a plant a shape by itself. Bake one for a tree that is no plant to it, for
another `fill`, or to have one shape for a tree of several meshes: what you bake wins.

`Editor.BakeRayMesh(id, name, options?)` makes a tree's *Ray mesh* ([`Mesh`](Mesh.md)) from the tree
itself: a round crown and a six-sided trunk, 92 triangles, in the average colour of its leaves. It
returns the entity it set it on.

```lua no-run
local oak = Scene.Instantiate("assets/models/oak.glb")
Editor.BakeRayMesh(oak, "oak")                    -- the crown at 0.85 of the leaves' size
Editor.BakeRayMesh(oak, "oak", { fill = 0.7 })    -- again: a sparser tree
Scene.SavePrefab(oak, "assets/prefabs/oak.prefab") -- every copy shares the one shape
```

- **What it reads** is the finest level of the object's `LODGroup`, or every mesh under `id`, as
  `Editor.BakeImpostor` does. Leaves are what a `Cutout` material draws and wood is the rest. The crown
  is an ellipsoid in the leaves' bounds, `fill` of them each way (over 0 and at most 1, default 0.85: light
  passes between the leaves). The trunk is as wide as the wood below the crown and ends inside it. With no
  `Cutout` material the crown stands for all of the object, and there is no trunk.
- **The colour** is the leaves' base colour averaged by area, over the texels their maps keep. What a
  surface shader does to it is not read. No GPU is needed.
- **It is set on** the first mesh that draws wood, else the first there is, and a shape an earlier bake
  set on another of the object's meshes (those of its `LODGroup`, or all under `id`) is taken off. One
  you named yourself stays. Outside an `LODGroup` the object's other meshes take `"None"`, so that the engine
  gives none of them a second shape; those that rays hit as they are still are.
- **It writes** `assets/ray_meshes/<name>.glb`, which `make export` ships. A copy placed by hand names it
  with `Mesh.SetRayMesh(id, "assets/ray_meshes/oak.glb::oak")` and takes `Mesh.SetRayMeshColor`.
- Edit mode only. Bake again after any change to the object: nothing notices a stale shape.
  When the bake picks another mesh than the last one did, make the copies again: theirs still name the
  shape on the old mesh.
