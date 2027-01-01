# Testing conventions

| Kind | Lives in | Run with |
|---|---|---|
| Unit tests | `#[cfg(test)] mod tests` in the same file | `cargo nextest run` |
| Integration tests | `tests/*.rs`, one binary rooted at `tests/main.rs` | `cargo nextest run` (or `cargo nextest run -E 'binary(integration)' <filter>`) |
| Doctests | `///` examples | `cargo test --doc` (nextest does not run them) |
| Harness scenarios | a project's `scenarios/*.lua` (dev-only); the engine's own in `tests/fixtures/project/scenarios/` | the headless `play` binary, `--project <dir>` |

## What a scenario can call

A scenario gets **the whole API** in `docs/api/`, read-write, through the same
registration the gameplay VM uses (`api::register`, #1384) — a Unity editor test
can call any runtime API, and a scenario that must not write the world simply
doesn't — plus the scenario-only `Harness` table (step, assert, log, stats,
screenshots, benches; `dev::bridge`). `Input`'s injection verbs (`Press`,
`MoveMouse`, `SetAxis`, …) are the API's own, so a scenario plays as the user.

It runs in a Lua VM of its own, beside the gameplay scripts' (which Play rebuilds
on its first tick), and steps the world between calls, never inside one. Six
things follow:

- `Scene.GetScript(id, name)` answers a live **handle** on the gameplay instance,
  not the table itself: `pc.vy` reads the field now, `pc.marker = {…}` writes it,
  both by value, copied Lua to Lua: integer keys, mixed tables, integers vs
  floats and `math.huge`/NaN all keep their type, and no gameplay metamethod
  runs. A function field reads as a proxy that **calls** the game script's
  function in the gameplay VM, at the current tick (#1580): `pc:Refill(30)` (the
  instance is `self`) or `pc.Add(2, 3)`, with arguments and returns copied the
  same way (a function or userdata argument is an error; one returned is an
  error raised after the call ran, so its side effects stand), and a game script
  error raised as the scenario's, with its traceback. That is how a test reaches
  a state (refill, give a weapon, start wave N) without playing there. Each read is a **copy**, so assign a
  whole field through the handle: `pc.marker.hits = 5` changes the scenario's
  copy only, while `local m = pc.marker; m.hits = 5; pc.marker = m` writes it.
  Fields are read raw, so one the instance inherits through its metatable (a
  class's method or default) reads `nil`, and the handle has no `==`, `#` or
  `pairs`. It is `nil` before Play loads the
  script, and errors once that instance is gone, even when a new one (a restarted
  Play) has the same entity id and script name: look it up again.
- `Damage.Apply` / `ApplyPoint` / `ApplyRadial` run **in the gameplay VM**
  (#1893), arguments and returns copied the same way, because the `OnTakeDamage`
  handlers they call synchronously live there: a scenario's shot reaches the game
  script's handler, and a handler's error is raised as the scenario's.
- `CharacterController.Move` runs in the gameplay VM the same way (#1879), so
  the move's `OnControllerColliderHit` handlers hear it. Before the first
  `Harness.Step` there is no gameplay VM: the scenario's own `Move` runs, moving
  the edit-mode controller unobstructed and calling no handler.
- A Lua function a scenario passes `Timer.Invoke` / `InvokeRepeating` /
  `StartCoroutine` or a tween's `on_complete` is refused with an error: it belongs
  to the scenario's VM, which the gameplay tick never calls. Drive time with
  `Harness.Step`; an invoke by *name* (`Timer.Invoke(id, "Fire", 1)`) resolves on
  the gameplay scripts and works.
- The world enters Play on the first `Harness.Step`, not before: a scenario's
  opening lines run in edit mode, which is when `Harness.AttachPlayerBot` swaps
  the Player's script. Entering Play clears the timers and restarts `Random`, so
  `Timer.Invoke` / `InvokeRepeating` / `StartCoroutine`, `Tween.To` / `Sequence`
  and `Random.SetSeed` are refused with an error until then: call
  `Harness.Step(1)` first.
- The scenario VM is built from the gameplay VM's sandbox (#1408): no `os` or
  `io` (write results through `Harness.*`), and `math.random` draws from (and
  `math.randomseed` reseeds) the world's one seeded `Random`, so a scenario's
  draws move the game's stream as `Random.*` calls do. `require`, `dofile` and
  `loadfile` are the gameplay VM's too (#1717): `require("lib.game")` searches
  the project's `assets/scripts`, then the engine's bundled scripts, then
  `package.path`; a relative `dofile` path is taken from the project root; a
  file outside the project still loads but warns once in the console. So a game
  script's `require`s of its shared modules resolve in a scenario as in Play.
  Only the file access is shared: the scenario VM's `print` is Lua's own and
  writes to the `play` process's stdout, not to the console log a gameplay
  script's `print` reaches.

**Asserting a clean run** (#2054). `Harness.Expect(cond, message)` records a
pass or fail in `results.json`; `Harness.Warnings([after])` returns the run's
console warnings and errors so far, oldest first, as `{ level = "warning" |
"error", text }` tables, skipping the first `after` (default 0). It reads the
console `console.log` is written from, engine warnings included (they join it
after every tick, and when `Warnings` is called), and keeps every one of the run,
past the 100 lines the console buffer holds; a repeat is one line, `text (×N)`, as
the console folds it. So a scenario ends with

```lua
local w = Harness.Warnings()
Harness.Expect(#w == 0, "no warnings: " .. (w[1] and w[1].text or "none"))
```

and one that provokes a warning on purpose counts first and reads past it
(`local n = #Harness.Warnings()` … `Harness.Warnings(n)`). Nothing fails a run on
a warning by itself: the scenario decides. `games/smoke` holds it.

**Hearing a run** (#1579). `Harness.RecordAudio([path])` starts recording the
game's final audio mix to a 48 kHz float WAV (`audio.wav` by default; a relative
`path` is under the run's output folder) and returns its path; `Harness.StopAudio()`
closes it and returns the path again, and `play --record-audio <path>` records the
whole run. The harness mixes offline, one fixed tick at a time, so the capture
needs no sound card and two runs of one scenario write byte-identical files; a
capture still running when the scenario ends is closed with the results. A run
started with `--record-audio` is already capturing, so the scenario's own
`Harness.RecordAudio()` errors (one capture at a time). Measure it
with `Sound.Level(path, { sections = seconds })`. What a capture taps and what going
offline changes: `docs/api/Audio.md`, *Capturing the mix*.

## Demos: every Play session, replayed (#1581)

A dev build records **every Play session** (the editor's Play, every `play` run,
the dev player) as a demo in the project's `saved/demos/<scene>-<UTC time>.demo`,
keeping the newest `demos.keep` (`project.rusty`, default 20; `0` records none).
Replay one headless, on the scene and settings it recorded:

```sh
cargo run --bin play --features dev -- --project <game> --demo <game>/saved/demos/<file>.demo [scenario.lua] <out_dir>
```

Without a scenario the whole demo plays; with one, the scenario drives it (its
`Harness.Step`s advance the replay), so screenshots, `Harness.Bench` and every
other harness verb work on a human's playtest. `results.json` says how the
replay went: `demo: replayed N of M ticks`, and an expectation `the demo replays
bit for bit` that fails at the first digest that differs, and fails a replay
that stopped before the demo's end (`stopped at tick N of M`) unless a scenario
stepped it there. **A scenario on a demo should only observe** (screenshots,
reads, `Harness.Bench`): a call that changes the world runs on top of the
recorded acts, and the replay diverges from there.
The digests are xxh3 (`core::hash::content`) since #1326: a demo recorded
before that no longer verifies, and is simply recorded again (*Backward
compatibility is not a concern*).

What a demo holds (`dev::demo`, the format in `dev/demo/format.rs`): the scene,
the engine commit, the seed, the project settings, the save data (`Storage`, the
player's options with it), `Time.timeScale`, `Time.paused` and the queued
`Time.Step`s Play started from, and a digest of the scene file and of the
project's `.lua` files, read right
before Play is entered (whether by a tick, a paused frame or `Editor.EnterPlay`),
the Game view size and the display scale (`Video.GetDisplayScale`, #1715) at
each change, and per tick the input the tick published
(`InputFrame`), as a delta from the tick before, and the tick's `dt`: the editor
and the dev player tick on the fixed tick in Play (#1877) and on wall-clock time
outside it, and the replay runs each tick on the `dt` it was recorded with. The
`Scene.LoadAsync` operations the tick read ready (#2123) are recorded with it too,
and the pending operation's progress where it moved: a window's load worker and GPU
warm-up decide both, so a replay reads the recorded progress and makes the
operations ready on the recorded tick, waiting for its own loader there if it is
behind. Everything else that reaches a playing world is
recorded as a **host act** before its tick: a console, MCP or command-channel
line (the one evaluator, `ScriptManager::eval`), a scenario's API calls with their
plain-data arguments, and the `Harness` verbs that change the world without a
tick (`Harness.AttachPlayerBot`, `Harness.LoadStress`). A call the scenario
runs in the gameplay VM (`Damage.*`, `CharacterController.Move`) replays in the
gameplay VM too, so the handlers it calls fire again; made before the game is up,
it replays as it was made (`Move` in the caller's own VM, `Damage.*` refused), by
the one rule both sides read (`dev::demo::forwards`, #1929). Acts made before Play is
entered (a scenario's set-up, a console line in edit mode) replay before
entering it, on an edit-mode runtime the replay brings up, acts made after it
after. `Editor.EnterPlay()` and `Editor.ExitPlay()` are not acts: the transition
they ask for is the demo's start and end. A demo still being written is never
pruned (its recorder holds a lock on the file). An act it cannot carry **taints** the demo from that tick: an edit made
by hand in the editor during Play (the Inspector, the hierarchy, a gizmo), a call
passing or returning a function or a userdata, a value written into a script or
passed to its function through a `Scene.GetScript` handle that is not plain data
(a function, a table with mixed keys), Play started on unsaved scene edits. The
handle itself is no taint: its field writes and function calls are recorded
(`ScriptRef.Set` / `ScriptRef.Call` in the file, `dev::demo::script_ref`, #2120)
and made again on the replay. The replay warns from there on.
Script and asset changes on disk wait for Stop (the editor's watch holds them
through Play), so they never reach a Play session. `play --size` and `--scene`
are refused with `--demo`: the replay plays the scene, the Game view size and the
display scale the demo recorded (the sim lays the UI out on the size, every frame
renders at it, and a `"match_display"` render scale resolves on the scale).

**Open one in the editor.** `Editor.OpenDemo(path)` ([`api/Editor.md`](api/Editor.md),
*The demo timeline*) plays a demo on the Game view with a timeline: play/pause,
scrub by tick (the same seek as `Harness.SeekDemo`) and the index's marks on the bar.

**Bit for bit is checked, not promised.** Every 120 ticks, and once right before
Stop (or when a `play` run ends), the demo stores a digest of the world: every
entity's id, name, active flag and transform, every rigidbody's velocities, the
play frame, `Time.time` and where `Random` stands, hashed straight from the
world. Script state (a Lua table's fields) is not in it: a script that diverges
shows once it moves something. The replay compares each digest and reports the
first that differs, with the last tick that still matched; a demo shorter than
120 ticks is still checked by its end digest. A demo recorded on another engine
commit, or on a project whose scene file or scripts changed since, warns and
replays anyway. A replay streams the file from disk, so an hour
of play costs no memory; an hour of steady mouse-look writes about 10 MB, and idle
ticks write nothing.

### Finding a moment (#1597)

While it records, a demo also writes an **index**: lines of their own beside the
tick lines (`{"at":t,…}`), read by a search and skipped by a replay. Every 15
ticks (four times a second) it samples the active camera's position (a NaN or
infinite one is skipped), and at the tick it happened it lists what the engine
knows: an entity spawned or destroyed (its id and name), a scene loaded
(`Scene.Load`; the entities that come and go with the load are not listed one by
one), Play entered, paused, resumed and stopped (Stop, and whatever came after
the last tick, at the last tick), and every console line (`Debug.Log`, warnings,
errors, the engine's own; a line repeated tick after tick, which the console
folds into one `line (×N)`, is listed at every tick it came). An index line that
does not read back costs only itself: the demo warns once and replays. A game fact the
engine can't know (health, the active weapon, "took damage") the game marks
itself with **`Debug.Mark(label [, value])`** (`docs/api/Debug.md`): stored at its
tick, a no-op when no demo records. An hour of play adds well under a megabyte of
camera samples; marks and console lines cost what the game writes.

A scenario on a demo searches it with **`Harness.FindInDemo(query)`**, which
returns the matching ticks in order, each once, read from the file without
replaying anything. A query holds exactly one of:

| Query | Matches |
|---|---|
| `{ mark = "took_damage" }` | a `Debug.Mark` with that label (the whole label) |
| `{ log = "Enemy" }` | a console line holding that text |
| `{ event = "destroyed" }` | an event: `"spawned"`, `"destroyed"`, `"scene"` or `"play"` |
| `{ inside = { min = {x, y, z}, max = {x, y, z} } }` | a camera sample inside the box, edges included |

**`Harness.SeekDemo(tick)`** replays up to and including `tick`, so the world
stands as that tick left it: the recorded input and `dt`, the digests checked on
the way, nothing drawn. A tick already behind the replay, or any tick once the
scenario has stepped past the demo's end, restarts it from the demo's start
state (Play is left, the scene, camera, clock and input go back as the replay
found them, a quit the game asked for is forgotten, and the demo is prepared
again), then replays forward: the same state, bit for bit, as a straight
replay. A tick past the demo's end, or a run on no demo, is an error; so is a
demo file gone since the run began, which leaves the run where it stood.
**`Harness.DemoPath()`** answers the replayed demo's full path (`nil` on no
demo). A worked example, on a playtest where the
player took damage:

```lua no-run
-- play --demo saved/demos/main-20261030-101500.demo scenarios/look.lua out/
local hits = Harness.FindInDemo({ mark = "took_damage" })
Harness.Log("hit at ticks " .. table.concat(hits, ", "))
Harness.SeekDemo(hits[1])                  -- the world as the first hit left it
Harness.Screenshot("out/first_hit.png")
Harness.Bench(120)                         -- and how the next two seconds run
```

### Cutting a scenario (#1597)

**`Harness.CutDemo(from, to, path)`** writes a scenario that reproduces ticks
`from` to `to` of the demo the run replays, so a bug found in a playtest becomes
a regression test. It copies no world state: the scenario runs on the **same
demo**, which it names by its full path in its header and checks it runs on,
seeks to the tick before `from`, steps the range on the recorded input, and ends
with an assert stub to fill in:

```lua no-run
-- Ticks 130 to 250 of the demo /game/saved/demos/main-20261030-101500.demo (Harness.CutDemo).
-- It runs on that demo, which must stay where it is:
--   play --demo /game/saved/demos/main-20261030-101500.demo <this file> <out_dir>
assert(Harness.DemoPath() == "/game/saved/demos/main-20261030-101500.demo", "not on its demo: play --demo " .. "/game/saved/demos/main-20261030-101500.demo")
Harness.SeekDemo(129)  -- the demo up to tick 130
Harness.Step(121)  -- ticks 130 to 250, on their recorded input
Harness.Expect(true, "TODO: what should hold at tick 250")
```

Run it with `play --demo <that demo> <scenario> <out_dir>`; its results say
whether the range replayed bit for bit (`the demo replays bit for bit as far as
the scenario stepped it`). `saved/` is git-ignored and pruned to `demos.keep`, so
a cut kept as a test needs its demo moved beside it (and the path in its header,
its check and its command changed to match).

## Rules
- Test and fixture files are capped at **150 lines** by the size gate
  (`tools/lint`), except a `<x>_tests.rs` sibling of `<x>.rs` (or of a `<x>/`
  module directory), which shares the 300-line source cap; keep them focused. Prefer small unit modules over one large
  test file.
- The sim must stay deterministic (fixed timestep, seeded RNG, no wall-clock in the
  tick) so harness/scenario tests are reproducible.
- A bake (a Snyder texture, a capture) is byte-identical **on one machine**, not
  across architectures: `f32` transcendentals come from each machine's libm, so
  aarch64 and x86_64 differ in the last bits (#1487). A test compares two
  bakes made on the same machine, never a bake against a committed hash or pixel bytes.
- Two renders of the same scene with the same renderer are byte-identical on **every**
  adapter, Metal included, so a GPU test compares them exactly, with no tolerance.
  When Metal disagrees with itself (a level on a few silhouette pixels), a shader is
  reading something undefined: #1525 was SSR taking `dpdx`/`dpdy` inside a per-pixel
  branch, which lavapipe hides and Metal does not.
- CI (`.github/workflows/ci.yml`) and `make test` run the engine suite with
  **cargo-nextest** plus `cargo test --doc`, both feature sets; the lint xtask keeps
  plain `cargo test`. On Linux, `build-test` is a matrix of seven parallel jobs
  (#2264): `build-test (default, 1/1)` runs the default suite (all but the GPU group,
  which the `dev` suite runs: *Which suite runs the GPU tests*), and `build-test (dev,
  1/6)` to `(dev, 6/6)` split the `dev` one with nextest's `--partition count:k/6`;
  each prints its twenty slowest tests (step *Slowest tests*, read from the shard's own `junit.xml`), and each runs the GPU and
  OIDN canaries again on its own runner (step *Canaries*), since a partition puts each
  canary in one shard only. Each feature set's first shard also runs its doctests, and
  the default entry the lint xtask's tests. A run of a pull request, a train or a push
  runs only the tests its diff can break, split over the same shards
  (`docs/linting.md`, *What the gates run*; a test is found by the names and paths it says,
  and by a Lua call like `Lighting.ApplySky(` in a string of its own, not of a `.lua` file
  it loads). CI runs on Linux only: its GPU tests run on
  lavapipe, and the real-GPU check is `make test-gpu` on the operator's desktop
  (*Which adapters a GPU tolerance holds on*). A job past three quarters of its
  `timeout-minutes` on `main` files an issue by itself (`ci_headroom.py`, `docs/linting.md`). See *The test runner* below.
- **Slow tests are read, not policed.** Each suite job's *Slowest tests* step prints the
  twenty slowest tests of its shard from `target/nextest/ci/junit.xml`
  (`.github/scripts/slowest_tests.py`): no comparison with `main`, no artifact. It
  informs, never gates; a test that needs the time says why in its PR, one that does
  not is trimmed against what it proves, still failing on the mutation it guards.
- A test never reads a developer's game project (#782). `Harness::new` runs in a
  workspace of its own, `<out_dir>/workspace`, seeded fresh from the test-fixture
  project's scripts and the bundled ones, and the scene's relative script paths
  resolve there; a test runs a scenario with `scenario::run_isolated`. The `play`
  binary is the one harness that runs a real project (`--project <dir>`, default
  `./project`; `Harness::in_user_workspace`): an agent play-tests its game, on the
  project's startup scene or `--scene <path>` (#1343). `Harness::new` builds the
  engine's default scene in memory instead, the fixture the engine's own tests use. Test code
  that names `in_user_workspace` or `scenario::run(` fails `make rules`
  (`test-user-workspace`, #980).
- **A run renders at a Game view size** (#1583): 1280x720 unless `play --size
  <W>x<H>` names another (`--size 2940x1388` for a Retina view). Every
  `Harness.Screenshot`, `Render` and `Bench` frame draws at it, with its targets, post
  effects and UI sized to it, and the sim lays its UI out on it as a window that size
  would. One shot can name its own size, as Unity's
  `ScreenCapture.CaptureScreenshot(path, superSize)` does:
  `Harness.Screenshot(path, { width = 2940, height = 1388 })`; the run keeps its size.
  Each side is a whole 1 to 8192 (`video::MAX_SIDE`), else an error.
- **A shot can show what the game cannot** (#1882): `Harness.Screenshot(path, {
  gizmos = true })` draws every collider's real shape (Unity's green, a trigger
  paler) and the `Debug.DrawLine` / `Debug.DrawRay` lines over the frame, as the
  editor's Game view **Gizmos** toggle does: the fastest way to see why a shot
  missed or a crate snagged. It takes a size too (`{ width =, height =, gizmos = }`).
  Without it a shot is the plain frame, byte for byte. A line drawn with no
  duration lasts one tick, so take the shot right after the step that drew it.
  The gizmos follow the main (base) camera, even under a viewmodel camera, and
  are left out while TAA upscales the view (a render scale below 1 with TAA on;
  the console says so once). The editor's Game view captures the same with
  `make editor-capture ARGS="--game --gizmo GameGizmos=on"`.
- **A shot after a camera jump needs a cut** (#2003): with TAA on, each shot blends
  into the history the shots before it left, and `Harness.Step` renders nothing, so
  a shot from a new spot ghosts the last one in. Call `Camera.ResetHistory()` after
  the jump, and add `{ settle = n }` (whole frames, 0 to 1024, default 0) for a
  converged image: the shot first draws `n` frames with no sim step, as `n`
  `Harness.Render()` calls would. It draws them only when they can change the
  image (#2092). When the shot's first frame reads no history
  (`Debug.Stats().history_passes` is `0`), that frame is the shot: one render
  whatever `n` is (two with `gizmos`), the same bytes a full settle writes. A frame
  reads history with TAA, SSIL, the surface cache, the volumetric fog or an authored effect on, with
  motion vectors recorded on a frame that is not a cut (whether or not the camera
  moved), with a render texture shown, or with a shadow tile resize still pending.
  It goes beside `width`, `height` and `gizmos`; `docs/api/Graphics.md`, *TAA*.
- **The test-fixture project** is `tests/fixtures/project/` (#829): the committed
  scenarios, the bot-player script and its `project.rusty`, opened like any other
  project — `cargo run --bin play --features dev -- --project tests/fixtures/project
  tests/fixtures/project/scenarios/smoke.lua out/`. What the engine seeds into it
  when opened is git-ignored. `play` opens a project without writing its
  `project.rusty`, so the fixture's recorded engine commit is stale by design; it
  records no count, so a run reads it as an engine upgrade and carries on without a
  warning (#853, #1319). In-process tests run with the checkout as their
  working directory, so anything they seed lands under the git-ignored `/assets/`.
  A test's own scripts go in that workspace too, attached by workspace-relative
  path, so its snapshot carries no machine path (#783).
- A test builds an engine struct through a constructor or `..Default::default()`,
  never a literal naming every field, unless every field is the point of the test:
  a new field then breaks only the tests that use it (#663; e.g.
  `TextureRecipe::new(res, nodes).with_seed(7)`). For the first-class components
  `make rules` holds it (`full-literal`, #976): build one from its default
  (`..CameraComponent::default()`, `..edit::authoring::default_light()`) or a
  constructor (`MeshComponent::new(primitive, vertices, indices)`), or say why every
  field is the point with `// lint: allow(full-literal) <why>`.

## Lifecycle matrix
A change that works on its own often breaks when it meets one of the engine's
lifecycle events: Play and Stop, a save and load, an additive scene beside the active
one, a floating-origin shift. A change that writes, restores or shifts state is
checked across all of them with `tests/lifecycle/` (dev builds), instead of a
hand-picked scenario or two:

```rust
crate::lifecycle::Matrix::new(|cell| {
    // Build the scene: `cell.scene()` directly, or `cell.run("Scene.CreateEntity('Box')")`.
})
.check("the Box keeps its layer", |cell| {
    // Read through `cell.scene()` or `cell.eval(line)`; `Err` says what it found.
    Ok(())
})
.holds();
```

- **What runs.** A fresh headless session (`dev::session::Session`, the one the MCP
  drives) per ordered pair of events: the setup, a save to the cell's own file, then
  the checks after the setup, after the first event and after the second. Every event
  alone and every ordered pair, the same event twice included, is a cell.
- **The events** are the rows of `lifecycle::events::EVENTS`: Play then Stop; Save
  then load the saved file (`"Single"`); an additive scene loaded then unloaded; a
  floating-origin shift during Play then Stop; the scene reloaded from disk with an
  unsaved edit thrown away. Each confirms what it can (Play began and stopped, the
  additive scene joined and left, the World shifted, the edit is gone), so a green
  cell is not an event that silently did nothing.
- **A failure names its cell and check**: `after Play, then Stop → Save, then load the
  saved file: Grunt is on layer 3: it is on 0`. `holds` panics listing every failed
  cell; `failures` returns them, for a test of the matrix itself
  (`lifecycle::catches`). A pair whose first event already failed is not run on, and
  a cell two pairs share is reported once.
- **State that only exists in Play** (the world streamer) is set up with
  `Matrix::during_play`, run inside every Play the events enter.
- **Name entities, don't hold ids**, in a check: read by name
  (`scene.find_entity_by_name`), as a load is free to renumber.
- **Adding an event** is a row in `EVENTS`, a name and a `fn(&mut Cell)` that drives
  it through the session's Lua (`Cell::run`, as the MCP sends a command) and returns
  `Err` when it did not happen; every matrix picks it up. Cells grow as the square of
  the rows, each a session that boots in milliseconds.

**What outlives an event, by row.** State the matrix cannot reach (a renderer's own, or an event
that is not in `EVENTS`) is a row here with the tests that hold it.

| State | A piece or an additive scene joins or leaves | Floating-origin shift | Play, Stop | `"Single"` load | Resize |
|---|---|---|---|---|---|
| the surface cache's patches | survive; what the piece lit follows (`rings::pieces`, `rings::life`) | move with the World (`rings::life`) | start over (`rings::life`) | start over (`rings::life`) | start over (`gpu::screen`) |
| its rays' tree, the moving objects' too | rebuilt once, that frame; a piece's mesh trees in its warm-up (`rings::pieces`) | placed again (`rings::life`) | kept with its scene (the matrix's red wall moves) | the new scene's | kept |
| the walls a patch knows of, and the patches of one cell | looked for again within 16 frames (`leaks::cover`, a crate that lands; `lab`'s `walls`, a door) | kept: they are distances from the patch | with the patches | with the patches | with the patches |
| SSIL's history beside the cache | kept | moves with the World | starts over with the patches (`pairing::turn`) | starts over | starts over |
| the kept LOD groups, and the sun's layers that hold static casters at the level shown | the groups listed again; the layers drawn again where a caster changed | placed again; drawn again | follow what moved | the new scene's | kept |
| a dissolving body's particles, their ring and its last `amount` (`render::passes::particles::gpu::dust::tests::life`) | a piece's or scene's bring and take theirs | the particles follow the World; the amount is kept | none after Stop; Play's first frame spawns nothing | none: the new scene's first frame spawns nothing | kept |
| particle lights (a flag on each live particle, `tests/particles/modules/lights_lifecycle.rs`) | a piece's or scene's particles bring and take theirs | follow the particles | none after Stop: the particles are dropped | none: the particles are dropped | kept |
| a sound's route, the kept search and the doors (`audio::occlusion::routes`, `tests/sound_routes/`) | kept where they miss it; joined to or dropped with the scene where they reach it | kept: held in authored places | doors taken where they stand as Play starts; `open` as authored after Stop | the new scene's | kept |

The modules are under `crates/render/src/postfx/effects/surface_cache/gpu/`
(`levels::turn` changes the level on the way);
`tests/gpu/surface_cache_lifecycle.rs` draws one view through every pair of the matrix's events,
and `tests/gpu/kept_shadows_lifecycle.rs` a wood through them.

## The test runner: cargo-nextest
`make test` and CI run the suite with [cargo-nextest](https://nexte.st) (#484),
configured in `.config/nextest.toml`. Install it once: `cargo install --locked
cargo-nextest` (CI installs a pinned version through `.github/actions/install-tool`,
which caches it, #1973). What it buys over `cargo test`:

- **Each test is its own process**, so one test's panic, leaked global or stuck
  thread cannot take its neighbours with it.
- **Every failure, summarised at the end** (`fail-fast = false`), instead of stopping
  at the first failing binary — the list an agent reads to decide what to fix. `make
  test` goes on the same way across its runs (nextest and doctests, both feature
  sets), and fails at the end if any did.
- **On GitHub for a branch's whole plan** (`make ci-wait`, `docs/linting.md`, *The commit gate in
  brief*): a coder runs its own tests here, and CI the long list, in parallel, once.
- **In parts that each fit one cloud tool call**, for a run CI cannot do: `make test PART=<part>` runs one of
  `default<k>` (the default suite in the Makefile's `DEFAULT_SPLIT` parts), `dev<k>` (the
  `dev` suite in `DEV_SPLIT`), both by nextest's `--partition count:k/n` (each a multiple
  of CI's shard count, so a red `build-test (dev, k/6)` re-runs as every sixth `dev` part
  from `dev<k>`) and `doc` (both
  doctest runs); plain `make test` runs them all. A part that took over 420 s prints
  a warning (a signal, not a gate), since a cloud tool call ends at ten minutes.
- **A hang is named, not waited out**: a test is flagged SLOW after 60 s and killed
  after 5 min.
- **A fixed proptest seed in the gates, a random one in exploring** (#1800, #1852).
  `ci.yml` runs its gates on one `PROPTEST_RNG_SEED`, and `make test` (so `make
  gates`) and `make test-one-process` read that same number from `ci.yml` (the
  Makefile exports it to every recipe), so a red proptest comes from the
  branch under test, never from a seed that happened to draw an old bug. An exported
  `PROPTEST_RNG_SEED` wins, to reproduce a reported seed. Exploring reports and never
  blocks: the full run of `main` (`make full-run`, at the end of a batch) and
  `make test-explore` draw fresh seeds
  (`PROPTEST_CASES=<n>` for more cases). Whichever finds a case, commit its `cc` line
  with the fix, to the file proptest names when it fails: `proptest-regressions/<module
  path>.txt` beside the nearest folder holding the test's `lib.rs` (the root's for
  `src/`, e.g. `proptest-regressions/physics/watch/tests.txt`; the crate's for a moved
  module, e.g. `crates/ecs/proptest-regressions/activity_tests.txt`), which every later
  run replays first. A root file naming a module no longer under `src/` is never read,
  and `make rules` fails on it (`orphan-seeds`). A suite that pins its own seed in
  its config (`tests/proptest/world_space.rs`) doesn't explore.
- **No retries.** A retried pass is still green, and a flaky test is a bug.

`cargo test` still works and is still correct — nothing in the suite depends on the
runner — but the gate is nextest. A signal checks the promise when asked: `cargo-test.yml`
runs plain `cargo test`, both feature sets (`gh workflow run cargo-test.yml --ref main`),
and `main-health` files a red run on `main` (#981). It is what catches a test that **leaks
process-wide state** (a moved working directory, a `static` left set): nextest's
process per test hides one, but `cargo test`, which the mutation runs use too, puts a
binary's tests in one process, so before the signal existed such a leak broke the
mutation baseline of every branch until a mutation run failed (#1042, #1069, #1337).
It is a signal, not a PR gate, because it would add about two minutes to every PR's
CI for a leak that only breaks the informational mutation runs (#1338).
To check a branch before it merges: `make test-one-process` runs the `dev` suite that
way locally (quiet, every binary, the failing tests named at the end), and
`gh workflow run cargo-test.yml --ref <branch>` runs the whole signal on GitHub.
`crate::spawn::engine_bin!("session")` (`tests/spawn.rs`) is shorthand for a
`Command` of that engine binary, for a test that starts one. Doctests stay on
`cargo test --doc`, which nextest cannot run. CI's `ci` profile additionally writes JUnit, rendered as each
`build-test` job's summary.

Handy forms: `cargo nextest run -E 'test(physics_)'` (filter by name),
`cargo nextest list` (what would run), `cargo nextest show-config test-groups`
(which tests the `gpu` group below holds).

## One integration-test binary
Cargo's default builds **each** `tests/*.rs` as its own executable, and each one links
the whole engine — wgpu/naga, egui, rapier3d, vendored Lua. With dozens of files and two
feature sets, that multiplied the slowest serial step of the build (linking) by the file
count and filled `target/` with near-identical binaries (#483). So `Cargo.toml` sets
`autotests = false` and declares a single `[[test]]` target, `integration`, rooted at
`tests/main.rs`; every file under `tests/` is a **module** of it.

- **A new test file needs a `mod` line** in `tests/main.rs` (or its folder's `mod.rs`) —
  Cargo no longer discovers it. `tests/layout.rs` fails the suite, naming the file, if
  one is forgotten, so a file can't silently never run; `make rules` (`orphan-module`)
  holds the same for every scanned `.rs` file, crates and tools included.
- **Dev-only files are gated at the declaration**, `#[cfg(feature = "dev")] mod …;`,
  not by a `#![cfg]` inside the file. `make rules` (`test-inner-cfg`) fails on one,
  and its sibling locks hold the user-workspace and GPU-entry rules below (#980).
- **Tests that render live in `tests/gpu/`**, so they share the `gpu::` module path and
  a runner can identify them by name (see the budget below).
- **Every module can share one process.** nextest gives each test its own, but
  `cargo test` runs the whole binary in one, and both must stay correct. Nothing in
  `tests/` may rely on having a process to itself: write scratch files under
  `temp::dir()`, which is unique to the process *and* the test (#709), and never
  `set_var` / `remove_var` / `set_current_dir`. Clippy bans those three crate-wide
  (`clippy.toml`'s `disallowed-methods`, #977): pass the value as a parameter
  instead. Nor may a test write a process-wide `static` (flip a flag, reset a
  counter, fill a cache): keep the state on the value under test, in a
  `thread_local!`, or in a child process; the `test-static-write` rule fails the
  write, in a test or in a test hook (see `linting.md`). Production code that really owns the process (`project::open` moving
  the working directory) opts out inline with `#[expect(…, reason = "…")]`.
  In-crate tests have the same helper,
  `rusty_test_support::temp::dir()` (#999, `crates/test-support/`); the `test-temp-dir` rule fails a bare
  `std::env::temp_dir()` in test code (see `linting.md`).
- **What is process-wide by nature gets a process of its own.** A test reading a
  process-wide measure (the peak memory, `memory::rss_peak_bytes`), asserting an
  exact value of a process-wide counter live code bumps
  (`asset::convert::conversions`), calling what moves the working directory (`project::open`,
  so `game::generate`), or installing state nothing else may share runs its body through
  `rusty_test_support::alone!(|| …)`, which names the test from its function:
  under nextest it runs in place, under plain `cargo test` the binary re-runs
  that one test in a child, and passes only once the child says the body ran.
  A check that the machine cannot measure goes before `alone!`, so it starts no
  child to return at once. The write log (`core::fs::written`) is process-wide
  too, and every write through `core::fs::written::write` or `note_written`, any
  test's, notes into it (a plain `std::fs::write` does not): a cache or reader
  draining it acts only on the notes naming its own keys, so its "nothing
  happened" (`ui::TextureSizeReader`'s idle refresh sweeps nothing) holds while
  other tests write, and a test of it keys by its own `temp::dir()` paths. The `log`
  logger is one a process too: a crate that names `rusty-logging` captures its
  tests' warnings through `rusty_logging::init_for_tests` and `forward`, never
  `rusty_test_support::logs` (`one-logger`), and each `init` panics when the
  other's logger is already installed.
- **A path a test expects is spelled as the engine writes it**: a plain
  `Path::join("a/b/c")` or `"a/b/c"`, `/`-separated, with a `\` read as part of a
  name, never a separator. In-crate tests take a relative root from
  `rusty_test_support::temp::relative(dir)` (#1332). Every text file checks out LF
  (`.gitattributes`), so embedded and byte-compared text reads the same whatever
  the git config.
- Filtering works by module path: `cargo nextest run -E 'binary(integration)' physics_`.

## Build and test share one dependency graph
Cargo resolves features for `cargo build` without the dev-dependencies. If a
dev-dependency switches on a feature that the normal build leaves off, `cargo test`
compiles its own copy of that crate, of everything above it, and of rusty. proptest
did this to `getrandom`'s `std` feature, and that doubled ahash, hecs, wgpu and egui
(#552). #1334 builds proptest without its default features to close that gap. Where
a normal dependency brings in a crate a test-only one widens, `Cargo.toml` names that
crate with the test build's features, as a pin no code uses (listed `unscoped`, with its
reason, in `tools/lint/src/layers/externs/policy.rs`).
**Don't let a dev-dependency turn on a feature the normal build lacks.** The
`feature-split` gate (`make feature-split`, `.github/scripts/feature_split.py`, #979)
compares the two resolutions on every run. Test-only crates (proptest and its
tree) appear only in the second, which is fine. A crate that appears in **both**
with a feature only the second has is the split. By hand:

    cargo tree -e normal,build --features dev -f '{p} [{f}]' --prefix none | sort -u
    cargo tree -e normal,build,dev --features dev -f '{p} [{f}]' --prefix none | sort -u

## Incremental rebuilds: the codegen-unit cap
rustc compiles a crate in codegen units (CGUs), roughly two per module. The default
dev cap is 256. Above the cap, rustc merges units by size, so an edit that changes one
function's size reshuffles the merge and a large share of the crate's units
recompile. Most members sit at the cap (`render` would split into about 890 units,
`scene` into about 1050). The CGU count is the number of `.o` files in the newest
session dir under `target/debug/incremental/<crate>-*`; the units an edit recompiled
are the ones whose inode is new in that dir.

**Raising a member's cap does not pay** (`[profile.dev.package.<crate>] codegen-units = 4096`),
because the row helps only while its own crate is edited. A raised crate recompiles 6-7
units instead of a hundred or more, but every time something *below* it changes it is
rebuilt as a dependent, and that rebuild costs more with four times the units. In a
workspace each edit rebuilds the crates above it, so the gain in one crate is spent in
the others: raising every member is a wash, and so is raising only the members more
crates depend on than they depend on (eleven of them, `scene` among them).

Measured on a 4-core cloud machine with a warm `target/`, alternating a line that
changes the size of `scene::lighting::probe::index::scan` (6-8 samples each, medians,
ranges in brackets). "scene" is `rusty-scene`'s own compile from `--timings`:

| Cap | CGUs recompiled | scene | `build --features dev` | `nextest run --features dev --no-run` |
|---|---|---|---|---|
| 256 everywhere (today) | 129 of 256 (165 in its test target) | 6.2 s, 8.0 s in the test build | 13.9 s [13.1-15.1] | 32.4 s [31.4-34.6] |
| 4096 on every member | 6-7 | 3.5 s, 4.0 s | 14.5 s [13.4-15.3] | 33.2 s [32.1-34.4] |
| 4096 on the 11 members with more crates above than below | 6-7 | 4.2 s | n/a | 31.8 s [29.7-33.1] |
| 4096 on `scene` only | 6-7 | 3.8 s | n/a | 28.9 s [27.4-29.3] |

An edit in `render::camera::texture_cameras` reads the same: 160 of 256 units and
3.6 s at the cap, 6-7 units and 2.5 s raised, and `cargo build` 9.5 s against 10.2 s,
the binaries' links eating the difference.

So the row pays only for a long stretch of work inside one crate, where it saves about
3.5 s of a 32 s edit-to-test-binaries loop. Set it for that session from the command
line, not in `Cargo.toml`:
`cargo nextest run --features dev --config 'profile.dev.package.rusty-scene.codegen-units=4096'`
(the first build after switching it rebuilds that crate and those above it).

The 13-19 s codegen spikes #495 measured did not reproduce, either with a build-only
loop or with #495's own edit-build-test-revert loop. They also cannot be CGU
invalidation. Codegen for every unit from scratch took 4.5 s on that 8-core machine
(8.3 s here), and a spike cost 3-4 times that. The likely cause is contention on the
machine: memory pressure, or another process such as rust-analyzer's check-on-save.
If they return, count the recompiled `.o` files as above. A spike with few recompiled
units points to the machine, not the crate.

## The link step (#2202)
The figures below are one machine's, the operator's, whose builds wait on its disk:
they are the reasons behind each decision here, not numbers to plan by, and another
machine measures its own. Every root binary links the whole engine statically,
about 190 MB each in the dev profile, eight of them per `cargo build --features dev`.
What links them, and what was measured against it, so it is not measured twice:

- **The linker is already `lld`.** rustc links `x86_64-unknown-linux-gnu` through
  its bundled `rust-lld` (`cc -fuse-ld=lld`, the default since 1.90), so Linux dev
  machines, cloud containers and CI's runners all use it with nothing configured
  (`rustc --print link-args` shows it). `mold` is not set anywhere: a linker named in `.cargo/config.toml` would
  have to exist on every machine that builds. Relinking `play` alone (one link,
  warm page cache): `lld` 0.95 s and 1.05 GB peak, `gold` 4.5 s, GNU `ld` 7.7 s.
- **Debug info is not what the linker spends time on.** Dependencies already build
  with `debug = false` (`[profile.dev.package."*"]`); the members keep
  `line-tables-only` for backtraces. Dropping every debug section at link time
  (`--strip-debug`) took the same `play` link from 0.95 s to 0.89 s (178 MB to 107
  MB). `split-debuginfo = "unpacked"` shrank `play` to 153 MB but wrote as many bytes
  per touched build (rustc rewrites the `.dwo` beside each changed unit) and was no
  faster. `--compress-debug-sections=zlib` cut a touched build's writes by a
  quarter (2.07 GB to 1.59 GB) with no wall-time gain over eight interleaved pairs;
  `zstd` compresses as well but std's backtraces then lose `file:line`.
- **A link is about a second; a slow one is waiting on the disk.** Alone, a
  binary's rustc run takes 1.5 s, 1.0 s of it the link. When a touched build links
  the eight at once (four at a time on four jobs), each can take 15-17 s, stalled
  on writes: a touched `cargo build --features dev` wrote about 2.1 GB, 1.5 GB of it
  the eight binaries, and the same touch took anywhere from 15 s to 52 s over 14
  runs. What a build writes, not the linker, is the lever on such a machine.
- **The root package builds no unit-test harness.** `[lib]` and every `[[bin]]`
  say `test = false`, and `[package]` says `autobins = false` so no binary is found
  without its `[[bin]]`: the root's sources hold no tests, and each harness was one
  more rustc run and link against the whole engine on every `cargo test` / `nextest
  run`, the nine together about 2 s of a test build. The `root-tests` rule
  (`docs/linting.md`) holds it.
- **Dynamic linking was measured and not adopted.** A `dylib` crate re-exporting
  the members, with `-C prefer-dynamic`, halved what a touched build wrote (0.93
  GB) and made each binary a few hundred KB, but the shared library's own link took
  9.7 s, so the build was no faster over four samples. It would also need
  `RUSTFLAGS` (a second full build of every crate) and `LD_LIBRARY_PATH` for every
  binary run outside cargo (the launcher's `rusty`, MCP's `session-mcp`).
- **`make check` links nothing** (clippy stops at metadata), and the `make` verbs
  that run one binary already build only it (`--bin`).

## GPU tests and the headless budget
Tests that need a real device call `Renderer::new_headless`, which returns `None`
when no adapter is present — so **every GPU test skips gracefully** rather than
failing. In-crate tests acquire one through
`crate::render::test_gpu::headless_or_skip`, which carries that skip contract in one
place; the `let Some(r) = … else { return }` shape is the whole convention. A direct
`new_headless` in test code fails `make rules` (`test-gpu-entry`, #980).

Where they actually run is not uniform, and it is worth knowing before you rely on one:

| CI job | Adapter | GPU tests |
|---|---|---|
| `build-test (dev, k/4)` (ubuntu) | Mesa **lavapipe** (software Vulkan, #489) | run, on the CPU |
| `build-test (default, 1/1)` (ubuntu) | lavapipe | compiled, not run, but the canary and the warm-up's count |
| `make test-gpu` (the operator's desktop) | a real GPU | run, against real VRAM; not CI |

### Which suite runs the GPU tests
The `dev` suite (#2352). The default-feature suite, `make test`'s first pass and CI's
`build-test (default, 1/1)`, runs nextest with the Makefile's `DEFAULT_SUITE`
(`make test-explore`'s default pass too), `-E 'not group(gpu*) | test(=…)'`: it **compiles every test
target** of the default build, so a default-only build break still fails, and runs
every test except the `gpu` group, but for the one GPU test it names, the pipeline
warm-up's count (`gpu::pipelines::lazy_tests`): the list it counts leaves the `dev`-only
view modes out, so each suite has its own number. `--features dev` only adds to the default
features, so the `dev` run builds and draws each of those GPU tests too; what it
cannot see is code that exists only *without* `dev`. So the split rests on `dev`
only *adding* code, and the `gpu-default-only` lint (`docs/linting.md`) checks the
other side: in `rusty-render`, every crate its `dev` turns on and every crate with an
in-crate `gpu_` test, a `cfg!` naming `feature = "dev"` or a `cfg` whose `not(…)`
names it fails, a GPU test hidden that way included. A `dev`-only *override* (a value
or a module `path` set under `feature = "dev"`) changes what the GPU tests draw
without hiding anything; the lint cannot tell it from an addition, so it is the
reviewer's to catch. Keep the code the same under both feature sets, or add
that crate's GPU tests back to the default pass by widening the filter in both
callers, `make test`'s `DEFAULT_SUITE` and ci.yml's "Test (engine, default)", e.g.
`-E 'not group(gpu*) | (group(gpu*) & package(rusty-<crate>))'` (`make scripts` fails
when the two differ, `test_gate_mirror.py`). The adapter canary still runs in the
default entry (step *Canaries*), so a runner that lost lavapipe fails there too.

**CI requires an adapter.** Every workflow job that runs the suite (nextest,
`cargo test` other than `--doc`, `llvm-cov`, `mutants`) sets `RUSTY_REQUIRE_GPU=1`, and
`make scripts` fails a job that does not (#978). The variable turns one
canary test (`render::test_gpu::tests::gpu_adapter_present_when_required`) from a skip into
a failure when no adapter is found — so a runner image that loses its driver goes red
instead of quietly skipping every GPU test. The dev capture layer answers to the same
variable (#885): `dev::capture::no_adapter` turns a capture's "no adapter" (a
screenshot, `Debug.Preview`, an editor capture) into an `Err`, so every visual test
under `tests/gpu/` fails rather than skips, and
`dev::capture::capture_required_tests::gpu_capture_renders_when_required` fails if a
capture path wrongly reports no adapter. Without the variable (any local machine)
the skip contract above is unchanged.

**A software adapter holds reflection cubes as half floats** (`reflection_probes::gpu::cube_format`),
not the BC6H a real GPU gets: lavapipe takes minutes to compile the realtime probes'
encoder, 2 to 3 on CI's runners and past nextest's 300 s kill on some cloud machines. A
test about BC6H asks for it (`ProbeArray::force_bc6h`). The one that runs the encoder,
`gpu_a_realtime_capture_matches_the_bake_per_face_and_mip`, waits for it where
`RUSTY_REQUIRE_GPU=1`; elsewhere it stops after a minute and prints `[gpu] SKIPPED: BC6H
encoding is not tested here`, which nextest shows on a passing run
(`test_gpu::slow::skip_past`). The skip ends the process without its exit handlers: the
driver is still compiling, and tearing it down under that thread crashes.

**OIDN tests skip the same way** (#1884): the lightmap denoiser's tests
(`dev::bake::denoise::tests`, `bake_tests` and `device::tests`) need Open Image Denoise installed and skip without it.
CI's `build-test` (the pinned release, where `RUSTY_OIDN` points) installs it and set `RUSTY_REQUIRE_OIDN=1`, which turns the canary
`oidn_is_present_where_ci_requires_it` into a failure when OIDN does not open. The
other jobs build `--features dev` without it (rusty opens OIDN at run time, never
links it) and skip those tests. The bake's own denoiser logic is tested with mocks
(`lighting::lightmap::denoise_tests`) and runs everywhere.

**`make taa-quality`'s test** (`gpu::taa_quality`) skips the same way without `ffmpeg` or
numpy; `build-test`'s `dev` shards install both and set `RUSTY_REQUIRE_TAA_QUALITY=1`, which
turns the skip into a failure.

**Running them on a GPU-less Linux box** (a container, a cloud session): install
lavapipe — `sudo apt-get install -y mesa-vulkan-drivers libvulkan1` — and the same
tests render there as in Linux CI. Set `RUSTY_REQUIRE_GPU=1` to be sure they did.
CI installs the same packages through `.github/actions/system-libs`, which keeps
the `.deb`s in the Actions cache per runner image and ref, so a mirror outage fails no
run on an image that ref (or `main`, whose cache every ref reads) has already served
(#2101).

**Runner image.** Every job runs on a pinned image, never `-latest` (#930): lavapipe
comes from the image's apt archive, so a moving image changes the driver under the GPU
tests with nothing in any diff. Every Ubuntu job (the gates, and the mutation, coverage
and `main`-health runs) names the image `ci.yml`'s `build-test` names, the one it is
defined by, so a signal tests on the driver the gate proves; a cache key that names an
image names that one too, so no `target/` built on another image's glibc restores. A
`runs-on` the check cannot read fails rather than passes (`make scripts`,
`.github/scripts/tests/test_runner_image.py`). The
`build-test` log prints the Mesa version it rendered with and the runner's CPU (step
*Driver version*), as the mutation Baseline's *Runner CPU* step does.
Moving to a new image is a PR of its own (the check lists every line to change), and reads #2385 first: a shadowed
spot's fog shaft went missing twice on Mesa 26's lavapipe and never on Mesa 25, its
cause not named. `ubuntu-26.04` is otherwise proven (#868): the apt list resolves
unchanged, lavapipe is Mesa 26.0.8, and a cold-cache build ran every GPU test there.

Linux CI's adapter is a software renderer, so a green run there proves the render
path is correct on a conformant driver, not that it performs or behaves identically on
real hardware: CI has no real GPU. That check is `make test-gpu` on the operator's
desktop, which the orchestrator runs for a pull request that changes the renderer
(below). Pair anything load-bearing
with an adapter-free unit test on the underlying predicate so the rule is pinned
everywhere.

### Which adapters a GPU tolerance holds on

A GPU test that holds a number (a step count against a CPU reference, a ratio, a
mean) holds it on **two adapters**: **lavapipe** (Linux CI, cloud sessions) and a **real
desktop GPU** (the operator's machine, a discrete Vulkan driver). CI runs only the
first, so a number tuned there is first seen failing on the second, by whoever runs
`make test` there next, unless `make test-gpu` ran on it before the merge (below).

- **A tolerance says what it was measured against**: a comment beside it with the
  adapters and the values they gave (`Measured: RTX 2060 1, lavapipe 1`), and
  what the bar stands for. It moves only with the reason written there; "widened until
  green" is not one. No check holds this: a tolerance is a constant like any other in
  a test's text, so the review does.
- **Find the difference before moving a number.** For a GPU path held to a CPU
  reference, nudge the reference's own inputs by a GPU's rounding (1e-7 to 1e-5) and
  see how far it moves from itself. A tolerance below that is a coin toss on some
  adapter; a fixture where it is large tests ties (a tap exactly on a texel edge, a
  seam), not the code, and wants a fixture without them, not a wider bar. For a ratio
  between two renders, take it on every adapter first: its spread is what the bar must
  sit under.
- **One adapter, one command**: `make test-gpu` runs the GPU group alone, in the `dev`
  feature set (the suite that runs it, above), on lavapipe when its Vulkan driver is installed (`lvp_icd` under
  `/usr/share/vulkan/icd.d/`: Arch's `vulkan-swrast`, Debian's `mesa-vulkan-drivers`),
  else on the machine's own; `ADAPTER=nvidia` (any part of
  an adapter's name, case ignored) picks another. Under it sits wgpu's own
  `WGPU_ADAPTER_NAME`, which every headless renderer honours
  (`render::setup::headless::ADAPTER_ENV`): set on any command, only that adapter is
  used. None of that name skips each GPU test but fails the canary, whatever
  `RUSTY_REQUIRE_GPU` says, so a mistyped name is never a green run that rendered
  nothing. A test red on a real GPU and green on lavapipe, on the same commit, is the
  driver, not the change. The variable steers every headless renderer, not only the
  tests: the reflection bakes, `dev::capture`'s screenshots and
  `Debug.Preview`. The windowed renderer ignores it, so left exported in a shell, an
  editor draws its window on the real GPU and bakes on the named adapter.
- **Every run names its adapter and its values**: the canary
  (`render::test_gpu::tests::gpu_adapter_present_when_required`) prints
  `[gpu] adapter: <name> (<backend>, <driver>)`, and a test that holds a tolerance
  prints what it measured (`eprintln!`, as the prefilter and TAA shimmer tests do).
  nextest shows both after every run, passing too, CI's included, for the tests its
  `success-output` override in `.config/nextest.toml` lists; a new tolerance test adds
  itself there, and that line makes the gates run no extra test (`docs/linting.md`,
  *What the gates run*).
- **Before a new or moved GPU tolerance merges**, it is run on a real desktop GPU:
  `make test-gpu ADAPTER=<gpu>` on the branch's head, on the operator's machine (a
  local coder, or the orchestrator for a cloud branch), and the PR's `Gates` line names
  the adapter and the value. Lavapipe's value is read from CI's log of the branch's
  run (`build-test`).
- **A pull request that changes the renderer** (`crates/render/`, `engine/shaders/`,
  what a bake writes) gets the same run before it merges: CI's GPU tests run on
  lavapipe only, so the orchestrator runs `make test-gpu` on the operator's desktop
  on its head merged with `main` (`make test-gpu PR=<n>`, one tree) and the `Gates` line names the adapter. When more
  than one pull request waits for that run, they share it (`make test-gpu PRS="<a> <b>"`, below).

**Concurrency is capped.** A `Renderer` is a device, the full pipeline set and shadow
maps, and a software adapter (lavapipe) allocates all of that in system RAM shared with rustc — so
unbounded parallel renderers exhausted memory and failed *unrelated* tests with a bare
`Queue::write_texture: Not enough memory left.` (#366). Two caps, one per runner, each
**2**: 3 on a 4-core CI runner was no faster on the lighter `dev` shard and slower on
the busier one, since lavapipe renders on the CPU and a third renderer only shares the
cores (#985, #2363). `make test-gpu` on a hardware adapter (an empty `ADAPTER` is the machine's own GPU) runs the `desktop` nextest
profile, the same tests in a group of **4**: a real GPU does not share lavapipe's RAM, and
four was fastest measured on a 4-core, 8-thread desktop (53 tests: 94.6 s at four, 85.7 s at
six, 83.6 s at eight; the whole suite about 22 minutes against 43 at two). CI and lavapipe
keep the group of 2; `.github/scripts/tests/test_gpu_config.py` holds the two filters equal.

**Where the time goes.** In a 4-core cloud container on a warm build, GPU tests are about
four fifths of the `dev` suite's test time (half of that in `rusty-render`'s own), and
about half of a typical one's CPU is the driver's shader front end, run for
each pipeline of each renderer a test makes. Mesa's disk cache keeps only the machine code
after it, so neither a warm cache, nor wgpu's debug flags off, nor a third test at a time
buys much: fewer pipelines per renderer does, and fewer GPU tests per diff
(`docs/linting.md`, *What the gates run*).

- **nextest (the gate):** every test is its own process, so nothing in-process can see
  its neighbours. The GPU **test group** in `.config/nextest.toml` bounds how many GPU
  tests run at once: the `gpu` group, picked by an override with the one filter; a
  filter names it as `group(gpu*)`.
- **`cargo test`:** `MAX_CONCURRENT_HEADLESS` in `crates/render/src/setup/budget.rs` bounds
  how many renderers are alive in the one process, enforced by an RAII permit the
  renderer holds for its whole life. It applies to the normal library build, not just
  `cfg(test)`, because the screenshot integration tests reach the renderer indirectly
  through `screenshot::capture`. A test thread that holds a permit and asks for a
  second panics at once (#1844): under `cargo test` two such tests each hold one slot
  and wait forever for the other's. A test that keeps two renderers alive takes both
  slots together, `render::test_gpu::headless_pair_or_skip` (or `test_gpu::pair::headless_pair`, when
  the engine builds both, as a capture host beside a bake does). Any other thread
  waiting past 180 s panics with an explanation.

Keep the two numbers equal; `make scripts` fails when they differ, and holds the
nextest settings above (no retries, `fail-fast = false`, the timeouts) in place
(`.github/scripts/tests/test_gpu_config.py`, #978). If a new GPU test makes CI run out
of memory, **lower both to 1** before weakening the test. Check the
machine's free memory while the suite runs before raising a cap.

**On your own machine** `make test` runs at your platform's number. A machine short on
memory (check the machine: free memory while the suite runs, `free -g` or Activity
Monitor) should run fewer renderers at once: lower the group's `max-threads` in
`.config/nextest.toml` for the run and leave the edit uncommitted, or cap the whole
run, `NEXTEST_TEST_THREADS=2 make test`.

**The GPU naming rule.** A test group selects tests by name, so the name says whether
a test renders:

- an **integration** test that renders lives under `tests/gpu/` (path `gpu::…`; the
  filter takes that path in the integration binary only, `kind(test)`, because
  `rusty-render`'s own unit tests sit in its `gpu` module and share the prefix);
- an **in-crate** test that renders has a function name starting with **`gpu_`**
  (`fn gpu_resize_tracks_the_new_size`).

You cannot forget it quietly: in debug builds, a test that builds a headless renderer
without such a name panics and names this rule (`render::setup::gpu_rule`, called
from the budget's acquire). A test in that module also fails if the filter in
`.config/nextest.toml` stops matching the Rust predicate, so the two copies of the
rule cannot drift apart.

## Tests that need Blender (#1072)

rusty requires Blender 5+ to import a `.blend`, but `make test` and the suite jobs
run without one, so the tests that convert through a real Blender
(`asset::convert::blend::tests`, and exporting a `.blend` project in
`tests/export/blend.rs`) are `#[ignore]`d, each with its `skip` reason.
CI's `blender` job installs Blender and runs exactly those; locally, with Blender
on `PATH` or named by `RUSTY_BLENDER`:

    cargo nextest run --features dev --run-ignored only -E 'test(/convert::blend::|^export::blend::/)'

That filter takes in Blender's converter fingerprint
(`converter_fingerprints_hold_for_blender`, *Converter fingerprints* below), whose
rows are the ones at the Blender CI pins: with another Blender it fails
on the program or the hash, not on a bug. Add `and not test(converter_fingerprints)`
to the filter there.

Finding Blender (not found, too old, the override, a version that fails, hangs or
cannot start, a newer one put earlier on `PATH`)
is tested in the ordinary suite with fake executables, and the cache's handling of
a converter's program (its version in the stamp, none installed, Play and a missing
source never asking)
with a fake `Converter::tool`, so neither needs Blender. The `.blend` fixtures in
`tests/fixtures/models/` are made by the `make_*_blend.py` scripts beside them:
re-run one with Blender to change its fixture.

## Editor captures (#731)
`screenshot::capture` shows the game; **`shell::editor::capture`** shows the *editor* —
the egui panels around the scene viewport — rendered offscreen to a PNG with no window,
on lavapipe or any adapter. It is how an agent that changes the editor lets the operator
see the change without launching it:

```sh
make editor-capture OUT=after.png ARGS="--select Player"
# or: cargo run --features dev --bin editor-capture -- --out after.png --play --game
```

Options: `--project <dir>` (default `./project`), `--scene <path>` (a `.scene` in the
project; default: the built-in default scene, in memory), `--additive <path>` (a `.scene`
loaded beside `--scene`'s as `Scene.Load(path, "Additive")` does, so the hierarchy shows a
group per scene; repeatable), `--select
<name>`, `--select-asset <path>` (project-relative, e.g. `assets/scenes/a.scene`: open an asset's Inspector card — a `.scene`'s bake
buttons, an image, audio or prefab card; exclusive with `--select`), `--frame` (frame the selection in the Scene view, as the F key does),
`--inspect-reflection-probe <i>` (reflection probe `i` inspected first, as
`Editor.InspectReflectionProbe` makes it: its card open and its volume drawn), `--play`
(the Play-mode chrome; the sim is not stepped), `--game` (the Game tab), `--size <W>x<H>`
(default 1600x900), `--demo <file>` and `--demo-tick <n>` (a demo open on the Game
view's timeline, replayed to tick `n`, default 0; #1598), `--pointer <X>,<Y>` (the
pointer held there, in pixels, so a hover shows), `--gizmo <Name>=on|off` (a Scene-view
gizmo drawn or not, by its `Editor.SetGizmo` name, e.g. `--gizmo NavMesh=on`;
repeatable, #1909), `--game-view <Free|W:H|WxH>` (the Game view's size, as its
dropdown sets it, #2207: `--game --game-view 16:9` letterboxes it in the panel), `--preview [<mesh>]` (the selection's Inspector **Preview** tab open on `Sphere`, `Cube`, `Suzanne` or `Plane`, default the tab's own; a material entity or a model, texture or shader asset, else an error; never beside `--picker`, #2239), `--picker [new|open|mismatch|focus]` (the project picker the editor starts
on, #854, over a sample recent list dated against a fixed time; the page names show
*New Project*, *Open* and the different-engine prompt). From Rust, `capture::capture(&game,
path, &EditorCaptureOptions { .. })` takes any `GameWorld`, and `capture_into` shares a
`CaptureHost` across shots.

Each frame runs the editor's own `EditorUi::draw`, renders the scene into the viewport
rect the layout asked for, and binds it as the viewport's texture; the last frame is
painted with `egui_wgpu` and read back. A fixed size, a 1× scale, a fixed frame count
and a synthetic clock make it **deterministic**: the same scene and options give the same
bytes on the same machine. What it cannot show: open menus and popups, and a hover
anywhere but at the one `--pointer` position.

**An editor-visible branch captures before (on `main`) and after** of the panel it
changes, and its coder looks at both and says what it saw in the PR; no PNG goes to
GitHub (*Looking at a change*, below). `.gitignore` ignores `editor-capture*.png` at
the root, but a capture belongs in the session's scratchpad.

The smoke test (`tests/gpu/editor_capture/panels.rs`) checks that the default scene captures,
the image is not blank and the hierarchy, viewport and inspector sit where the editor
puts them. **No pixel goldens** of the editor: fonts and anti-aliasing differ across
platforms and adapters, so a golden would break on every one but the machine that made it.

## Looking at a change (#1483)
Pixel asserts read numbers off a frame and throw the frame away: a black frame or a
flare mirrored the wrong way can pass all of them. So a branch that changes what is
drawn (the renderer, `engine/shaders/`, materials, post effects, lighting, UI, editor
panels; lighting includes what a bake writes, since lit surfaces show its texels) is
also **looked at**: its coder renders a primitive scene before (on `main`)
and after (on the branch), the feature off and on and at the extremes of the knobs the
issue is about, opens every image (an agent's `Read` shows a PNG), and fixes what is
plainly wrong. The PR carries a **`Looked at`** line saying what scene, what was
rendered and what was seen, and what was not checked (motion, a real GPU, cost, taste:
those stay *For a human*). It carries no image: none is committed, attached or hosted.
The images are scratch files, named with the issue number, kept outside the checkout.
The Inspector's Preview tab is looked at the same way: `make editor-capture ARGS="--select <entity> --preview Plane"` renders the tab's image through the window's own preview call, and fails rather than writing a frame where the image never rendered.
The rule and the PR line: `.claude/skills/issue-batch/cloud-brief.md`.

A pair is one command: a short scenario run by `play` on the fixture project, with
**absolute** screenshot paths (a relative one lands inside the project):

```lua
-- look_1234.lua, in the scratchpad. The fixture's camera has no post volume, and
-- with none every Graphics.* setter is a no-op: add one, or "on" renders as "off".
Scene.AddComponent(Scene.FindEntityByName("Player"), "PostProcessing")
Harness.Step(2)
Harness.Screenshot("/abs/scratch/1234_off.png")
Graphics.SetChromaticAberrationActive(true)
Graphics.SetChromaticAberrationIntensity(1)
Harness.Step(1)                          -- a write shows on the next frame
Harness.Screenshot("/abs/scratch/1234_on.png")
```

```sh
cargo run --features dev --bin play -- --project tests/fixtures/project look_1234.lua <out_dir>
```

Log the getter after a set (`Harness.Log(tostring(Graphics.Get…()))`) when the two
images look alike: an effect that did not run and one that runs invisibly look the same.

**Comparing two builds.** A built binary reads `engine/` (shaders, fonts, bundled
scripts) at run time, from the folder found beside it or above it, else the
checkout it was built in (`core::project::engine_dir`). So a binary kept across a
`git checkout` or a pull **is not that commit's build**: it runs its own code with
the other tree's shaders. Build each side in its own tree, or pin each binary to its
own copy of `engine/`:

```sh
# On main: build, then pin the binary beside a copy of the engine content it was built with.
cargo build --features dev --bin play
mkdir -p /abs/scratch/before && cp target/debug/play /abs/scratch/before/
cp -r engine /abs/scratch/before/engine
git checkout <branch>                 # the branch's own build is `cargo run`, as above
/abs/scratch/before/play --project tests/fixtures/project look_1234.lua <before_out>
```

A binary finds the `engine/` beside it first, as a shipped game does, so the pinned
copy is the one it reads; the project, scenario and output paths are still read from
where it is run. The other way is one worktree per build (`git worktree add`), each
binary run in its own. Either way, a `dev` binary knows the engine content it was
built with (`build.rs` stamps a digest of `engine/`), **warns once at start-up when
the folder it reads holds other content**, and every run report says which content
it used: `results.json`'s `engine` (`commit`, `content_built`, `content_found`,
`content_matches`), the bench report's `engine` line and `bench.json`, and
`editor-capture`'s `wrote` line. Check `content_matches` is `true` on both sides
before trusting a pair; the bench table warns on its own when the run it compares
against had `content_matches: false`. A folder that cannot be hashed (an unreadable
file, a dangling link) is said once at start-up, and its runs' `content_found` is
`null`. A cargo build re-stamps on any change under `engine/`, so
`cargo run` and `make` never warn, and the editor's shader hot reload follows edits
made after start-up; the warning is for a binary run directly against a tree it was
not built from. In a debug build `commit` is the checkout's at run time, so after a
checkout it names the new commit: the content digest is what tells a kept binary.
A shipped `player` makes no such check: it carries no `dev` code, and its `engine/`
is the one `make export` installed beside it.

## Test games (#2029)

A **test game** is a small, complete 3D game project that a Lua recipe builds from
nothing in seconds, headless. Coders, reviewers and CI prove a change on one instead
of rebuilding a scene from cubes each time, and a PR's `Looked at` line names the
game and the shots it looked at. **A game is a signal its coder picks, not a gate**: neither
`make gates` nor a pull request's CI plays one, unless the diff changes the game, the
generator or the code that plays them (then `grove`, the heaviest). Read *Which game proves which part* below and play the one that covers the change
(`make game-test NAME=<game>`): a navigation change plays no visual game, a probe change no
puzzle. The `Looked at` line names it, or says why none fits, and the reviewer checks the
choice. The full run of `main` (`make full-run`) plays them all. Each lives in a folder under `games/`, and only its
recipe and scripts are committed; the project is regenerable output.

### Which game proves which part

Find the part you change, play that game, and write down what it tested. It is guidance: which
game shows a change is a judgement, and the table after it says what each one holds.

| Engine part | Test in |
|---|---|
| Reflections, lamps, moving objects, light leaks | `lab` |
| Lighting bakes, probes, glass | `showroom`, `lab` |
| Realtime GI | `lab`, `city`; `grove` for foliage in it |
| Anti-aliasing | `taa` |
| Particles | `sparks` |
| Foliage, wind, grass, levels of detail | `grove` |
| Streaming, culling, big scenes | `city` |
| Physics, joints, ragdolls, damage, decals | `topple` |
| AI, navigation, shooting, character control, sound round corners | `arena` |
| Input, UI, sound, spawning | `tetris`, `runner`, `fruit` |

No game plays skinned animation, or draws fog, a skybox or SSIL: a change there says so and is
looked at in a scene of its own. A renderer change can also move a budget outside its game:
`tests/gpu/stills/budgets.rs` (*A still scene's budget*), which `cargo nextest run --features dev
-E 'test(stills)'` runs.

### What each game holds

| Game | What it is for |
|---|---|
| `arena` | The CS:GO yardstick in miniature: a two-floor deathmatch from primitives (a staircase, a ladder link, a drop, a crate to jump onto, a 10 cm wall bullets go through), snowman bots on `NavMeshAgent` + `AIPerception` + `EnvironmentQuery` (its time-sliced `Request` / `Poll`) fighting everyone, raycast guns with spread and recoil, a magazine and reload, a smoke grenade that blocks sight, and the shared shooter HUD and viewmodel (`games/shared/hud.lua`, below). Scenarios: `nav` (every spawn reaches every room and both floors), `match` (bots reach the kill limit, each scores and dies), `shot` (a wallbang hurts, a 40 cm wall stops it), `sound` (a shot in the next room is heard from the doorway, and from the wall once the door's `AudioPortal` shuts), `hud` (the player's fire, ammo and health reach the HUD; its `hud` shot), `menu` (Escape opens the pause menu and stops the sim, its sensitivity slider reaches the player, Escape closes it; its `menu` shot). The pause menu (`scripts/menu.lua`) is a frosted, rounded window (`Shape`, `BackdropFilter`, `Mask`, a `CanvasGroup` fade) holding a column of rows (`LayoutGroup`, `LayoutElement`) with every widget: sliders, a quality dropdown, a toggle, a toggle group, an input field, a scroll view of the key bindings (its `RectMask` feathered, its scrollbar reset on open) and buttons. The recipe bakes the navmesh and the sound paths and saves them with the scene, so Play restores the navmesh instead of baking on its first tick. `--param size=dust2` lays out 25 blocks, 120 m a side, for map-scale work, and `--param bake=true` adds a Generate Lighting at the showroom's lowest settings (lightmaps, probes, reflections, occlusion; about a minute and a half per generation at the default size on a software adapter); both run on request. |
| `city` | A large world to prove against: a Manhattan-style grid of primitives (long avenues along Z, shorter cross streets along X), each street segment two meshes, 14 triangles between them (the asphalt, and the curbs and sidewalks, each with its own textured material projected in world space), each intersection two of 34 between them, rectangular blocks filled with box buildings of up to six stacked boxes (taller toward the core), lamps, signs and traffic signals on the sidewalks, and a barrier at the edge. `size` (metres a side), `objects` (the exact number of entities; the buildings take what the streets, poles and edge leave), `levels` (decks stacked over the avenues on pillars), `seed`, `buildings` (`"boxes"` by default, or `"nolan"`: the committed kit of generated buildings under `games/city/assets/models/kit`, made as `games/city/README.md` says, stands on the lots in place of the boxes. One shared textured material a surface (brick, cut stone, painted metal; `games/city/README.md`, *Surfaces*). Row buildings stand wall to wall along each block's two streets and towers stand free at block ends; one material a surface, so they batch; `objects` stays the exact entity count, the back yards taking the difference as small boxes, and a small `objects` leaves lots empty), `origin` (metres added to x and z, to place the city far from zero) and `navmesh` (bake the tiled navmesh and save it with the scene, so Play restores it; off by default, when the city stays out of the navmesh, since the bake would be most of the game's test) are parameters; `pieces` (a cell size in metres; off by default) cuts the city for streaming with `Editor.SplitScene`, its base and pieces beside `city.scene` and the manifest `city.world.json`, bakes each piece's stand-in (`Editor.BakeStandIns`; `stand_ins=false` leaves them out, to compare without), writes `city_above.scene` (a camera high above the whole city, the walker standing, so the pieces away from it stay stand-ins), and starts from a boot scene whose `streamer.lua` opens the world and drives a walker along an avenue (`walk.lua`; its `Walker` is in the base, given its collider once the base loads, as the streamer needs) — without it the city is one scene, byte for byte as before, though `scripts/streamer.lua` and `scripts/walk.lua` still ship in the project. Scenario `streamed` (only on a city made with `pieces`: the streamer survives the base's load, the pieces near the walker load, the walker walks, the street view draws stand-ins for unloaded pieces, no warnings); the default is 400 m and 3,000 objects. Its six cameras (seven with decks: street, cross street, rooftop, high above, inside a building, a far corner) are the bench's viewpoints, all active in the saved scene, which is what the bench reads; Play (its `Start` turns the rest off) and the shots keep the street one. Scenario `layout` (the entity count, the one Play camera, the asphalt and curb heights, and with `navmesh` a straight walk down an avenue over a tile border; with `pieces` it opens the whole `city.scene` first). Scenario `surface_cache` (under the cache's light alone the avenue shows no step from 9 to 70 m off, through three of its rings). Scenario `solid` (`buildings=nolan` only: a ray meets each building from the front at street level and at half its height, and from above at its roof). Full size, for a world loaded in pieces: `make game NAME=city ARGS="--param size=1000 --param objects=50000 --param navmesh=true"`, then `make import PROJECT=target/games/city` (a generated game's textures are not imported yet, and `make bench-ab` refuses an un-imported project), then `make bench-scenes PROJECT=target/games/city` or `make bench-ab PR=<n> PROJECT=target/games/city`. **Streamed against one scene:** both walk the same flythrough (`scripts/walk.lua`: the street camera, and the streamed city's walker with it, 300 m down an avenue and back; `walk` sets its speed in m/s, 6 by default), one lap being 6,000 ticks at 6 m/s. One scene: `make game NAME=city ARGS="--param size=1000 --param objects=50000 --param navmesh=true"`, `make import PROJECT=target/games/city`, `make bench-scenes PROJECT=target/games/city SCENES=city WALK=6000`. Streamed: `make game NAME=city OUT=target/games/city_streamed ARGS="--param size=1000 --param objects=50000 --param navmesh=true --param pieces=64"`, `make import PROJECT=target/games/city_streamed`, `make bench-scenes PROJECT=target/games/city_streamed SCENES=city_boot WALK=6000`. **Stand-ins:** the view from high above is `make bench-scenes PROJECT=target/games/city_streamed SCENES=city_above WALK=600`; without them, generate a second city with `OUT=target/games/city_bare` and `--param stand_ins=false` added to the streamed command and run both benches on it. Rows: `draw_calls`, `stand_ins`, `wall_ms`, `gpu_mb`, `rss_peak_mb`. |
| `fruit` | A slice-the-fruit arcade game in 3D: rigidbody fruit and bombs thrown in bursts on a no-collision layer, a mouse swipe hit-tested on screen against the moving bodies, a cut splitting a fruit into two halves with a juice burst, lives, score, combo, a game-over banner and zimmer sounds; scenarios `slice` (injected swipe), `bomb`, `miss`, `waves`. |
| `grove` | Trees and grass, for wind, levels of detail and foliage light: a hill of seeded trees from primitives (a tapered trunk, `Cutout` leaf cards that let light through) under one `plant_sway` shader, TAA on, grass on it (`GrassRenderer`), and a path, masked bare, over it at a walker's eye. Scenarios: `wind` (the wood's pixels move over a sway, and not at strength 0; its `windy` and `calm` shots; the hill's grass is counted before it, in `grass`), `fade` (more of the wood is drawn while its `LODGroup`s cross-fade than with fading off, and what each costs is logged; its `fade_on` and `fade_off` shots). Each tree is an `LODGroup` of three levels: the second has a third of the cards, the last is its kind's picture (`Editor.BakeImpostor`; two levels without a GPU adapter). Each kind names one shape for rays (`Editor.BakeRayMesh`), which nothing traces until a volume asks. Scenario `rays` turns the surface cache on and checks that the wood's ray tree holds one shape a tree. `--param trees=5000` widens the hill to hold that many (300 by default, on 1.3 hectares); `--param grass=20` is its clumps a square metre (12 by default) and `--param reach=100` how many metres off they are drawn (40 by default); `seed` is the other parameter. It stays out of the navmesh, whose bake would be most of a load. Its scenarios and shots draw at 640x360, since most of its test's CPU time is pixels |
| `lab` | The renderer's hard cases, one room each (24 m apart along X), from primitives and Snyder textures, each with a scenario that reads pixels (`Harness.Mean`, below) and `Debug.Stats` counters at a fixed exposure, so a renderer change is proved on lavapipe without a game project, and `make bench-scenes` / `make bench-ab` on `target/games/lab` time it (`make import PROJECT=target/games/lab` first, as for `city`). **Viewpoints** (seven cameras under `Viewpoints`, each with its own `PostProcessing` volume; all active in the saved scene, Play keeps the first, and each scenario but `baked` switches to its room's camera; `shots.lua` has the same seven; the bench reports these seven plus 12 navmesh points): `mirror` (-0.5, 1.6, 0) looking -X at a flat mirror (SSR *Mixed*) that shows a red metal window frame and three rafters behind the camera; `floor` (27.5, 1.2, 0) looking -X at a glossy non-metal floor (roughness map, dark planar albedo, a bright panel on the east wall in its probe) and a mirror panel (the `floor` scenario tilts it up, so the floor the panel reflects is below the frame); `metal` (44.5, 1.6, -3.5) at a steel sphere and a brushed metal panel in a green room under a reflection probe, SSR off; `movers` (71.5, 1.6, 0) looking -X at a mirror that shows an emissive cube and ball swaying behind the camera, `trace_dynamic_objects` on; `lamps` (92, 1.6, 0) looking +X in an open-roofed room at three baked area lamps, two point lights and the scene's one sun with four cascades over two dynamic pillars; `doorway` (124.5, 1.6, -4) in a dark room lit through a doorway by the lamp of the next, the surface cache on and SSR *Mixed* too; `walls` (144.6, 2.4, -10.5) at a lit and a dark half either side of 10 cm of wall with a door in it, open to the south, a pane set back in the lit half's far wall, the surface cache on. The sun lights the two open-roofed rooms; the others are closed to it. Scenarios: `mirror` (frame bars and a rafter in the mirror are red, bars over half their direct brightness, no sun leaks into the closed room, no static ray tree rebuilt after the first frame), `floor` (the strip of floor the mirror shows, which the camera does not see, matches the same spot seen directly from the reflected ray's line, within 25%), `movers` (the mirror shows the movers only with `trace_dynamic_objects` on; `ray_moving_rebuilds` 0 off and at least 1 on; a mover rebuilds no static tree), `metal` (both metals show the probe's green), `lamps` (both pillars' shadows are darker than the floor beside them; a point lamp's floor darkens with it off), `doorway` (the dark room's wall is lit, and tinted by the other room's red wall, only with the surface cache on), `walls` (under the cache's light alone: the dark half stays dark from 5, 25 and 50 m, a still view moves by 2 levels at most in 60 frames, the door lets light in only while open and leaves no blotch, a lamp's new colour takes over within ten frames, a wall shows no smudge beside a pane), `baked` (a small lightmap bake in the scenario: the floor under the area lamps is brighter than the floor far from them, and stays with them off). `baked` leaves its own `lab_baked.scene` in the project, so after `make game-test` pass `SCENES=lab` to the bench. Thresholds carry what they were measured on, lavapipe; the scenarios also pass on an RTX 2060 (Vulkan). `--param bake=true` bakes the whole scene's lighting in the recipe. |
| `runner` | An endless runner: a kinematic runner at rising speed in three lanes (jump, slide, lane change), a following camera, seeded chunks built ahead and destroyed behind (the entity count stays flat), crates and barrels dropped as rigidbodies that settle the same way every load, dust, sparks and a trail, a crash on any hit, a distance counter; a dodging bot (`runner/bot.lua`) drives four scenarios and two in-run shots. |
| `showroom` | Lighting and reflections in one interior room: a polished floor (SSR from a minimum smoothness of 0.1), a mirror, a clear and a tinted glass pane, a drinking glass before the mirror, a lacquered pedestal (`ior`, `KHR_materials_specular`), an emissive sign, an energy ball that bends the room behind it (a `custom` shader block reading `scene_behind`), daylight through a window, a turned box and a sphere reflection probe, six light probes and a ball rolling through them with a proxy volume, a placard on a world-space canvas by the pedestal and a marker label (`RectTransform.SetWorldAnchor`) over the drinking glass. Scenarios: `load`, `ball` (its probe light rises in the sun), `probes` (the volumes drawn as gizmos), `bake` (only with `--param bake=true`: a tiny Generate Lighting, applied on load). |
| `smoke` | The generator's own proof: a floor, a crate with a Snyder texture, a looping zimmer blip and `mover.lua` sliding it along +X, a sun, a camera; one scenario asserting the crate moved, two shots. |
| `sparks` | Particles, to look at and to time: fifteen stations along X, from primitives but for two, under a dim sun and a fixed exposure, each with its camera under `Viewpoints` named as the station (all active in the saved scene, so `make bench-scenes ... VIEW=<station>` times one; without `VIEW` its rows average every viewpoint; Play keeps the first): `campfire` (additive flame and embers under lit smoke), `chips` (a panel blown to `chips` `Gpu` mesh particles that bounce and come to rest, 3000 by default, every 240 ticks), `collide` (`Gpu` sparks bouncing on a flight of stairs; about `load` of them), `debris` (mesh particles of a `Cpu` emitter bouncing on the floor), `dissolve` (a loop of 15 s: Blender's monkey turns to dust from one ear across, the `Dissolve` shape, then grows back from the middle of its face as motes settle on it), `dust` (a burst slowed by drag), `embers` (hot motes over a bare floor, each carrying a point light, at most `lights` of them lit at once), `explosion` (every 200 ticks a flash, a fireball that turns to smoke, sparks, a ring of dust along the floor, mesh debris and a point light that dies away), `load` (one `Gpu` emitter), `muzzle` (a muzzle flash and stretched sparks off a plate), `sand` (a loop of 16 s: a sandcastle, a model of its own, crumbles into `Dissolve` grains that land on the static scene while a mound swells under them, then rises off it by another mask), `smoke` (two lit, soft streams crossing), `static` (`Gpu` sparks landing on stairs through the ray tree, `collision_source = "Static"`), `surface` (a swaying dummy burning from its own surface, the `Mesh` shape) and `trails` (bouncing embers, each drawing a trail). A station is a file in `scripts/stations/` named in the sorted list `scripts/stations.lua`; its `x` is its own, and the recipe stops, naming both, when two stations share one. It has no `shots.lua`, whose shots are drawn in edit mode, where no emitter draws: scenario `stations` takes each station's shot in Play and checks that its emitters hold particles and change its view; `quality` checks light in the flame and none beside it, and the same picture for the same seed from a `Cpu` and a `Gpu` emitter (the explosion's fireball too); `explosion` checks the floor lit at the blast and by nothing once the light has died, smoke still in view after the flash, and the next blast; `loops` checks the phases of the `dissolve` and `sand` loops tick by tick, that each meets itself at the seam, and that the sun's shadow of the sand's mound sinks with it. `load` (2000) is the particles of the `load` station, and about what `collide` holds, `lights` (8) the `embers` station's particle lights (0: none), and `seed` the other parameter. To time 100,000 on a desktop: `make game NAME=sparks ARGS="--param load=100000"`, `make import PROJECT=target/games/sparks`, `make bench-scenes PROJECT=target/games/sparks SCENES=sparks VIEW=load`, whose rows are the `load` station's view alone (the report of all viewpoints takes at most eight cameras, so the last seven are timed with `VIEW`). |
| `taa` | What temporal anti-aliasing finds hard, from primitives, for `make taa-quality` (*TAA's quality*, below): five stations 60 m apart, each with a view (an empty entity of that name holding the camera's pose): `leaves` (90 alpha-tested leaf cards against the sky), `water` (a calm transparent plane, thin posts and a finely checked wall beyond it), `glasses` (transparent tumblers and bowls before chrome and glazed balls and a checked wall), `bars` (24 bars 6 mm wide before a light wall) and `strip` (8 mm emissive strips, bloom on, in a dark room). Nothing in it moves, so whatever changes in a still view is the anti-aliasing's. No scenarios; a shot of each view. |
| `tetris` | A 3D falling-blocks puzzle: held/tapped input with repeat timing on the fixed tick, a HUD with layout groups (stats column, 4×4 next-piece grid), many small lit cubes spawned and moved every few ticks, cleared lines bursting as rigidbodies then despawning, a pulse light, zimmer one-shots and a loop; scenarios clear a line, play to game over, and replay one seed twice for the same board. |
| `topple` | Physics at scale and its determinism: five levels of box and plank stacks, jointed box figures (powered joints that go limp into ragdolls on a hard hit) and explosive barrels (`Damage.ApplyRadial` with impulse) that the player topples with thrown balls, the fifth with a shelf of vases and a stack of crates that break (`shatter`: one shot, one dropped, three in a blast); scenarios prove the levels settle, a throw clears a level, a click throws at what the cursor is over (`click`, through the input path), a blast reaches exactly its radius, and a replay is bit-identical. `pile=16` is a 1,498-body pile. |

Between them, the games use every UI component and widget script the engine ships:
the `ui-coverage` rule (`docs/linting.md`) names a part no game's recipe or scripts
use, so a new one goes to the game it suits.

```sh
make game NAME=smoke                       # → target/games/smoke/ (this worktree's own)
make game NAME=smoke ARGS="--param size=40"
make game NAME=smoke OUT=~/games/smoke     # somewhere else, e.g. to open it:
cargo run --bin rusty -- --project ~/games/smoke  # the editor on it
make game-test NAME=smoke                  # generate, prove it deterministic, play, shoot
```

`make game-test` generates the game, moves it aside, generates it again at the same
path and compares every file; then runs each `scenarios/*.lua` as `play` does, on
the project's startup scene, replays the demo each run recorded (a step of its
own, `scenario <name>'s demo replays`, results in `cache/test/<scenario>/replay/`:
one that diverges fails, since a scenario's every act on the world is recorded),
and takes the shots. A shot is drawn in edit mode through the main camera, moved
to the shot's pose, with every other screen camera off (render-texture cameras stay on),
so each shot has the main camera's lens and post-processing, at 1280x720 unless it
names a `size`: a smaller one makes a game costly to draw cheaper to test. It prints one `ok`/`FAIL` line per
step, under a run that failed the expectations that did (or the error that ended it), and exits 1 when one failed. Results go to the project's `cache/test/<scenario>/`
(`results.json`, `console.log`) and the shots to `cache/test/shots/<name>.png`; open
them with `Read`. A shot fails only when it is all one colour, or the same bytes as
another PNG there (a scenario's included), and then both are named: rendering changes too
often for a golden image to hold, so the shots are for looking. Without a GPU or
lavapipe a shot is logged as skipped, as every GPU test skips. The same command runs
locally, in a worktree and in a cloud session: every clone has `games/`, and each
worktree writes its own `target/games/`. `gpu::test_games` runs `game --test` on
every folder under `games/` in the full run of `main`, one test per game so nextest runs them side by
side (#2070).

**Each game has a budget of CPU time, counted in yardsticks** for `game --test` at its
defaults (`BUDGET` in `tests/gpu/test_games/mod.rs`). The test reaps the `game` child
itself and reads its user + system time, so a busy machine slows a game's clock but
not its count. Bare CPU seconds still move with load (a shared SMT core, all-core
clocks, a contended cache), so the test divides them by a **yardstick**: the median
CPU time of the engine's own work, 240 ticks of the default scene in a fresh headless
harness (`tests/yardstick.rs`), which a test thread samples in slices
for as long as the game runs, meeting the same load in the same window. The first tick,
which bakes the scene's navmesh, is left out: timed, a faster bake would shrink the unit
and put an unchanged game over its budget, and a slower one would hide a game's growth. A game's CPU
is mostly its sim's tick, so a slice of the same code meets load as the game does,
where a synthetic loop met it far harder. The sampler sleeps 1.5 s between slices of
about 0.2 s (plus the harness build and that first tick, untimed), so it costs under a fifth
of one core beside the game. **The yardstick cancels about four fifths of a machine's load, not
all**: on an 8-core SMT desktop `runner` read 1.15× its yardsticks beside a full-parallel
cold `cargo build`, where its CPU time rose 1.92×. The bar of 1,000 is one for every game,
about twice the heaviest, `grove` (`BUDGET`'s comment has its count): a CI runner has read
1.6× what a container does, so a game needs that room to pass wherever it lands.
**A game past 75% of its budget passes and warns**, in its test's log and in CI's job summary
(`warning: <game> used … yardsticks, …% of its budget`, `rusty_test_support::near_budget`):
make it cheaper in the change that brought it there, before another machine fails an
unrelated pull request.
A game over budget fails by name with its CPU time and its yardsticks, so the game
whose defaults grew is the one made cheaper. Wall time is only a hang guard: a game
still running after `HANG` (450 s) is killed and fails as hung. CPU time counts every
thread, so a game that renders on lavapipe can use more CPU than wall time. Longer
runs go behind a `--param`.

**Re-measuring the budget:** every test game's test prints its line in each log, passing
too (`<game>: game --test used … s of CPU … N yardsticks of … s (… slices …)`), so
`cargo nextest run --locked --features dev -E 'test(/test_games::/)'` locally, or any
CI log, gives each game's count. The bar is placed by the heaviest game: about twice its
highest container count, so that count times the 1.6 a CI runner has read still lands under
the bar. The warning sits lower, at 75%, because the same code reads that much higher on a
slower machine: the heaviest game can warn there with nothing changed, which is the cue to
make it cheaper. It catches a game that grows past it, not every growth: a game at 400 in a
container can grow by four fifths before it warns there.

**Adding a game** is adding its folder and its line in the sorted `games!` list of
`tests/gpu/test_games/mod.rs`; a folder with no line fails that file's check, naming it:

```text
games/<name>/
  recipe.lua       builds the project: scenes, materials, textures, sounds
  scripts/         the game's behaviours, copied into assets/scripts/
  assets/          files the game commits (the city's building kit), copied into assets/
  scenarios/       headless play-tests, in play's scenario format
  shots.lua        returns { { name =, position = {x, y, z}, target = {x, y, z} }, … },
                   each with an optional size = {width, height} in pixels
```

**What several games share** lives once in `games/shared/` (the shooter HUD:
`hud.lua`, a screen canvas built by script and fed through `Scene.GetScript(id,
"hud")`, and `hud_cameras.lua`, the stacked viewmodel camera and the minimap camera),
never in `engine/scripts/`, which every project gets. The generator copies the folder
into each game's `assets/scripts/shared/`, so a game attaches both by a path inside
its own project (`Scene.AddScript(id, "assets/scripts/shared/hud.lua")`); nothing
`require`s them, since a `require` would load a second table no `Start` runs on. `make bench`'s yard is no generated game, so it keeps a copy in
`tests/fixtures/project/scenarios/bench/`, which `bench::hud_tests` holds
byte-equal to the source: edit the source, then copy it over.

- **The recipe is Lua on the one API surface** (`docs/api/`): `Scene.New`,
  `Scene.CreateEntity`, components, `Texture.*`, `Sound.*`, then `Scene.Save` and
  `Application.SetStartupScene`. It runs in edit mode, as one console command of a
  `session` on the freshly made, seeded project (`dev::game::generate`). Something a
  recipe cannot do is an API gap: file it, never work around it in the generator.
- **Parameters** arrive as the chunk's argument (`...`), a table of the
  `--param key=value` pairs: `true`/`false`, numbers (whole ones as integers) and
  plain words. The recipe holds the defaults, which are what CI runs, and refuses a
  key it does not know (`games/smoke/recipe.lua` shows the four lines).
- **Deterministic**: the same recipe and parameters write the same bytes. Draw from
  a `seed` parameter (`Texture`'s and `Sound`'s `seed`, `Random`), never a clock.
  The check leaves a scene's bake reports (`<scene>.bake/`) out: they record when
  and how long a bake ran, by design, while the baked data they describe is compared.
  It leaves the engine's pipeline cache (`cache/pipelines/`) out too: a recipe that draws
  writes it, with bytes from the graphics driver that differ from run to run.
- **Every test game is 3D**, and has no lightmap bake by default: a `bake`
  parameter may offer a tiny, lowest-resolution one, off unless asked for.
- The generator clears its output folder before writing, but only one it made
  (it holds `.test-game`): `OUT` naming any other non-empty folder is refused.

## A costly step's budget

One engine step that costs a hitch has a budget of CPU time in CI, in the test games'
yardsticks (*Test games*): a change that makes it several times slower fails
`tests/step_budget/`, not the next desktop bench. No renderer runs. A step is one row of
`steps!` in `tests/step_budget/mod.rs`, named as its `make bench-scenes` row without the
unit:

| Row | What it runs | Read | Budget |
|---|---|---|---|
| `nav_tile_rebuild` | a door opens or shuts in a tile as busy as the full-size `city`'s busiest, and `sync_changes` rebuilds the tile | 0.63 to 0.93 | 2.3 |
| `nav_first_path` | the first path after it, into the next tile, on 64 tiles | 0.014 to 0.021 | 0.045 |
| `stream_change_max` | the longest tick from a streamed piece of 290 objects joining, then leaving, until its navmesh is settled, the load on a worker (the bench's row also holds the drawing) | 0.06 to 0.08 | 0.25 |

- **Read** is the range over ten runs in a 4-vCPU container, idle and loaded. A budget is about 3× the
  usual reading, so noise passes and only a larger regression fails; a smaller one is
  `make bench-scenes`' to find.
- The test is a debug build: its milliseconds are not the bench's, and only the yardsticks
  compare. The step runs seven times, each beside a slice of the yardstick, and the medians
  are compared. Only the test's own thread is counted.
- **Where a step has a count, a test holds it exactly beside the time**, since a count never
  flakes: `NavigationGraph::last_rebuilt` says how many tiles a door rebuilt and how many
  cells it rasterised, one tile and its erosion's margin.
- Each log carries every row's line, passing too. **Adding a step** is a line in `steps!` and
  a function that sets it up once and returns the closure that runs and times it
  (`yardstick::spent` around the step alone); set its budget from ten runs, and see it fail
  with the slowness it guards against put back.

## A still scene's budget

A frame of a scene where nothing moves has a budget of **work**, in counts that no
machine's speed changes, so work redone though its inputs did not change fails CI
(`tests/gpu/stills/`). The counts are `render_passes`, `compute_passes`,
`buffer_writes`, `bind_groups_created`, `textures_created`, `buffers_grown`,
`lists_remade`, `texture_copies`, `texels_copied` and `surface_cache_rays`.

- **The scenes** are test games (*Test games*), built by their recipes, their saved scene
  drawn with no sim tick. One is the lab from its doorway room, whose camera runs the
  surface cache. Each one's line is in `budgets.rs`, held **both ways**: a count
  over it fails, and so does one under it, so a budget lowered by a change is lowered in
  that change. Raising one takes a reason on its line. A failure names the count, the
  scene and the call sites that did the frame's work (`render::test_gpu::sites_of`).
- **One count has a band:** `surface_cache_rays` is held within 5 % of its line, both ways
  (`RAYS_BAND_PERCENT`, `budget.rs`). It is read back from the GPU and drifts from frame to
  frame and between adapters, so no exact number holds on two of them; the most of the held
  frames is what is compared.
- **A stepped scene** (`tick.rs`, no GPU) holds a paused animator, a skinned mesh and a
  canvas, with nothing moving: each tick's `poses_sampled`, `skin_palettes_built` and
  `ui_layouts_computed` (`Debug.Stats`) are held both ways too.
- **`lists_remade`** counts the renderer's kept lists made again. Each is a row of
  `KeptList` (`crates/render/src/gpu/ops/remade.rs`) and a `remade` call where its making
  starts, whether or not the result differs: **a new kept list adds both**, or nothing sees it redone every frame.
- **A feature that is off costs nothing** (`off/`): each post effect, configured and
  switched off by its own flag or the player's option, counts what one that never had it
  counts, and each lighting switch what a scene without the thing it switches does. A new
  effect or option is a row in `off/features.rs`; a test fails without one.
- **It does not see GPU time inside a pass**: a shader that does more work a pixel counts
  the same. That takes a desktop timing (`independent-review`, *Steering, by nature*).
- The counts are pinned on lavapipe, which CI draws with. An adapter that culls, primes
  or compresses otherwise may count differently; only the rays have a band for it.

## Performance budgets (frame stats, #433)
A scenario can assert on performance the same way it asserts on behaviour. The harness
records frame stats every tick (see `Debug.Stats` in `docs/api/Debug.md` for the
metric list); `Harness.Stats()` returns them and `Harness.AssertBudget` turns limits
into expectations:

```lua
Harness.Step(300)                      -- 5 s of play
Harness.Screenshot("out/arena.png")    -- render counters exist only on rendered frames
Harness.AssertBudget{ draw_calls = 2000, lights_dropped = 0, fixed_update_ms = 4 }
```

- **What is checked:** each metric's **worst frame** so far must be `<=` its limit. Each
  budget is one expectation in `results.json`, in metric-name order; a failure names
  the worst frame and the average (`budget draw_calls <= 2000 exceeded: worst frame
  2412.000, avg 2398.500 over 1 frames`).
- **A metric that was never measured fails** and lists the ones that were — a
  `draw_calls` budget in a run with no `Screenshot` is a mistake, not a pass.
- **Counts are deterministic, timings are not.** Budget counters (`draw_calls`,
  `triangles`, `lights_dropped`, `entities`, …) for a regression guard that must hold on
  every machine; on a camera the GPU occlusion cull draws (`gpu_occlusion_culling` `"On"`, or `"Auto"` where it chose to), `triangles`,
  `hiz_culled`, `hiz_late`, `hiz_depth_triangles` and `cluster_culled` are read back from the GPU a frame or so late, so budget
  them with room; so are `grass_clumps` and grass's share of `triangles`, under any preset. A `_ms` budget measures *this* machine — CI runners are slow software
  adapters — so keep it generous or for local profiling only.
- **Where the numbers land:** `results.json` gains a `stats` block with the counts only
  (`frames`, `drawn_frames` and the count metrics), so a replay stays byte-identical; `<out_dir>/stats.json` holds everything, per-system
  timings included.
- Budgets are **opt-in per scenario**, never a CI gate of their own.
- `Harness.Mean(x, y, w, h)` returns `r, g, b` (0 to 255): the mean colour of a rectangle of the frame the last `Render` or `Screenshot` drew, as the PNG holds it: **display-encoded, after the post effects and tonemapping**, so it is no scene-linear radiance and moves with the volume's exposure. `x` and `y` count from its top left as in the PNG; a negative one is an error (as is a rectangle wholly outside the frame), a rectangle partly outside is cut to the frame. It returns nothing where no frame was drawn (no GPU adapter), so a scenario that reads pixels skips there as a shot does. The Game view is 1280x720 unless `play --size` says otherwise; `Camera.WorldToScreen` (bottom-left origin, so `row = height - sy`) finds where a world point lands.
- `Harness.Render()` draws the current frame without writing a PNG — the cheap way to
  get render counters and GPU time (`gpu_ms`, `gpu_passes`, #835) every tick.
- **The live window is measured too** (#2205): in a `dev` build every frame the
  editor or the player draws records its render counters, `renderer_ms`, GPU time
  and its wall-clock `wall_ms` / `fps`, so an agent attached with `session-mcp
  --attach` profiles the frame the operator is looking at with
  `Debug.Stats{ window = 120 }` (the last 120 drawn frames, edit mode's too), the
  table the Game view's **Stats** overlay shows; `Debug.Stats()` keeps Play's frames
  alone. No second process, no scenario file.

## Benchmark: `make bench` (#835)
Measure before optimising: `make bench` runs
`tests/fixtures/project/scenarios/bench/bench.lua` in the fixture project
(`play --project tests/fixtures/project`, #829), a **shooter-shaped worst case** on
the default fy_pool_day yard, and prints a short report in the terminal. The yard
is the fixture project's startup scene, `assets/scenes/default.scene`, which `play`
loads from disk (#1343). It is gitignored and seeded through the seed manifest,
which keeps a local edit, so an edited copy changes what the bench measures. A
deleted copy is not seeded again (#1618): to measure the default again, delete it
and remove its `assets/scenes/default.scene` line from the fixture's `.seeded`
(only that line: the others record the seeded scripts).

- **the scene** — 50 skinned soldiers (a procedural 16-bone, ~12k-triangle rig with a
  walk cycle and hitboxes) walking the navmesh with a Lua brain each (patrol + a
  line-of-sight raycast per tick, `bench/enemy.lua`); 32 realtime point and spot
  lights, 8 flickering like muzzle flashes (`bench/flicker.lua`) and 6 casting
  shadows; 256 decals; four smoke columns; the sun's shadows; a shooter's HUD
  and viewmodel (`bench/hud.lua`, the byte-equal copy of `games/shared/hud.lua`: health, ammo, crosshair, a
  minimap camera into a render texture, an FPS text rewritten twice a second,
  floating damage numbers, a hit flash, and a gun on a stacked `DepthOnly` camera),
  fed a firefight's changes every tick by `bench/hud_feed.lua`. The
  Player stands 3 m in from its spawn, so the camera looks down the whole yard.
- **the run** — two measured windows of one run, each stepped and rendered at
  1280x720. **The quiet window**: 60 warm-up frames, then 600 measured ones
  (`Harness.LoadStress{…}` then `Harness.Bench(600)`), the yard as it stands: what
  a level costs while nothing is spawned, destroyed, re-parented or toggled, so a
  result kept until its inputs change is measured at its best. **The firefight
  window**: then `bench/firefight.lua` starts, a script whose `Update` does what
  about four automatic weapons ask every tick through the API a game uses: 4
  prefab instances spawned (`bench/casing.prefab`, a box with a Collider and a
  Rigidbody; one under a soldier's `hand_r` bone, kinematic) and 4 destroyed after
  30 ticks, 2 of 8 muzzle-flash meshes toggled (`Scene.SetActive`), 1 decal stamped
  and its oldest past 64 removed, a pickup re-parented between two holders, and 4
  shots: a `Physics.RaycastAllNonAlloc` from each shooter's muzzle to the
  Player's chest, the first hit not on the shooter's own rig taken (as a weapon
  does: its hitboxes surround the muzzle), the decal stamped where the first
  lands. After 120 frames, when its live entity and decal counts hold still,
  600 more are measured (`Harness.Bench(600, "firefight")`): the same rows, named
  `firefight.<row>` (`firefight.cpu_ms`, `firefight.cpu.follow_bones`,
  `firefight.render.<stage>`, …), where such a result's invalidation costs.
  Nothing of the firefight exists during the quiet window, so its rows compare
  with every report kept before it. The counts are constants at the top of
  `firefight.lua`.
- **the report** — per row the average and p95: `frame_ms` (the CPU time of the
  tick, `GameWorld::tick`, as measured, from after its play transition, so
  entering Play, a load, is in no tick's time: the schedule and the tick's own work
  around it), `cpu_ms` (the same at a fixed reference CPU clock, below) and
  `cpu_clock_pct` (the CPU clock it ran at), `renderer_ms` (CPU time recording the
  frame, at the reference CPU clock, below), `renderer_raw_ms` (the same as measured)
  and `renderer_clock_pct` (the CPU clock the draw ran at), `wall_ms` (the frame end to end on the wall: from its sim
  step's start to the GPU going idle at the end of its draw. One definition for
  every round, `editor.wall_ms` too: it ends at the GPU's idle, before the bench's
  own readbacks (the settled exposure, the timestamps, the stats' recording), and
  leaves out what `frame_ms` leaves out of the tick (`loads_ms`, `taps_ms`,
  `probe_ms`), the clock probes and the bench's pose; sampled only for a frame
  that was drawn. It is `frame_ms`, `tick_outside_ms` (the rest of the sim step),
  `renderer_raw_ms` and `draw_outside_ms` (the rest of the draw: the CPU's wait for the GPU, and
  what runs beside the renderer) added up. The one row that moves when a change shifts *when* the GPU
  starts or how long the CPU waits on it, which can leave `frame_ms`,
  `renderer_raw_ms` and `gpu_ms` level; a raw time, so it moves with
  `cpu_clock_pct` and `gpu_clock_pct`, and the clock warnings name it beside
  `frame_ms`. It is **not** the windowed game's frame time: the bench draws one
  frame after another offscreen, each finished before the next steps, with no
  present and no frame overlapping the next; `Debug.Stats{ window = n }`'s
  `wall_ms` is the live window's), `gpu_ms` and `gpu.<pass>` (GPU time
  at a fixed reference clock, below; `gpu_ms` is the passes' sum, busy time only,
  and `gpu.other` untimed GPU work inside a submit, where a pass left untimed
  shows, scaled like the rows), `gpu_between_submits_ms` (the GPU waiting for the
  CPU from one submit's timed work to the next's, with a command at a submit's
  edge, **as measured**: a wait does not follow the GPU's clock; the `gpu.` rows
  and it add up to the frame's timed span), `gpu_raw_ms` (GPU time as measured) and
  `gpu_clock_pct` (the clock it ran at, % of the reference), `draw_calls`,
  `triangles`, `stand_ins`, `culled_entities`, `lights_dropped`, `cluster_lights_dropped`, `lights_culled`,
  `decals_visible`, `decal_cluster_refs`, the GPU occlusion counters `hiz_tested`,
  `hiz_culled`, `hiz_late`, `cluster_tested`, `cluster_culled` (all but the two tested
  ones are read back without waiting, so they describe a frame or so earlier, `docs/api/Debug.md`;
  so is `triangles` on a camera the cull draws: its culled passes' share is read from their
  indirect draws), and
  the frame's GPU calls `render_passes`, `compute_passes`, `submits`,
  `bind_groups_created`, `buffer_writes` (counted through `render::gpu::ops`, as
  the quiet `textures_created`, `buffers_grown`, `pipelines_built`, `lists_remade`,
  `texture_copies` and `texels_copied` are; a
  render-CPU fix whose timing moves inside the spread proves itself by these).
  **Those are the counters every table prints; the bench reports every counter.**
  The rows are derived, not listed: every `Debug.Stats` key
  `core::frame_stats::is_counter` classes as a count (every key not a timing) is a
  row, the frame's render counters and then the tick's (`entities`, `bones`,
  `changes_<channel>`, …), so a counter is in the bench the moment it is recorded.
  Each is the window's average: a 0/1 counter's is the share of frames it was set
  on (0.0015 is one frame in 660; the table prints three decimals), and one first
  recorded partway through (a change channel that opens late) counts as zero on
  the window's frames before it. Each window samples on its own, so a counter
  first recorded in the firefight window averages over that window's frames and
  has no row in the quiet window (absent there, not zero). A window in which a
  streamed piece activated (world streaming) also has `stream_activation_max_ms`,
  the longest tick that activated one, at the reference CPU clock: a piece too
  big to activate in one tick shows there. Beyond the
  ones named above a counter is **quiet**, in every window: the report file
  (`bench.json`, its `firefight.<row>` rows too, and `<scene>.json`, its rows
  marked `"quiet": true`) holds it always, the printed table only when its average
  changed against the run it is compared with, a window's against that window's
  rows (or that run lacks it: *absent on the last run* under `make bench`, *absent
  in last* or *in before* under `bench-scenes`), and one line a table counts the
  rest, naming that run; against a run that never measured the window (the
  firefight's, the first time) no quiet counter prints. `bench-ab`'s table
  prints a quiet counter only where `main` and the PR differ, and counts the
  identical ones. Then
  where the CPU time went, by name:
  `cpu.<system>` for every system the schedule runs, named as it registers them
  (`update_scripts`, `step_physics`, … at the reference CPU clock), with
  `cpu.flush_bounds` (the collider-AABB flush after each stage, summed over the
  stages) and `cpu.other` (the tick's work outside every system: publishing
  input and finished async loads, the UI textures' sizes, the camera, shader-time
  and audio sync, an async load's start, the schedule's dispatch and timer
  overhead), together summing to
  `cpu_ms`; beside them, in no sum, `taps_ms` (the demo recorder's taps, `make
  bench` only: `bench-scenes` records no demo) and `probe_ms` (the stats' own
  bookkeeping: the world counters read at the frame's end and the tick's rows
  recorded), since `frame_ms` and `cpu_ms`
  time only what a shipped, windowed game does on its tick (`docs/api/Debug.md`,
  `frame_ms`); and `render.<stage>` for every stage of the renderer's frame, at the
  reference CPU clock as `renderer_ms` is and summing to it: `setup`, `assets`, `prepare`, `realtime_probes` (the realtime
  reflection probes' faces and prefilter steps, #3021), `extract` (the retained scene's
  update), `shadows` and `shadow_gather` (the sweeps' caster gather, cull and
  batch, a lap of its own, so absent from a frame that gathered no caster: no shadow sweep
  ran, or the atlas's ran with nothing casting per frame), `render_textures`, `ui` (its layout and its draw),
  `stack`, then each per-camera pass by its name in
  `render::draw::camera::CAMERA_PASSES` (`clusters`, `solids`: the per-camera cull
  and batch, `scene`, `transparent`, `post_fx`, …), each summed over every camera
  and render-texture camera. So `render_textures` holds only what drawing the
  render textures does around their cameras: a render-texture camera's own passes
  land in `scene`, `solids` and the other pass rows, beside the screen cameras'.
  Last, `release` (what a scene left behind let go) and `finish` (the
  frame's counters and its GPU timestamps' resolve). Each set ends with an `other`
  row, what no part held: for `render.` and `gpu.` timer overhead, a few
  microseconds, where a stage left untimed would show; for `cpu.` the tick's own
  work above. A report from before `frame_ms` timed the whole tick (#2342) has
  no `cpu.flush_bounds` and a `cpu.other` of zero, and its `cpu_ms` and
  `frame_ms` are the systems' sum, lower by what those two rows now hold: compare
  its `cpu.<system>` rows with today's, and its `cpu_ms` with today's less
  `cpu.flush_bounds` and `cpu.other`; both `make bench` and `make bench-scenes`
  warn when the kept run they compare with is such a report. A report from
  before the stats' own bookkeeping left the tick (#2445) has no `probe_ms`
  row, and its `cpu_ms` and `cpu.other` are higher by about what `probe_ms` now
  holds; both warn of that kept run too. The stages are timed only on frames the dev layer
  captures (`Renderer::time_stages`): the window, the editor and the player never
  pay for them. Every GPU pass prints every run (0 when it did not run), so the
  rows are stable. **The Hi-Z stage is also split into its parts** (#2401), on
  frames a culling camera ran it: `gpu.occlusion.select` (last frame's visible
  set, flagged and compacted), `.phase_one` (that set's depth draw), `.pyramid`,
  `.test` (the instance test and compaction) and
  `.clusters` (the cluster cull, zero on a frame that draws nothing by cluster) and
  `.grass` (grass, clump by clump, on any camera with some in view, with the cull on or off),
  summing to `gpu.occlusion`, with `.clusters` split again into its dispatches
  (#2406): `.clusters_test`, `.clusters_scan` and `.clusters_copy`, summing to it
  and so in no sum beside it (the split adds pass boundaries only: a timed frame
  records the same dispatches, in the same order, as an untimed one): on a frame that timed any part every part is
  sampled, zero when absent, so each is averaged over the same frames and
  viewpoints as its stage; a run that never culls and shows no grass (or has no GPU timing) has no
  `gpu.occlusion.<part>` row at all. And `render.occlusion.hold` (making room for
  the camera, the pyramid's allocation on a resize, and collecting last frame's
  counters), `.test` (packing the instances' bounds, and copying the verdict
  count), `.clusters` (planning, uploading and copying the cluster cull's),
  `.select` (the uploads and binds before its pass, and the pass), `.phase_one`,
  `.pyramid`, `.record` (requesting the counters' read-back and handing the
  cull on) and `.grass` (grass's uploads and its clump cull), summing to `render.occlusion` but for its returns. The stage submits
  nothing: its commands go out at the camera's early flush right after it, timed
  in `render.camera.flush` (with the flush after the scene pass), then the rest
  in `render.camera.submit` between cameras and `render.submit` for the last.
  **The UI stage is split too**: `render.ui.layout`, `.textures` (loading and
  binding the Images' textures), `.mesh` (the canvas meshes and glyph atlases),
  `.sync`, `.shades`, `.uniforms`, `.masks`, then for the overlay pass
  `.pipelines`, `.blur` (the backdrop chain alone), `.groups` and `.encode`; the
  UI records into the last camera's commands, whose submit is `render.submit`.
  **So is the camera's solids stage**: `render.solids.cull` (finding the retained
  objects the camera keeps), `.items` (gathering the kept statics' instances into their
  batches; the draw items of every other object: probes, proxy volumes, motion history;
  mesh particles and the outline's bounds), `.batch` (sorting and grouping the items,
  joining them to the statics' batches, and packing them) and `.upload` (writing the
  instances, joints and object table to the GPU).
  A CPU part is sampled on every frame its stage ran, zero on one that did not
  lap it (`.encode` on a frame that drew no screen UI), so its row is its
  share of the stage and the parts sum to it. A part row sits inside its stage's row, so no sum of `gpu.` or
  `render.` rows counts it. To time the parts, a frame the GPU timer times records
  the stage in a pass per part (`GpuTimer::splits`): a culling camera's stage
  records 3 or 6 compute passes (the cluster cull's three when a batch is drawn
  by cluster) where an untimed frame (lavapipe, a shipped game) records 2, and the
  extra pass boundaries' cost is in the stage's own rows. Under the table come the run's warnings, if any (below).
- **before and after** — the report is kept in `out/bench/bench.json` (and
  `bench.txt`), both windows in one, and each run prints every row's change
  against the last one, a window's table against that window's rows; a row the
  last run did not measure (the firefight's, the first time) reads "absent on the
  last run". A run stopped before a window keeps the last run's rows of it, so
  the kept report always holds each window's last complete measurement. To
  measure an optimisation: `make bench`, change, `make bench`; to measure a pull
  request against `main`, with a floor, `make bench-ab PR=<n> STRESS=1` (*A pull
  request's measured rows*, below). The report names the
  engine that measured it (`engine <commit> content <digest>`, and the last run's
  content when it moved), and warns when the binary's `engine/` is not the one it was
  built with (*Comparing two builds*, above).

It is a **release** build (the first run compiles one, a few minutes), so the numbers
are a shipped game's. It is an **informational signal, never a gate**, and not in
`make gates`: the timings are this machine's, and CI's software GPU has no timestamps
and would make them meaningless anyway. The counts (`draw_calls`, `triangles`, …) are
deterministic — same scene, same seeded scripts, fixed dt — so they match from run to
run and machine to machine, except the read-back ones above (`triangles` among them
where the GPU occlusion cull runs); the timings compare only on one machine. Without
timestamp queries the GPU rows are absent and the report says so.

`Harness.LoadStress([opts])` takes `enemies`, `lights`, `flickering`, `shadowed`,
`decals`, `particle_systems`, `enemy_script` and `flicker_script` (an unknown key is an
error) and must run before the first `Step`, so the spawned scripts load when play
starts. `Harness.Bench(n)` works on any scenario: it steps and renders `n` frames,
prints the report, keeps it in the run's out dir and returns `{ frames, metrics =
{ <row> = { avg, p95 } }, warnings = { <text>, … } }`. `Harness.Bench(n, window)`
measures a later window of the same run (`dev::bench::window`): `window` is a
lowercase word (a-z, 0-9, `_`), measured once a run (either is an error), and
its rows are returned and kept as `<window>.<row>` beside the first window's,
its table printed under its own heading; each window's sums hold inside it, as
the first's do. A `Harness.Bench(n)` starts a new run.

### A project's own scenes: `make bench-scenes`
`make bench` measures one synthetic yard; an optimisation also needs numbers from
real levels. `make bench-scenes PROJECT=<dir> [SCENES=a,b] [RES=WxH] [RUNS=n]
[LOAD_RUNS=n] [BEFORE=<dir>] [PROFILE=1] [IMPORT=1] [SCRIPT=1] [EDITOR=0] [WALK=<ticks>] [VIEW=<camera>]` benches a game project's own scenes, wherever the
project is on disk (`bench-scenes`, `dev::bench::scenes`). `SCENES` names scenes by
their path under `assets/scenes/` without the extension (`levels/a`); by default
every `.scene` there, subfolders included (a folder linked twice is walked once), is
benched, in sorted order. Each scene runs in processes of its own, so its peak
memory is its own, and each of its loads runs in a fresh process. The project is opened read-only
(`Access::Run`, as `play` and the player open one) and never seeded, so nothing is
written into it; a folder missing the project skeleton gets its empty folders, as
every binary's open makes them.

- **one camera's view alone** (`VIEW=<camera>`, `bench-scenes --view`; no `WALK` or
  `PROFILE`): the rows are that view's, not an average over every viewpoint. It runs no editor
  round, so there are no `editor.` rows: that round draws from the first viewpoint. The camera is
  named as in the scene, active and drawing to the screen; another name fails the scene and
  lists those it has. The report goes to `view/<camera>/<scene>.json`, never over the whole
  scene's, and `BEFORE=` compares with the same camera's report in the baseline.
- **a walk instead** (`WALK=<ticks>`, `bench-scenes --walk`; no `PROFILE`,
  `SCRIPT` or `IMPORT`): the project's `assets/scripts/walk.lua` moves Play's own
  camera (attached by the bench where the scene carries none), and the rows are
  over that many ticks after 120 standing, in one process a scene, with one load
  and no editor round. Besides the frame rows: `wall_ms_max` (the longest frame),
  `entities_resident` and `entities_resident_max`, `stream_joined` and
  `stream_left` (scene files that entered or left the World), and
  `stream_change_max_ms`, the longest frame among those where one did and the one
  after each, which pays for what it brought or took (absent when none did).
  `wall_max_tick` is the tick of the walk the longest frame of any kind fell on (the same one
  in two walks is work, not noise), and `wall_max_ticks_after_change` how many ticks after the
  last join or leave (0 on one, absent before the first): a piece's navmesh is built in the
  ticks after its own. `stream_change.<row>` and `wall_max.<row>` split those two frames, each
  row of 0.1 ms or more, in ms as measured (a split's `cpu.` and `render.` rows are not at
  the reference clock): `cpu.<system>`, `tick_outside_ms`, `render.<stage>` and `draw_outside_ms` add up to
  the frame, less the rows left out (a `render.<stage>.<part>` is inside its stage).
  `gpu.<pass>`, `gpu_raw_ms` and `gpu_between_submits_ms` overlap them.
  `rss_peak_mb` is reset before the walk, so it holds no load's peak, and
  `gpu_mb` is the most read at a change or every 60th tick. The report goes to
  `walk/<scene>.json`, beside the viewpoints' and never over it; `BEFORE=` compares with the
  `walk/` report in the baseline, and `SET=` is recorded in it, as for the viewpoints.
- **the viewpoints**, deterministic and unauthored, in this order: every active
  screen camera the scene holds as loaded, before Play's first tick, at its own
  transform, as the only screen camera (one a script turns off in `Start` is turned
  back on for its own window and off again after);
  the player's spawn (the entity named `PlayerSpawn`, else `Player`), at eye height
  (1.7 m) over the floor under it, looking the way it faces; then points on the
  navmesh at eye height, drawn from a fixed seed, each looking along yaws 0, 90,
  180 and 270°. At most 8 positions in all: the cameras first, by entity id, then
  the spawn, then navmesh points for what is left. When the cameras fill all 8,
  the report names what that left out (the cameras past 8, the spawn, the navmesh
  points), each only when the scene has it. A scene with no
  navmesh uses its cameras and spawn alone; one with none of the three looks along
  +Z from the centre of its entities' positions. The report warns in both cases,
  naming the viewpoints it used. A pose is held
  after every sim step, whatever the scripts move.
- **the run**: the scene loads, steps once and draws once (`load_ms`), `LOAD_RUNS`
  times in all (default 3), each in a fresh process: the first `LOAD_RUNS` less one
  only load it, then the bench's own load is the last. Then each
  viewpoint warms up 60 frames and measures 300, at 1920x1080 unless `RES` says
  otherwise, and the round over every viewpoint is run `RUNS` times (default 3).
  The scene's scripts run as in Play, with no input. One GPU clock probe serves
  every viewpoint of a scene. A game that calls `Application.Quit()` ends the
  measuring: the report warns, naming the viewpoint and run, and counts the frames
  really measured (`measured` in the report), which the rows are over.
- **the editor round** (`dev::bench::scenes::editor`, driven by
  `shell::editor::capture::bench`): after the loads and before the timed run, a
  process of its own opens the scene as the editor does, in edit mode and not
  standalone, so Play takes its edit snapshot and Stop restores it. Each of `RUNS`
  runs draws 60 warm-up and 300 measured frames of the editor at the bench's size,
  headless as `make editor-capture` draws it: the Scene tab with its default gizmos
  (the light probes' among them), the scene's first screen camera selected (its
  outline and gizmo draw), the Scene view posed at the scene's first viewpoint
  (above: its first camera, or the fallback after it; its position, yaw and pitch,
  while the lens stays the Scene view's own, as in the editor). Each frame is the
  windowed editor's outside Play, waited on. Then one Play entry, one Stop and one
  save. Its rows:
  - `editor.edit_ms`: the world's edit-mode frame (`GameWorld::edit_frame`: held
    conversions, the UI's texture sizes, model writes followed, skin palettes);
  - `editor.ui_ms`: `EditorUi::draw` and egui's tessellation; it and
    `editor.edit_ms` at the reference CPU clock as `cpu_ms` is (the CPU probe timed
    right before and after both; `editor.cpu_clock_pct` is the clock they ran at); the round's clock moving
    across a run, or `editor.ui_ms` spreading, warns as a viewpoint's does, and so
    does `editor.cpu_clock_pct` moving since the last run;
  - `editor.renderer_ms`, `editor.render.<stage>` (at the reference CPU clock, by
    the CPU probe timed across the viewport's recording, with `editor.renderer_raw_ms`
    and `editor.renderer_clock_pct`), `editor.gpu.<pass>` (the GPU
    rows at the reference GPU clock) and the counters: the viewport's frame,
    sampled as a viewpoint's is, prefixed so they never mix with the game rows
    (`editor.render.handles` is the editor's gizmos, `editor.render.outline` the
    selection's). With no GPU or no timestamp queries (lavapipe) the `editor.gpu`
    rows are absent and the report says so; with no adapter the round has no rows,
    and at a size whose Scene view the editor's panels leave no room (320x180 is
    one) it draws nothing and warns;
  - `editor.wall_ms`: the whole editor frame end to end on the wall (the edit
    frame, the UI and the Scene view's draw until the GPU finished), as
    measured, defined as a viewpoint's `wall_ms` is, for a frame that drew a
    Scene view;
  - `editor.view_w` and `editor.view_h`: the size in pixels the Scene view was
    drawn at (its colour target's), what the panels leave of the window. Every
    per-pixel pass shades it, so a change to a panel's width (the Hierarchy, the
    Inspector, the chrome) moves every `editor.gpu` row alike with no change to the
    renderer. Both rows always print, their change column `=` or the other size,
    never a percentage; when the last run's (or `BEFORE=`'s) view was another size
    in whole pixels, a warning above the table names both sizes and says the
    editor's GPU rows are not comparable pixel for pixel, and `bench-ab`'s table
    opens the scene's section with the same line when `main`'s and the PR's differ,
    keeping the two rows out of its lead. A report
    from before these rows reads as absent: no line;
  - `play_enter_ms` (edit mode to the first Play tick done: the snapshot, Play's
    entry, the first `FixedUpdate`; **not** the texture refresh the editor runs
    before every Play, `asset::texture_import::refresh_all`, which compresses
    changed images into the project: the round leaves it out to write nothing
    there, so on a project whose images changed the editor's Play costs more),
    `play_stop_ms` (Stop to the first edit frame drawn: the restore, the rehydrate,
    the frame, one that probes no clock and reads back no GPU time) and `save_ms`
    (the scene saved into a folder beside the reports, deleted after, as the
    editor's Ctrl+S saves the loaded scene: its bake files are copied there first
    with the world's record of them, so the save keeps them as Ctrl+S does, where
    a Save As would rewrite them): one sample a run, wall clock as `load_ms` is (a
    disk write and an allocation do not shrink with the CPU clock), each with its
    spread; `play_rss_mb` (the resident memory, `VmRSS`, after Play
    entry less before it) is the **first run's** alone,
    what one Play costs a fresh editor: Stop frees the snapshot and the Play scene,
    but the pages stay resident and the later runs' Play re-uses them;
  - `level_change_ms` and `level_change.<part>`: *A level change's rows*, below.

  The round's process is its own, so the game rows' `rss_peak_mb` never holds a
  Play snapshot. Nothing is written into the project: the world's store has no
  file, and Play's refresh compresses no texture, as the harness's. It costs a
  scene about one more viewpoint's measuring, `RUNS` x 360 editor frames, plus a
  load and `RUNS` Play entries, Stops and saves; `EDITOR=0` (`--no-editor`; `make bench-ab EDITOR=0`) skips it. A round
  that fails is said, and the scene is benched without it. A last run without
  the round's rows (an `EDITOR=0` run, or one from before the round) gives them
  no change column, and the rest compares.
- **A level change's rows** (`dev::bench::scenes::level`, driven by
  `shell::editor::capture::bench::level`): after the editor round, a renderer of its own
  plays the scene and loads it over itself through `Scene.LoadAsync`, `LEVEL_CHANGES`
  times (9), the way a window does: prepared on the worker, warmed a slice a frame, its
  first tick in the frame that swaps it. Every frame is waited on until the GPU finished,
  so a row holds CPU and GPU both, where a window's `wall_ms` overlaps them. Each row is
  the loads' average with its spread, and the spread's high end is the worst load:
  - `level_change_ms`: the load's longest frame, from the call to 10 frames past the swap;
    `level_change.warm_ms`, `level_change.swap_ms` and `level_change.after_ms`: the
    longest before the swap, the swap's own, and the longest after it;
  - `level_change.load_ms` and `level_change.load_<step>_ms`: the swap's own steps
    (`docs/api/Debug.md`, `load_ms`), inside `level_change.swap_ms`;
  - `level_change.renderer_ms` and `level_change.render.<stage>`: the renderer's CPU time
    on the swap's frame and its split (`render.<stage>`, above), at the reference CPU
    clock, with `level_change.renderer_raw_ms` and `level_change.renderer_clock_pct`;
    every other `level_change` time, `level_change.tick_ms` and
    `level_change.cpu.<system>` too, is as measured;
  - `level_change.count.<counter>`: what that frame made (`docs/api/Debug.md`,
    `level_change_<count>`).

  `make level-change PROJECT=<dir> [SCENES=a,b] [RES=WxH]` prints these rows alone, in
  well under a minute a scene, and keeps no report.
- **the report**: every `Harness.Bench` row (`cpu.<system>` and `render.<stage>`
  included, *Benchmark*, above) over the viewpoints (the average of their averages,
  the worst p95 and the viewpoint it came from), then over the runs: the average,
  and the **spread**, the lowest to the highest run's average. Plus:
  - `load_ms`: the scene's load to its first rendered frame, wall clock, the
    average of the later loads (the second on), with their spread; the scene's
    first load in this run is reported apart as `load_cold_ms`. It is cold in the
    page cache only when nothing read the scene's files before it: after a scene
    sharing its assets, or in `bench-ab`'s second and third legs, it is one more
    warm sample of the page cache, not of the shader cache: every `bench-ab` leg
    starts with an empty shader cache of its own (*A pull request's measured rows*),
    so each leg's `load_cold_ms` holds every pipeline's compile and compares between
    legs. The engine's own pipeline cache starts empty for each scene, in any run
    (*The engine's pipeline cache*). A report from before these rows holds its one first load under
    `load_ms`, so it compares with `load_cold_ms`, not with today's `load_ms`.
    With `LOAD_RUNS=1` the one load stands as `load_ms`, the first, and
    with no spread. The import cache is as the project holds it: its converted
    models are warm once any run converted them, its compressed textures only once
    the editor, an export or `make import PROJECT=<dir>` made them, since a `play` or
    `bench-scenes` run never compresses a texture. Without them every texture
    uploads decoded, as RGBA8, and the report warns (`uploaded uncompressed: N
    textures, M MB`): the scene's `load_ms`, `gpu_mb` and `rss_peak_mb` are then
    not the shipped game's. The renderer's start-up (the device and every
    pipeline, warmed as a game's renderer is) happens before the first tick, off
    the clock;
  - `load.<step>`: the load in steps, each the warm loads' average with its
    spread, which sum to `load_ms` (they tile it; `dev::bench::scenes::load`), timed
    through `rusty_app::timed` as a play-mode `Scene.Load` times its own:
    `load.document` (the scene file read and parsed, once), `load.import` (its
    meshes built, its models through the import cache), `load.apply` (the World
    replaced, its navmesh and lighting sidecars read), `load.navmesh` (the graph
    restored from the saved navmesh or baked), `load.world` (the game world, its
    Lua VM and API, the stats, the project's settings), then the first tick's Play
    entry, `load.refresh` (Play's refresh of the project's converted sources: a
    check of each cache when warm), `load.scripts` (the Lua runtime, every
    `Awake` and `Start`), `load.physics` (the rapier world) and `load.startup` (the
    `Startup` stage), `load.tick` (the rest of that tick: the first sim step) and
    `load.frame` (the first frame: its uploads and draw);
  - `load.count.<what>`: what the load did: `models_parsed` (the model files the
    scene uses: each load is a fresh process, so each is parsed once whether its
    conversion was cached or not), `models_converted` (the sources converted,
    summed over the run's loads: the first converts what is stale, so this is
    what tells a cold import from a cached one, as after a `Converter::version`
    bump), `models_cooked` (the models whose tangents, lightmap UVs and
    clusters the load computed, `asset::cook`: zero when every model's cooked
    file is current; the bench writes none, so a project an authoring build
    never imported, by `make import` or the editor, cooks every model on every
    load, and the scene's report notes it), `textures_compressed` and `textures_decoded` (the textures resident
    after the first frame, by format, the uncompressed fallbacks a slot needs
    among the decoded) and `upload_mb` (what the first frame uploaded).
    Deterministic for a project as it stands, so no spread;
  - `import_ms`, only with `IMPORT=1`, once a run (the import is the project's,
    not a scene's: every model source is converted, with headless Blender for a
    `.blend`, and every image compressed, so it is slow, minutes for a large
    project): `make import` run on a copy of the project (made beside the reports,
    deleted after) without its `cache/`, its import cache
    (`assets/generated/imported/`: converted models and compressed textures) and
    its `.git`, then the first scene's load there: what a first import and load
    cost, model conversion and texture encoding included. A row of the first scene's report, and one
    line under the summary. A link in the project is copied as what it points to,
    so the copy stands alone and the project is only ever read; a link looping
    back, and what is neither a file nor a folder, are left out. A copy or a load
    that fails leaves the row out with a warning, and the bench goes on;
  - `rss_peak_mb`: the process's peak resident memory (`VmHWM`); beside it
    `heap_in_use_mb` and `heap_held_mb`, the allocator's own count at the run's end
    (glibc's `mallinfo2`; absent elsewhere): what live allocations use and what it
    holds from the system, so a gap between them is freed memory it keeps.
    `heap_idle_mb` is what is in use once the GPU has finished the run's frames, what
    they dropped freed;
  - `stream.count.<what>`: texture mip streaming over the whole run, the load's
    frame included (`docs/api/Texture.md`, *Mip streaming*): `reads` (files read to
    grow or restore a texture, installed or not), `rereads` (installed reads of a
    texture an earlier installed read had already grown: shrunk and grown back),
    `levels_read` (the top levels the installed reads brought back), `read_mb` (the
    texels they handed over: a compressed cache's levels, or an image decoded whole),
    `shrinks` (textures re-made smaller) and `in_flight` (reads at the run's end, each
    holding its texture decoded); zero with streaming off;
  - with a navmesh: `nav_mb` (what it holds in memory: the polygons, the links
    landed on them, the island map), `nav_file_mb` (its saved bytes), `nav_tile_rebuild_ms`
    (the tile with the most polygons rebuilt from the colliders, as a door opening there
    rebuilds it) and its parts, `nav_tile_raster_ms`, `nav_tile_carve_ms` (obstacles and area
    volumes), `nav_tile_erosion_ms`, `nav_tile_polygons_ms` and `nav_tile_sync_ms` (the tile
    swapped in, the links landed again), and `nav_first_path_ms` (the first path after that
    change, corner to corner of the walkable box: the island map repaired, then the search),
    each taken once after the measured frames; CI holds the rebuild and the first path to a
    budget (*A costly step's budget*);
  - `gpu_mb`: the renderer's GPU memory after the run, once the device has
    freed what the run dropped (the clock probe). Vulkan reads
    it from wgpu's allocator report, the blocks it reserved from the device
    (`total_reserved_bytes`: live allocations and their free space). The
    report names its source, and without one the row is absent and the report
    says so. Beside it, `gpu_allocated_mb` (what of those blocks live
    allocations use, from the same report), the same memory by what holds it, and the
    renderer's own resident bytes by kind, which follow the scene where `gpu_mb`
    does not: `gpu_texture_mb` (image textures by path, as many mip levels as
    streaming keeps: the bench streams as a window does, and
    `--set texture_streaming.active=false` measures without it), `gpu_lightmap_mb` (the
    lightmap page arrays) and `gpu_reflection_mb` (the reflection probes' cube
    array), `gpu_mesh_mb` (the mesh vertex and index buffers) and
    `gpu_cluster_pool_mb` (what the clustered meshes lease of the cluster pool),
    as of the last measured frame (`docs/api/Debug.md`, the `_bytes` keys);
  - with `gpu_mb`: `gpu_held.<row>_mb`, the report's allocations summed by the label
    the code gives each, in rows that add up to `gpu_allocated_mb` (the table is
    `render::stats::holders`): `screen` (targets sized by the view, the volumetric fog's
    froxels among them), `shadows` (shadow maps and the casters' buffers), `ray_tree`
    (the traced scene's buffers and the maps a hit is shaded from: more than
    `Debug.Stats` `ray_tree_mb`, the tree alone), `ray_structures` (the hardware's
    acceleration structures with their build scratch and instance buffers),
    `surface_cache` (all of it, its targets too), `textures`, `meshes`, `lightmaps`
    (light probes and baked lamps too), `reflections`, `clusters`, `staging` (uploads
    and read-backs) and `other`, every label the table does not place, an unlabelled
    allocation included: give it a label, or the table an entry. These are whole
    allocations, so they differ from the renderer's own rows above (the whole cluster
    pool, not what is leased of it). `gpu_largest.<label>_mb` names the five labels
    holding the most, allocations of one label summed;
  - `level_lights` and `level_lights_live` (apart from the frame counter `lights`,
    what a frame drew): the level's lights active in its hierarchy (the
    ambient light aside, which ignores modes), and of them those shaded live every
    frame, `Realtime` or `Mixed`, counted once after the load by what the level's
    file means (`LightComponent::effective_mode`, held to what the last bake made
    of it: an `Area` light and a `Mixed` light a `Shadowmask` bake fell back count
    as `Baked`), never by what an unbaked preview draws. Counters with no spread,
    so a change prints as measured. When any light is `Mixed`, a line under the
    table says how many (`N of M lights are Mixed: their direct light is shaded
    live every frame`): a `Realtime` light is somebody's choice, a `Mixed` one may
    be left on a default.

  It is kept as `out/bench/scenes/<project>-<hash>/<scene>.json` (and `.txt`; the
  project folder's name and a short hash of its canonical path, so a copy and its
  original keep separate histories), with the bench's console beside it
  (`<scene>.console.log`), and printed with each row's change against that
  scene's last run, under the same engine line, clock notes and warnings as
  `make bench`: a CPU clock that moved since the last run, and a CPU clock or
  `cpu_ms` that spread across a window (once per kind, naming the worst viewpoint
  and run, and how many of the measured windows had it). **A change inside the
  spread is unresolved**: when either run has a spread and the two overlap, the
  change column says `unresolved (inside the spread)` instead of a percentage. A
  run of one (`RUNS=1`) has no spread, so every change prints as measured. A last
  run of another shape (size, frames, or viewpoints: their count, or one that
  looks from elsewhere under the same label, each kept with its position, yaw and
  camera entity; within 1 mm and 0.01° it is the same one, so a float reordered
  in transform propagation or the navmesh bake still compares) is said in one warning, and the scene gets no change column.
  Console errors during the bench (a script failing every tick, a sidecar that
  failed to load) are warned of with their count and the first one, since they
  make a scene look cheaper than the game is. A scene benches as
  it is when it lacks a bake, with a warning naming what is missing: no
  lightmaps, or lightmap pages it names that are not on disk (colour, direction
  and shadowmask pages, counted: `lightmaps (43 of 43 pages not on disk)`), light
  probes placed whose SH never loaded, or reflection probes placed with no cube on
  disk (what a scene does not place is not missing). Its
  lighting cost is then not the shipped one. Baked data the scene has on disk
  but ran without gets a line a kind naming its file, read from where the load and
  the run decide it, never from the log: a sidecar its load refused or could not
  read, with why (`baked occlusion not used: <scene>.scene.occlusion refused (…)`); a PVS
  older than the scene's statics at its first frame, as the renderer bound it
  (`stale`: an occluder changed, so nothing is PVS-culled, or only other baked
  meshes did, which are always drawn; a static the game moves later is the game's,
  not a stale bake); a navmesh Play's start refused, with why, and baked in full.
  Only the live scene's files are read: a play-mode `Scene.Load` does not carry the
  scene before's into its report. The scene is measured all the same, as another
  scene: its `render.occlusion`, draw calls, triangles and `gpu_ms` are not the
  game's, and `make bench-ab`'s table repeats the line above the scene's rows, naming the
  legs when only some wrote it. The run ends with a summary table of
  one line per scene: `cpu_ms` (the tick at the reference CPU clock), `frame_ms`,
  `gpu_ms`, `load_ms`, `rss_peak_mb`, `gpu_mb`, and the run's `import_ms` under
  it when asked for.
- **a fixed baseline**: `BEFORE=<dir>` compares with the kept report in `<dir>`
  instead of the last run: a copy of a project's report folder
  (`out/bench/scenes/<project>-<hash>/`, holding `<scene>.json`), or of the whole
  `out/bench/scenes/`. Copy the folder once before a batch of optimisations, and
  every PR of the batch compares with the same numbers, where the last run moves
  with every merge. The report names the folder it compared with.
- **an override**: `bench-scenes --set key=value` (repeatable) changes one input
  for that run only, so an on/off comparison needs no edit of `project.rusty`,
  which is never written. The key's namespace names what it changes:
  - **a quality field** of the running preset (the project's initial one), as
    `project.rusty` names it, a nested one dotted (`ssao.high.radius`), through
    the path `Graphics.SetQualityPreset(name, { … })` takes:
    `--set gpu_occlusion_culling=On` measures the GPU occlusion cull on;
  - **`option.<name>`**, a player graphics option as `Graphics.SetOption` names
    it (`option.ssao=false`, `option.ssil=false`), written over the project's
    defaults (a bench has no saved player choice). It reaches **the game rounds
    only**: the editor round's Scene view ignores the player's options, as
    Unity's ignores PlayerPrefs, so its `editor.` rows do not move;
  - **`render.flushes`**, where a camera's commands go out early
    (`render::draw::camera::EARLY_FLUSHES`): `occlusion_scene` (the default:
    after the occlusion stage and after the opaque scene pass), `occlusion` (the
    first alone) or `none` (one submit at the camera's end). Every shape draws
    the same pixels; `submits` and when the GPU starts move, so compare the
    three on the wall (the run's wall time, a windowed run), not by the `render.`
    rows alone.
    The key is new with the flushes, so a `make bench-ab` against a build
    without them refuses it: measure the shapes on one build;
  - **`render.<switch>`**, a renderer measurement switch that turns off one input
    the forward pass reads by binding the stand-in it reads when the scene has
    none, so no pipeline or bind group layout changes and a build that renumbers
    its groups measures the same way (`render::stats::switches`):

    | switch | what goes (forward pass) | what is read instead |
    |---|---|---|
    | `render.shadows` | the sun's cascades and the point/spot atlas tiles (the scene group, `groups::SCENE`: bindings 0, 1, 4, 5): no shadow pass is drawn | a cascade count of 0 and no light's tile |
    | `render.lightmaps` | only the bound colour, direction and shadowmask pages (the global group, bindings 14, 16, 19) | the 1x1 stand-ins; each object's `lightmap_page` 0. What stays: the bake's light modes (a `Baked` light still draws no realtime light, so what only its pages lit goes dark; a `Mixed` one keeps the mode the bake recorded), the shadowmask channels it assigned (with no mask bound, a masked light's static casters are drawn into its maps, as under Distance Shadowmask) and the light probes' SH and occlusion |
    | `render.reflection_probes` | the resident probes' cube array (the global group, binding 4) | the 1-cube stand-in; every object reads the sky's cube |
    | `render.clustered_lights` | the point, spot and area lights in the cluster lists (the global group, bindings 8, 9) | every cluster's light range empty (the lights stay at binding 7); the decal lists stay, and so do the lamps' shadow tiles in the atlas: `render.shadows` takes those |
    | `render.ssao` | the SSAO pass, in every view (the Scene view's too) | the 1x1 white AO, as with `option.ssao=false` |
    | `render.ssil` | the SSIL pass, in every view (the Scene view's too) | no indirect term, as with `option.ssil=false` |
    | `render.hardware_rays` | the GPU's ray tracing hardware under SSR's *Mixed* rays, the surface cache's and `Static` particle collision's, where it has any | the same rays walked in the shader. The one switch that changes a pipeline and a bind group layout: the walk's compiles on its first frame, in the warm-up. A game that calls `Debug.SetHardwareRays` overrides it |

  Each takes `true` or `false`. The editor round takes the quality fields and
  the switches as the game rounds do; for SSAO and SSIL in its rows, use the
  `render.` switch. An unknown key fails before anything runs, listing every
  namespace's keys. The report prints the overrides under its title, and a
  comparison with a run of other overrides warns that the change is the
  settings' as well as the code's. `make bench-ab` takes them as `SET=`
  (`SET=render.shadows=false`); to bisect a GPU-cost difference by feature, run
  one switch at a time on both builds.
- **a sampling profile**: `PROFILE=1` adds, after each scene's timed run, a run of
  its own (the profiler's overhead stays out of the timings) under `perf`, keeping
  only the samples of each viewpoint's measured frames, warm-up excluded. One
  `perf record` covers the whole scene (user
  space only, every thread of the process, stamped with `CLOCK_MONOTONIC`), and
  its samples are cut to the measured windows by timestamp. It takes three events,
  `cycles:u`, `instructions:u` and `cache-misses:u`, leaving out what the machine
  refuses, and falls to the `cpu-clock:u` timer where there is no cycle counter
  (a container, most VMs). **The tables, the `.folded` file and the sample count
  are the cycles (or timer) samples alone**, each counting as one. Its stacks are walked by
  frame pointer, which the build forces on (the 16 KiB DWARF stack copies used
  before came with recordings that lost most of their samples). A walk through
  code built without frame pointers (libc, a GPU driver) can end a stack early,
  or add a wrong caller where that code keeps other data in the frame register:
  the self time is exact, the total time is approximate. A frame with no symbol
  is named by the image it ran in (`[libnvidia-eglcore.so.…]`, `[libc.so.6]`),
  and `[unknown]` is left for a frame with no image either. It is a release build with line tables and frame pointers (the `profiling` cargo
  profile, its own target folder). That binary runs the whole `PROFILE=1` run,
  so the run's timed rows come from it too, and each report says *timed on the
  profiling build*: on a desktop GPU (an RTX 2060), its `cpu_ms`, `renderer_ms`
  and `gpu_raw_ms` measured inside the release build's spread, so a `BEFORE=`
  comparison across the two builds reads true there. Kept beside the
  report: `<scene>.profile.txt`, its header (samples, the measured seconds, and
  where the samples landed by image: the bench binary, the GPU driver, libc),
  then the top 40 functions by self time (samples where the function was
  running) and by total time (samples where it was on the stack), and
  `<scene>.folded`, the raw folded stacks (`a;b;c count`) a flame graph reads.
  The header also has the scene's **instructions** and **cache misses**,
  instructions per cycle, misses per 1,000 instructions and misses per measured
  frame, and a last table ranks the 20 functions that miss most (self), each with
  its share of the misses beside its share of the cycles samples: a large miss
  share on a small cycle share, or the reverse, tells waiting on memory from
  computing. An event the machine would not count reads `cache misses: not
  counted here (<why>)`, never a zero. A count is the sum of its samples'
  periods, not a number of samples, and `perf record` does **not** scale a period
  when events share the hardware counters (`perf script` prints the kernel's
  raw period, `builtin-script.c`): the sum is what was counted while the event
  was on a counter, so scale nothing and expect a low figure if something else
  holds counters. Three events fit the counters of the desktop CPU below.
  **What a miss is depends on the CPU**: `cache-misses` is a generic name the
  kernel maps per processor (`arch/x86/events/amd/core.c`). On the desktop's
  Ryzen 5 3400G (family 17h, Zen+) it is `amd_zen1_perfmon_event_map`'s
  `0x0964`, PMC 0x064 `L2CacheReqStat` with unit mask 0x09: **L2 misses**, of
  instruction-cache fills and data-cache reads. It is not the last-level (L3)
  cache, and leaves out store misses and the L2 prefetcher's requests
  (the kernel's `amdzen1` event list, `cache.json`). Do not compare counts
  across CPU families.
- **script time by verb**: `SCRIPT=1` (`--script`) times every engine verb the
  scripts call (`dev::stats::verbs`, `dev::bench::verbs`), in the timed child only
  (the loads before it and a `PROFILE=1` profile beside it play without the
  timers, and every child writes under the `script/` folder below). Each Rust
  function of every namespace (`CharacterController.Move`,
  `Transform.SetPosition`, …) runs inside a timer, installed by the dev layer
  before the first Lua VM, on the thread that armed it only: the sim reads no
  clock, and a run without the flag wraps nothing. A verb written in Lua
  (`Particles.ForEach`, `GetParticles`, `SetParticles`) is timed by its Rust
  halves, which it calls through a table the timers reach
  (`script::api::RUST_HALVES`); its Lua loop, and the script's `fn` it calls, are
  `script.lua`'s. A verb's time is **exclusive**: Lua it calls back (`Move`
  raising `OnControllerColliderHit`) and the verbs that Lua calls are counted
  where they belong, not in it, and a callback that catches its own error
  (`pcall`) still ends where it returns. The report adds
  `script.<Namespace.Verb>` (its own ms per frame, at the reference CPU clock) and
  `script.<Namespace.Verb>.calls` for the 10 costliest verbs, costliest first,
  each over every frame of the scene (a viewpoint or run that never called it
  counts as zero), the rest summed as `script.other_verbs` (and `.calls`; its p95
  and spread are the verbs' summed, an upper bound), `script.calls` (every verb's
  calls per frame), `script.overhead` (the timers' own time inside
  `cpu.update_scripts`: setting the call hook, the clock reads) and `script.lua`:
  what of `cpu.update_scripts` neither a verb nor the timers hold, the VM running
  `Update` and the calls the timers do not see (a handle's methods). Two limits:
  the call hook's own work while a verb calls back into Lua lands in that verb's
  time or that Lua's, and a coroutine a verb starts (`Timer.StartCoroutine`) that yields leaves
  the rest of that verb's call counted as Lua. The verb rows count every system's
  calls (`LateUpdate`, the timer phase, callbacks), so they and `script.lua` need
  not sum to `cpu.update_scripts`. The timers cost time, so `cpu.update_scripts`
  here is not the plain run's: the reports are kept apart, under
  `out/bench/scenes/<project>-<hash>/script/`, and compare with another `SCRIPT=1`
  run; `BEFORE=` looks in the baseline's `script/` folder first, and a plain
  report, when that is all it holds, is another shape: no change column. A
  wrapped verb takes, returns and raises what the bare one does, and the run
  plays the same frames. The timer phase is its own system in every run,
  `cpu.tick_script_timers` (due `Timer.Invoke`s, resumed coroutines), beside
  `cpu.update_scripts`. A profile (`PROFILE=1`) shows where a verb spends its
  time, by function; these rows show which verbs cost the row, how often each is
  called, and its cost per call, without reading stacks.
- **a profile refuses itself** when its recording was not sound: fewer than 20%
  of its samples land in a named function of the bench binary, or it holds
  fewer than a tenth of the samples its measured seconds should give at the
  sampling rate (lost or never taken). Then `<scene>.profile.txt` and the
  console say *this profile is not to be trusted*, with each reason, its
  numbers, what perf warned of (lost chunks) and where the samples landed, and
  no tables or `.folded` are written; the run's closing lines list each refused
  scene with the start of its first reason, and the exit status stays 0 (the
  recording ran). A software renderer refuses too (lavapipe
  spends most of a frame in its own unnamed JIT code): its profile says where a
  CPU rasteriser spends time, not the engine. No profiler on `PATH` stops the
  run before anything is benched, naming the package (Debian `linux-perf`,
  Ubuntu `linux-tools-$(uname -r)`, Fedora and Arch `perf`).
  The profiler is tried once before any scene too: `perf` refusing to record
  stops the run there, saying why, and for `kernel.perf_event_paranoid` above 2
  what to set (`sudo sysctl kernel.perf_event_paranoid=2`). A profile that fails
  later is said on its own line, the scene's timings and summary row stand, and
  the run exits non-zero.

Like `make bench`, it is a release build and a signal, never a gate: it is not in
`make gates` or CI.

### The engine's pipeline cache
A graphics driver keeps compiled pipelines in a cache every program on the machine shares, and
once that is full it may keep none of a level's, so the engine keeps its own
(`render::gpu::pipelines::cache`), handed to every pipeline the renderer creates. egui's own
two or three, made inside `egui-wgpu`, are the exception.

- **Where:** the open project's `cache/pipelines/<adapter>.bin` for the editor, `play`, the
  harness and captures, with a GPU lightmap bake's beside it in `bake/`; the user's cache
  folder for the player (`$XDG_CACHE_HOME/rusty/pipelines/<product name>/`) and for the
  editor's project picker (`rusty/pipelines/`). With no project open (the in-crate tests)
  there is none. `RUSTY_PIPELINE_CACHE=<dir>` keeps it elsewhere, and set empty turns it off.
- **When:** read as the renderer starts; written on a thread of its own once no pipeline was
  built for two seconds, and as the renderer is dropped, and only when the driver's data grew.
  Of two processes writing at once the last one's file stands, whole.
- **What is ignored**, and replaced by the next save: a file cut short or altered, one from
  another driver version or adapter, one another machine made (`/etc/machine-id`), and one past
  256 MB, which is how the pipelines of deleted shaders go. An ignored file costs that launch
  its compiles, never an error.
- **What may be deleted:** all of it, any time. Nothing in the sim reads it, and a frame is the
  same with and without it.
- **To measure it**, turn the driver's cache off: `__GL_SHADER_DISK_CACHE=0 make bench-scenes
  PROJECT=<dir>` on NVIDIA (`MESA_SHADER_CACHE_DISABLE=true` on Mesa). `load_cold_ms` is then a
  first launch and `load_ms` the later ones: `bench-scenes` points each scene's children at an
  empty folder in its out dir, removed after, so no run finds the project's file or leaves one.

### A pull request's measured rows: `make bench-ab` (#2381)
A performance PR whose work is only the CPU's (navigation, physics, a script API) measures its
row in its container: `main` and the head in turn, three runs each, by the same report's row or
a timed test. It owes a desktop row only where its issue names a limit in ms and the
container's figure is over two thirds of it. Any other performance PR's row is measured on
the operator's desktop with
`make bench-ab PR=<n> PROJECT=<dir> [STRESS=1] [SCENES=a,b] [RUNS=n] [LOAD_RUNS=n] [RES=WxH] [SET=key=value] [EDITOR=0]`,
never by hand. `bench-ab` runs `bench-scenes` three times back to back: on `main`, on the
PR's head, and on `main` again, each built in a detached worktree of its own under
`.claude/worktrees/` with its own `target/`, both heads read from origin and fetched
by sha (`refs/pull/<n>/head`), so no local ref sits where another git process could
move it.
Each leg runs with an empty shader cache of its own (`__GL_SHADER_DISK_CACHE_PATH` and
`MESA_SHADER_CACHE_DIR`, made beside its report folder and removed when the leg ends, `legs.run`),
so a shared cache at its size cap cannot make one leg's first load compile pipelines the other
cached: every leg's `load_cold_ms` compiles them all.

**Several pull requests share their `main` legs.** `make bench-ab PRS="a b c"`, the
other arguments as above and applied to every one, runs `main`, each head in the
order given, then `main`: five legs for three, where three runs take nine. Past three
a third `main` leg goes in the middle (`main a b main c d main`, an odd count putting
the larger half first), and each pull request is read against the two `main` legs
around it; the floor is still `main` against `main`, taken further apart, so it can
only be wider. `STRESS=1`'s yard legs follow the same order. Each pull request has its
own table at `out/bench/ab/pr-<n>/table.md`, its header naming the others that ran
between its `main` legs; the shared legs run into `out/bench/ab/main-legs/` and each
table's two are copied into its `pr-<n>/`. One `main` commit is fetched for all. A
head that origin lacks, that conflicts, fails to build, is refused or whose leg fails
costs only its own table (a failed head still gets one from the `main` legs, saying
so); a failed `main` leg names the pull requests it leaves without a floor. The run
exits 0 only when every pull request named got its table from every leg. All the trees
are built before the first leg and the disk is checked for all of them: when they do
not fit, each PR tree **this run made** is stripped to its binaries as it is built and
removed after its last leg, or once it is left out, or at the latest when the timed run
ends (`bench/room.py`); a tree that was there before is never
touched. `PR=<n>` is `PRS="<n>"`; giving both is a usage error.

**The PR's leg is its head with the measured `main` merged in** (locally, never
pushed), so the legs differ by the PR's diff alone and a PR branched before a
speed-up merged does not show it as a regression; a conflict refuses, saying to
update the branch. The table's header names `main`'s commit, the PR's head and the
merged commit. Both trees are locked (`git worktree lock`, reason `bench-ab pid
<n>`) for the run, so `make reclaim` never removes one mid-run, and an existing
tree is locked *before* it is re-pointed: a second run that `FORCE=1` took past the
timed-run lock refuses there, leaving the first run's sources alone. A lock whose
PID no longer runs is taken over by the next run and ignored by reclaim; a run that
holds the timed-run lock takes over any `bench-ab pid` lock it finds, since a power
cut can leave one behind with its PID reused (a `FORCE=1` run without the timed-run
lock refuses instead, naming `git worktree unlock <path>`). `bench-main` is kept
warm between runs (reclaim keeps it by name: its cold build is most of a run's
wait; `git worktree remove` it by hand for the disk); `pr-<n>-head` is put back at
the PR's head after the run, and `make reclaim` judges it by the PR in its name,
removing it once that PR is merged or closed, even when a power cut left it at the
run's local merge commit. **Before building, the run checks the disk**: when the
filesystem holding `.claude/worktrees/` has less free than the two release builds
still need (a tree's warm `target/release` counts as built) plus some headroom, it
refuses, naming the free space, the need, `make reclaim` and the trees whose
`target/` holds the most; `FORCE=1` does not run past it. How much is free is the
machine's: check it (`df -h`).

**Compile ahead.** `make bench-ab PR=<n> BUILD=1` builds both trees (`bench-scenes`
and `play`, whatever the timed run will ask) and stops; `PROJECT` and `STRESS` are
not needed. The timed run after it builds nothing while neither head moved: each
tree notes in its `target/` the commits it was built from (`bench/built.py`; a moved
PR head rebuilds its tree only, a moved `main` both). Nothing is timed, so **it may
run beside `make test-gpu PR=`**, whose tests do not depend on speed: it takes half
the cores, and beside a live test run it refuses without 8 GiB of memory available
or room on the disk for that run's build too; a `test-gpu` started while it builds asks
the same of it. No timed run starts while it builds.

**Why three legs.** Not every row repeats. On a desktop the GPU rows, the memory
rows and the op counters repeat to under 1% between two takes of one binary; the
CPU rows (`cpu_ms`, `renderer_ms`, `render.<stage>`) drift by 10 to 19% between two
takes minutes apart (a `main` against `main` leg read +15% on one scene). A change
is only shown when it is larger than one binary differs from itself, so the second
`main` leg is each row's **floor**: the table prints, per scene and row, `main`'s
average, the PR's, the change, and the floor (`main` again against `main`), and a
change no larger than its floor reads *inside the floor*, beside the change it
measured. A quiet counter (above) gets a row only where `main`'s and the PR's
averages differ, and a line under the table counts the identical ones, in a scene's
section and in each window of the stress yard's alike. A row only the PR reports (a new
counter or stage) is listed, *absent on main*; a row the second `main` leg lacks
shows its change with the floor *unknown*. Every row gets its own floor, so
the table shows how tightly each kind of row repeated rather than assuming it.
Legs run whole, one after another: interleaving the two binaries scene by scene
halves the drift but doubles the scene loads.

**A sim PR is measured on the stress yard too**: `STRESS=1` adds `make bench`'s
scenario (*Benchmark*, above: fifty rigs and a hundred agents, where a change to
physics, navigation, the ECS or animation shows when a standing camera on a game
level shows nothing) in three legs of its own after the scenes', `RUNS` runs a leg
(3 by default: a yard run is seconds), each a `play` of the leg's own tree's fixture
into `out/bench/ab/pr-<n>/<leg>/stress/<i>/`. `play` is built beside `bench-scenes`
in the same cargo invocation, and the disk check counts it. The PR's tree holds
`main` merged in through its last yard run and is put back at its head only after,
so the yard measures the PR's diff alone, as the scenes do; `out/bench/bench.json`,
`make bench`'s own kept run, is neither read nor written. The table gains a
**stress yard** section of the scenes' shape: each row the average of the leg's
runs, the lead largest change first, the floor from the second `main` leg, a row
absent on `main` said so, and a row from zero shown as its two values. The rows
come from each run's kept `bench.json`, so the yard's two windows stay apart: the
quiet window's rows make that section, and the `firefight` window's follow under a
**stress yard, `firefight` window** heading of their own, with its own lead and the
same floor rule, each row by its full name (`firefight.cpu_ms`). With no
`PROJECT` (`make bench-ab PR=<n> STRESS=1`) only the yard runs: no `bench-scenes` is
built, the texture refusals do not apply, and `SCENES`, `LOAD_RUNS`, `RES`, `SET`
and `EDITOR` are refused as the scenes' own. `SET` does not reach the yard, which
runs at the fixture's own settings, and the header says so.

**The lead.** Each scene's table opens with the rows whose change is outside the
floor, largest change first (a row from zero first), and only those that moved by
at least 0.05 (a ms row, 0.3% of a 60 Hz frame, or a count, which moves by whole
units), 50 for a µs row, or 1 for an MB or % row: the size is absolute because a
ratio is not, and a row at 0.001 ms moving 20% is nothing. After them come the
rows of that size the second `main` leg lacks, marked *floor unknown*, and every
row only the PR has, marked *absent on main*: the lead never reads "nothing
moved" above a move the table cannot judge. The full table follows.

**A frame-time claim** reads `wall_ms` beside the parts it claims to move: a
change to how the CPU's recording and the GPU's work overlap (when a submit
goes, what waits on what) can move `renderer_ms` one way and leave every GPU row
level while the frame takes longer on the wall, and only `wall_ms` shows it.
Like every row that is not a quiet counter, the table always prints it, with its floor.

**A load claim** reads `load_ms` and the `load.<step>` row the PR is about, never
`load_cold_ms` alone (the page cache and what ran before it decide it). It needs a spread on both sides,
so at least two warm loads a leg: the default `LOAD_RUNS=3` gives two, and a
load step of a few percent wants `LOAD_RUNS=5` or more (`make bench-ab ...
LOAD_RUNS=5`). The change must sit outside the floor and the spreads must not
overlap. The load's counts (`load.count.<what>`) are compared too: where they
differ between legs, the table's header says so, since the load rows then
compare a different load (a cold import against a cached one), not only
different code.

**What it refuses**, before it builds (`FORCE=1` runs anyway, and the table's
header lists every refusal it ran past): another timed run (an `flock` under
`out/bench/`, dropped by the kernel when its run dies), and a `cargo`, `rustc`,
`bench-scenes` or `play` process on the machine, checked again before each leg and
each yard run, under `FORCE=1` too. A process found there is **waited out first**:
the run says what it found, polls every 5 s for up to 10 minutes, and once two polls
in a row find nothing says how long it waited and goes on (a `cargo fmt` the merge
queue runs for a second costs a few seconds, not the run; one empty poll between two
such tools back to back is not enough); only a process still there after the wait
is refused (under `FORCE=1`, noted, and only the run's first wait runs to the
limit: the later checks note without waiting again), and a leg never starts beside one.
Another timed run's lock is refused at once. **A run that stops** (that refusal
before a leg, or a failed leg) still writes its table, from the legs that finished,
and exits 1: its header names the legs that did not finish, and a section without
its second `main` leg says *no floor* first, every change reading *floor unknown*.
A later run measures every leg afresh. Un-imported textures and models (the images an import would encode
now and the models with no current cooked file, `bench-scenes --pending-imports`,
the engine's own checks) are asked of `main`'s
build and of the PR's, and refused once both are built, naming the build that
found them: when both find them, `make import PROJECT=<dir>` clears it. **When the
two builds disagree** (one finds the project imported, the other does not), the PR
changes a cache's stamp (a texture's, or `COOKER_VERSION`), a texture default or the
encoder; one `.bctex` or cooked file per source holds one stamp, so no import satisfies both and the refusal says so instead of
sending you to `make import`. Measure it with `FORCE=1`: the table's header then
says `gpu_mb` and the load rows are not comparable (one leg loaded its textures
uncompressed), and only the other rows are read. Each binary is
asked its `--help` first: one without `--pending-imports` (a `main` from before it
merged) means the check could not run, refused unless `FORCE=1`; `SET=` on a binary
without `--set` refuses outright. `SET` takes dotted keys with plain values
(`SET='gpu_occlusion_culling=Off ssao.high.radius=1.5'`, `SET=render.shadows=false`,
`SET=option.ssao=false`: *an override*, above); a JSON object value
(`{…}`) is refused: pass one key per field.

**The merge queue does not compile beside a leg.** Its local check and its lint
build ask first (two `flock`s in the common git directory, `merging/timed.py`, so a
dead holder never blocks). **Who yields:** `bench-ab` between legs, starting none
while a compile wants the machine (up to 10 minutes, then its busy check as
above); the queue during a leg, waiting for it to end and saying so in its log, up
to 20 minutes, after which it compiles anyway. Neither waits for the other for
good, and with no `bench-ab` running the queue behaves as if neither lock existed.

**A disturbed leg is timed again** (`bench/alone.py`). A `cargo` or `rustc` seen
in two samples in a row while a leg runs (one as it starts, one every 2 s, one as
it ends; a formatter gone in a second is not enough) marks it: the leg is timed
again, once, and the table's header says which leg, what ran beside it and whether
the second timing was quiet. On the stress yard it is the disturbed run that is
taken again. When the second timing is refused (the build outlasts the wait), the
first one stands and the header says it was disturbed and could not be timed again.
Under `FORCE=1` nothing is timed again; the header says which legs
had a build beside them.

Each leg runs in a memory-capped scope of its own on Linux (`systemd-run --user
--scope`, the cap a fraction of the memory available when the run starts, printed);
without one (no user session) the legs run plain and the run says so. The
legs' reports stay under `out/bench/ab/pr-<n>/` (`main/`, `pr/`, `main-again/`, the
yard's runs as `stress/<i>/` inside each),
and the table, printed and kept as `out/bench/ab/pr-<n>/table.md`, is the PR comment
as it is. Each scene's section opens with the warnings its legs' reports carry (a
missing bake, textures drawn uncompressed, console errors), each once, a warning
not every leg wrote marked with the legs that did: the table is what gets read, so
a scene benched without its bake says so there, not only in a leg's output. `make test-gpu PR=<n>` runs the GPU tests
the diff can break (the plan of `make gates`, cut to the GPU group by `bench/gpu_plan.py`, plus the
test that names the adapter; `ALL=1` runs the whole group, `FILTER='<nextest filter>'` what it says) on a
PR's head **merged with `main`** (locally, never pushed) in **one tree**,
`.claude/worktrees/test-gpu`, re-pointed to each PR in turn (`bench/gpu_tree.py`;
`make reclaim` keeps it by name, as it keeps `bench-main`). **A green run deletes its
`target/debug`**, so the tree does not hold about 14 GB on a disk that runs near full; a
red run keeps it for that PR's re-run only (`target/test-gpu-pr` names the PR; another PR's
run deletes the build first, saying so, and its disk check charges the cold figure). Keeping it warm saved under 4 minutes of a run
that is almost all tests (43 minutes at two at a time, about 22 at four). **The tree is
exactly the merge, or nothing runs**: the merge commit is built without touching the
tree (`git merge-tree`, then `commit-tree` with both parents) and checked out once;
before that the tree is cleaned (a leftover `index.lock`, an open merge, `reset --hard`,
`clean -ffdx` excluding only `target/`, so no ignored file an earlier run wrote survives), and a `HEAD` that does not hold both
commits, or a `git status --porcelain --ignored` that lists more than `target/`, stops the run before any test.
A conflict refuses, saying to update the branch. **Two runs never share the tree**:
a second `make test-gpu PR=` refuses at once, naming the first's PID and PR; the
tests run as a child that inherits the lock, so it stays held until they end even if
the parent is killed. Any live `make bench-ab` (whatever PR) refuses the run too, its `BUILD=1`
apart: a build beside timed legs spoils them. Beside a live `BUILD=1` the run also asks for
8 GiB of memory available and counts on the disk what that build still has to write. **The disk is checked** after the fetch and the
merge commit, before the checkout (so a wrong number, no network or a conflict costs
nothing): the `dev` test build's figure (`space.NEEDS`) less what an unfinished run
left built, refusing naming `make reclaim` and the largest trees.
**When more than one pull request waits, they share a run**: `make test-gpu PRS="<a> <b>
<c>" ADAPTER=<gpu>` puts `main` and each head, merged in the order given, on that one
tree (`bench/gpu_share.py`); a head that conflicts is left out and named, and the run
goes on. **Green** prints each pull request's `Done:` comment (its head, `main`'s commit,
the others on the tree, the counts, that it was not run alone), and `POST=1` posts it
where the head has not moved and the record owes a `Needs:` this run answers, in that
line's words (`bench/gpu_done.py`): one naming `test-gpu`, no other `make` verb, this
run's `FILTER` (or none, for what the plan picks or the whole group; a line that says `ALL=1`
is answered by the whole group alone) and, if it names an adapter, this one. A
software adapter answers nothing. **Red** posts nothing: only the failed tests run again,
on `main` and on each pull request merged with `main` alone, and each is named as `main`'s
(nobody's), one pull request's, or failing only together. Each of those runs rebuilds what
differs, its output in the tree's `target/test-gpu-<leg>.log`, and the build is kept for a
re-run of any pull request that was on the tree. The lock and the disk check are those of
one.
`make reclaim` works on a full disk: it judges without a git write, deletes the
build output of the trees it removes before any git command that writes, and says a
git write refused for lack of space as a full disk, naming the largest trees.

### Shader size: `make shader-cost`

No container can time a GPU, but it can see a compiled shader double: a function a shader
calls twice is one function in the SPIR-V module and two copies once a driver inlines it, so
the cost of a double-inlined loop shows in size before it shows in frames. `make shader-cost`
prints, for every entry point of every shader under `engine/shaders/` and for the two the
renderer assembles in code (the post-FX composite `fs_composite` and the grading LUT bake
`cs_bake`, built from the measured tree's own modules), the SPIR-V
**instructions** of the module written for that entry point alone, and **inlined**: the entry
function with each call replaced by its callee, which is the column an inlining change moves.
Shaders compose through `gpu::shaders::cost::compose_all`, the registry path the renderer loads
them by, and `gpu::shaders::cost` writes each entry point through naga's SPIR-V backend as wgpu
does (a test holds every shader the renderer loads, by name, by a variable path or through
`load_source`, in the table). The size is naga's, with its default bounds checks, not exactly
what a driver compiles.

`make shader-cost BASE=<ref>` sets this tree against the **merge base** of `<ref>` and `HEAD`
(so a branch behind `main` never answers for what `main` changed); both are the worktree `make`
was called from, and the first line names both commits by sha. The `shader-cost` binary is built
from this checkout and reads that commit's `engine/shaders/` from a detached worktree
(`.claude/worktrees/shader-cost-base`, taken and locked as `make bench-ab` does), so a ref from
before the tool existed measures too. It lists the entry points that changed and **flags** each
whose instructions or inlined size grew past 10%, new entry points included. A tree is measured
with its own module list: a module the other tree lacks costs only the shaders that import it,
and a shader that does not measure there reads `failed (head)` or `failed (base)` (never `gone`
or `new`), with its reason, counted in the last line; a failure in the head exits non-zero. The two
assembled shaders are built from the head's Rust for both trees, so when `BASE`'s diff touches
`crates/render/src/postfx/effects/` (tests aside) their rows read `not compared (assembled by
the head's code)`, are counted in the last line, and the PR's author says why they are fine.

It is a signal, never a gate, and never runs in CI: a flagged row says a shader change needs
a desktop timing (`make bench-ab`, a GPU pass time) before it merges. A branch that touches
`engine/shaders/` pastes the flagged rows of `make shader-cost BASE=origin/main` into its PR.
Size is not time (a bigger shader can run faster, a loop's trip count is invisible to it):
an unflagged change proves nothing, a flagged one only asks for the measurement.

### TAA's quality: `make taa-quality`

Run it before and after a change to TAA, its upscaling (TAAU), the jitter, the reactive
mask or anything else the resolve reads, so an optimisation cannot trade quality away
unseen. It is a signal, never a gate; CI only proves that the verb runs.

```sh
make taa-quality OUT=~/taa/before                            # the test game's five views
make taa-quality OUT=~/taa/after BEFORE=~/taa/before         # with the change
make taa-quality OUT=~/taa/w VIEW=water,strip RES=480x270 MODES=none,taa,taau_067
make taa-quality OUT=~/taa/shop PROJECT=~/games/shop SCENE=assets/scenes/shop.scene VIEW=4.5,1.7,3,-111,37.9
```

It needs numpy and `ffmpeg`, and says so where one is missing. `VIEW` is a pose (position,
then yaw and pitch in degrees, as `Camera.GetPosition()`, `GetYaw()` and `GetPitch()` print
them) or the names of entities whose pose to take; a project without `VIEW` is seen from its
main camera, which has to exist: TAA's settings are its own. The player's `taa` and `fxaa`
options are turned on for the run, whatever the project defaults them to. A mode whose
settings did not hold (a script writing them every tick) stops the run rather than being
scored. Point it at something worth judging: a blank wall scores every mode the same.

Each mode is one release `play` run over the same sim frames: a still view settled for 96
frames, 8 more frames of it, a slow drift (a third of a pixel a frame at 1080p), then a fast
move (2 cm and 0.6° a frame). `ref`, always rendered, draws them at render scale 2 with no
anti-aliasing. The modes: `none`, `fxaa`, `taa`, `taa_vh` (quality `VeryHigh`), `taa_mip`
(mip bias −1), `taau_067` and `taau_050` (TAA at that render scale), `bil_067` and `bil_050`
(the bilinear upscale, with FXAA). TAA's other knobs are set to their defaults, motion blur
off.

| Column | Means |
|---|---|
| `still psnr`, `sharp` | The settled still image: its closeness to the reference in dB (higher is better), and its fine contrast (the mean gradient) with the reference at 1.00. Under 1 is softer; above 1 is aliasing or noise, not detail |
| `first-frame psnr` | The first frame after a cut against the settled reference: what a camera switch shows |
| `flicker` | How much the settled still view still changes from frame to frame: the 99th percentile pixel's standard deviation over the 8 frames, in levels of 255. 0 without TAA |
| `drift psnr`, `sharp` | The same two over the slow drift, each frame against the reference's, where edges crawl |
| `move psnr`, `sharp` | The same two over the fast move, where ghosts and smears cost |

Read them together: a blur raises PSNR over an aliased image and lowers `sharp`; a longer
history lowers `flicker` and shows in the move. Compare tables of one size and one machine's
adapter only. The reference has moiré and beading of its own on sub-pixel detail (`bars`,
`strip`), so read those views' PSNR loosely and look at their crops.

`OUT/<view>/` gets `table.txt`, `scores.json` (what `BEFORE` reads) and four sheets, open
them with `Read`: `look_1_most_detail_still`, `look_2_most_taa_flicker_still` and
`look_3_worst_upscaled_move` are the same crop of each mode, four times enlarged, and
`look_4_flicker_maps` is white where a still view flickers. With `BEFORE`, the change of every
score follows the table; a mode only one run has is named, and another size is refused. A
view's raw frames (about 1.5 GB at 1080p) are deleted once it is measured; `KEEP=1` keeps
them. On a software adapter use a small `RES`: all five views at 320×180 took about nine
minutes in a 4-core container, after the release build.

### GPU time and the GPU clock (#862)
A laptop GPU does not run at one speed. On Apple silicon the governor re-picks the
clock many times a second from how busy the GPU has been: an M4 moves between 338
and 1470 MHz during one bench run, and a fanless one on battery in Low Power Mode
settles near 1000 MHz under sustained load. The bench's frames leave the GPU idle
while the CPU steps the sim, so the clock follows the idle time, and **a lighter
frame can run at a lower clock and read slower**: #833 cut the triangles by 71% and
its raw GPU p95 rose from ~8 to ~12 ms. The same frame drawn 600 times reads
anywhere from 4.1 to 15.9 ms; its time tracks 1/clock (correlation 0.97–1.00), and
time × clock stays within 2%.

So the bench divides the clock out. A fixed arithmetic dispatch (the probe,
`dev::bench::clock`) is timed right before and right after every frame; its
duration depends only on the clock, so each frame's GPU times are scaled by
`reference ÷ probe` to **ms at the reference clock** (the fastest the desktop's
RTX 2060 sustains: on that machine, ms at full speed). That is what `gpu_ms` and
`gpu.<pass>` report, and what to compare before and after a change. **Hold `gpu_ms`
(`cpu_ms` for CPU work) against a target in milliseconds on the desktop, not the raw
rows.** Run to run it agrees within a few percent
where the raw time swings by tens of percent; read `gpu_raw_ms` for the real time
at whatever clock the governor picked, and `gpu_clock_pct` for that clock.
**A frame budget (16.7 ms for 60 fps) is read off `gpu_raw_ms` and `wall_ms`, never
`gpu_ms`**: the reference is one M4's, so on another GPU `gpu_ms` may be well over or
under the time the frame took. Where `wall_ms` stands far above `gpu_raw_ms`, read
`renderer_raw_ms`, the recording as it ran (`cpu_ms` is the tick alone). `renderer_ms`
and its `render.<stage>` rows, at the reference CPU clock, say which part of it is large.

What it does not do: the scaling is linear, and a frame's memory-bound part does
not slow down with the GPU clock, so a few percent of noise remain, more when two
runs ran at very different clocks. A GPU-time change smaller than ~5% is not
resolved; repeat the runs alternately (before, after, before, after) to see one.
On another GPU the reference ms are that machine's own unit: compare them only with
runs on the same machine. A short boost past the sustained clock reads a
`gpu_clock_pct` above 100. Pinning the clock does not work: there is no user API
for it, and keeping the GPU fully busy only holds the top clock for a second or two
before the power limit pulls it back.

### CPU time and the CPU clock (#1719)
The CPU clock moves too, and the GPU moves it: on Apple silicon the two share one
power budget, so a Retina-size harness frame that keeps the GPU at full clock pulls
the CPU's down. In infinity-shout's perf audit the same sim read 1.4 to 4.9 ms a
tick across runs at a large frame, and 1.43 to 1.48 ms at 720p.

So the bench divides the CPU clock out the same way: a fixed chain of dependent
integer steps (the CPU probe, `dev::bench::clock`, ~0.1 ms) is timed right before
and right after each sim step, and the step's times are scaled by
`reference ÷ probe`. The draw that follows can run at another clock, so the probe
is timed right before the draw and again once the renderer has recorded the frame,
before the wait for the GPU (`dev::bench::DrawClock`; the second run is in `wall_ms`
only where the GPU finishes before it does), and
`renderer_ms` and `render.<stage>` are scaled by that one (`renderer_clock_pct`;
`renderer_raw_ms` is the time as measured). `wall_ms`, `tick_outside_ms` and
`draw_outside_ms` stay as measured. A report kept before the renderer rows were
scaled has no `renderer_raw_ms`: against it they read *not compared* and a warning
says so. The reference is the chain's nominal time on the desktop's
Ryzen 5 3400G at 3.7 GHz, its base clock and the fastest it sustains in a bench; it
is derived, not measured, so `cpu_clock_pct` may read above 100, and on another
machine `cpu_ms` is that machine's own unit. The probe runs on the thread that steps the sim, and the chain does
not touch memory, so a frame bound by memory or cache does not scale with it.

**Where to read CPU numbers from:** compare `cpu_ms`, `cpu.<system>`,
`renderer_ms` and `render.<stage>` before and
after a change, never raw `frame_ms`, and prefer a small-frame run (the bench's
1280x720) for CPU work: the smaller the frame, the less the GPU takes from the
CPU's budget. The report warns in words when its CPU numbers need care:
- the CPU clock spread more than 15% (p5 to p95, over the median) across the
  window: the clock changed under the run, so `frame_ms` is unreliable;
- `cpu_ms` spread more than 50% across the window: compare p95 with care;
- the average CPU clock moved more than 10% since the last run: the two runs'
  `frame_ms` rows measure the clock, not the work.

## API-doc drift gate
`tests/api_doc_drift.rs` (dev-only, #280) is a **hard gate** that keeps
`docs/api/` honest against the **live Lua API surface**. It boots an
empty `Session`, walks the registered namespaces via
`ScriptManager::api_surface()` (every non-stdlib global table's function-valued
keys), and parses the doc's `##` namespace headings and table rows. It then asserts
**existence parity in both directions**: every documented `Namespace.Function` is a
registered binding, and every registered binding is documented (the failure message
lists the exact offenders per namespace). The doc is served to the agent over MCP
(#288), so a drifted doc would lie to it — this is what stops that. **Scope:**
existence only. Signatures/types are out of scope, because Lua closures are opaque at
runtime; checking them would need the deferred self-describing-binding macro. The
source of truth for existence is the live surface — reconcile by editing the doc.

The **callback half** of the surface has its own gate: `tests/callback_doc_drift.rs`
(#309, both feature sets) asserts the same existence parity between the doc's
"Script lifecycle callbacks" section and `crates/script/src/scripting/callbacks.rs` — the one
list dispatch and MonoBehaviour discovery read — so a script callback can neither
be added undocumented nor advertised when the engine never dispatches it.

Both gates read the reference **assembled**: `docs/api/` is `index.md` plus one file
per namespace (#569, so branches documenting different namespaces never collide), and
`scripting::api_doc` concatenates it at run time — index first, then the files in the
order the index links them — into the one document the gates parse and MCP serves. It
is read, not embedded, so a doc edit reruns the gates without rebuilding the crate (#931).
`tests/api_doc_layout.rs` keeps the split honest: every `docs/api/<Name>.md` opens with the `` ## `<Name>` ``
heading and is linked from the index.

Existence is not correctness: an example with a renamed argument or a stale return
shape passes both gates. `tests/doc_examples/` (dev-only, #937) **runs** every
```` ```lua ```` block in `docs/api/`, each in a fresh empty `Session`, and fails
naming `file:line` and the Lua error. Fence markers opt a block down — `no-run`
(compiled only), `ignore` (not Lua) — or give it the entities it names
(`with=gun,cam:Camera`); `docs/api/index.md` lists them. A block that can run
should: prefer `with=` or completing the example over `no-run`.

## Scene-format fingerprint
`tests/scene_format/` (#941, both feature sets) pins what a `.scene` or `.prefab`
file holds. A serde tracer walks `SceneData`'s read side (every field, every enum
variant, serde aliases included) into `tests/scene_format/scene.fingerprint`, one
`path: kind` line per place a file can hold a value. A renamed, retyped, added or
removed field or variant fails the test, which lists the changed lines. Files
already saved need no migration (CLAUDE.md, *Backward compatibility is not a concern*): update the
engine's fixtures and the default scene, say what changed in the PR, then re-bless by
name: `RUSTY_BLESS_SCENE_FORMAT=1 cargo nextest run -E
'test(scene_format)'`. What serde hides from the tracer (a `#[serde(flatten)]`
struct's own fields, a type that parses a whole `serde_json::Value`) is listed by
hand in `hidden.rs`; an unlisted flatten struct fails the test by name.

## Converter fingerprints
`asset::convert::fingerprint` (#1286) holds the rule that a converter's output never
changes without a bump of its `Converter::version`, which is what tells the import
cache to re-make its files. Each converter in `CONVERTERS` converts each fixture of
its extension in `tests/fixtures/models/` twice (the two must be byte-identical),
and the hash of the `.glb` and the files written beside it is compared with
`crates/asset/src/convert/fingerprints.txt`, one row per converter, version, fixture and
program. A changed output at the blessed version fails, naming the converter: bump
its `version` in `convert/converter.rs`, then re-bless with `make bless-converters`.
A bumped version, a different Blender or an added fixture fails until re-blessed;
re-blessing a changed output at the blessed version is refused, so the bless never
stands in for the bump. The rows are Linux's (another platform's maths library may
round a float differently): `make test` holds the engine's own converters, on Linux
only, and CI's `blender` job holds Blender's rows, at the Blender it pins. Blender's
check is `#[ignore]`d rather than Linux-only, and `make bless-converters` re-blesses
its rows whenever a Blender is on the machine, writing that Blender's version: bless
on Linux with the pinned Blender, or with none installed, or the `blender` job fails
on the rows it wrote.

## Example (unit, in-module)
See `tools/lint/src/size/` — `mod.rs` mounts a `#[cfg(test)] mod tests` (`tests.rs`)
testing the size-cap selection and path normalization.

## Coverage
Coverage is measured with [`cargo-llvm-cov`](https://github.com/taiki-e/cargo-llvm-cov),
accumulated over **both feature sets** (default + `dev`) so it matches what CI
actually runs. It is an **informational signal, never a merge blocker** (CLAUDE.md's
gates-vs-signals rule), surfaced where the agent acts on it.

Targets are deliberately differentiated:

- **A per-module floor on the core sim modules** (`app`, `physics`, `navigation`;
  a deliberate subset of the layer table's sim rows) — pure logic, no GPU, the part that must be right and where
  mutation/property testing is aimed — **and on `script`**, the Lua runtime and its
  `api` surface (#350), which every game script drives: the doc drift gate proves a binding *exists*, only a
  behavioral test proves it *works* (`tests/<namespace>_api.rs`, one file per
  namespace). The floors live in `coverage-baseline.txt` at the repo root (one
  `module floor` line each) and **ratchet**: raise them as coverage improves,
  never lower them silently.
- **No floor on the platform layer** (the layer table's non-sim rows) — headless
  coverage there is low-value.

It runs **on request** (`coverage.yml`, a `workflow_dispatch`), never on
a pull request and not after every merge (#750): one job re-measures each floored
module and ratchets it against `coverage-baseline.txt`, landing as a job-summary
table that flags any module below its floor. A drop never fails the run; a red
run means the instrument broke, and `main-health` files it on `main`. To measure a branch
(or `main`), dispatch it there: `gh workflow run coverage.yml --ref <branch>`.

Why only then: the ratchet moves slowly, and a batch merging ~40 pull requests a day
paid for ~40 tables nobody read in between. The per-PR diff-cover comment went
with the per-PR job; the honest question "did my new code get tested?" is
answered locally, below, or by a scoped mutation run, which asks it harder.

It measures under nextest (`cargo llvm-cov nextest`, #484), so the `gpu`
group caps them like `build-test`. Checked when it was adopted: on the default
feature set it produced the same totals as `cargo llvm-cov` to the line
(70.48% regions / 70.97% lines), from ~850 small per-process profiles (~280 MB).

Run it locally: `cargo llvm-cov nextest --summary-only` (add `--features dev` for the
dev-only surface); for the lines a branch changed, `cargo llvm-cov report --cobertura
--output-path cov.xml` then `diff-cover cov.xml --compare-branch origin/main`.

## Mutation testing
[`cargo-mutants`](https://github.com/sourcefrog/cargo-mutants) audits whether the
suite actually *catches* bugs — the headline guardrail against green-but-vacuous
agent-written tests. It mutates exactly the code someone names, usually what a
branch just wrote, and reports the **surviving** mutants (a change no test failed
on). It is **non-blocking** — mutation never gates a merge — and it runs on **no
pull request** (#750) and **on no schedule** (#2369): a run exists only because
someone asked for it, so code nobody asked about is unmeasured, not clean. Auditing
a whole module is the same ask with its glob (`make mutants-remote
SCOPE='crates/physics/src/**'`), made by hand. One way in:

| Run | Trigger | Scope | Where it lands |
|---|---|---|---|
| **On request** (`mutants-on-request.yml`) | a `Mutation: diff` (or globs) line the orchestrator adds to a PR, never its coder, which the merge queue dispatches on `main` after the merge, two at a time (#1934); `make mutants-remote SCOPE=...`; or a dispatch with a `scope` input | `diff` (the branch against `origin/main`, or with `commit` the merged squash commit against its parent) or path globs (separated by spaces or commas; with `commit`, as from a merged PR's line, globs keep that commit's diff to the files they name and never widen it, and globs matching no changed file plan nothing and say so, green; by hand, without `commit`, they mutate the named files whole; a brace such as `crates/{core,physics}/src/**` is expanded, since git's glob dialect has none), turned by `.github/scripts/mutants-scope.py` into one `--in-diff` per cargo workspace the scope reaches: the engine's, and each directory whose `Cargo.toml` opens its own `[workspace]` (`tools/lint`, run inside it with its own `cargo test`; a cargo-fuzz crate such as `fuzz/` is named as having nothing to run), in one report (#2201); one runner, or up to four for a plan too large for one (`mutants-request.py shards`, #2283), each with a 2 h 45 budget, merged into one report; a `diff` past what four measure runs at the cap and names what it never reached, while a whole-file ask planning more than 1.5 times that is refused in the `plan` job, red, before any shard starts, with each file's mutant count largest first (`mutants-request.py refuse`); one run per branch, a newer dispatch cancelling the older and an unmerged close of the PR cancelling what is left, while a merged PR's run finishes (`mutants-cancel.yml`, #1530) | printed in the terminal by `make mutants-remote`; the run summary and a `mutants-report` artifact (`report.md`, `survivors.diff`); `report.md` also as one comment on the branch's open PR, or its merged one (the `pr` input for the queue's runs), edited in place by later runs (#912), except that a run with no answer adds its line below the earlier report rather than replacing it (#2201) |

Why this shape: mutation is a signal, and a per-PR job held runners the merge
queue was waiting on for a report that could not change whether anything merged.
The orchestrator or the operator asks, for a small piece of code where a wrong result
costs most, and acts on the answer; a coder never asks. A scheduled sweep
of the whole sim held hundreds of runner-hours a week on the runners the gating CI
needs, never finished, and no survivor follow-up ever came from its report, so it
was retired (`test_on_request_only.py`, in `make scripts`, fails on any workflow
that runs `cargo mutants` on a schedule). An on-request run goes red only when it
has no honest answer (a path with nothing to mutate, a baseline that does not build,
a part whose cargo-mutants broke, reported beside the parts that finished), and then
still says why on the pull request and in `make mutants-remote`'s output, so an
unanswered ask is visible where it was made (#2201); survivors are a result. A run
stopped at its budget says how many planned mutants it never reached and is never
called clean, however its measured mutants fared; a mutant that timed out is
unmeasured too: the report never calls a run with a timeout clean, and says a run
where most viable mutants timed out is not a result.

**What a survivor means.** A survivor is a question, not a defect: is there
behaviour here that nothing asserts? Where there is (a branch, a boundary, a sign, a
formula, a state transition), a test asserts that behaviour through the callers'
interface, named for it and beside its other tests, never for the mutant or a line,
and one test holding a whole class beats a pin per instance. Where a test could only
restate the code (a constant or default, a message's wording, bench and fixture
code, code whose only effect is speed, an equivalent mutant), the survivor is left,
with no record owed. A kind that keeps coming back is excluded at the source in
`.cargo/mutants.toml`, with its reason: fixture files in `exclude_globs`, and the
`#[serde(default = "…")]` functions in `exclude_re` lines generated by
`.github/scripts/mutants_serde_defaults.py` (their value is a design choice, and
`components::registry::default_drift` holds that a dropped key loads `Default`).
No survivor count is a goal. The triage itself: `ci-merge`, *Triaging a survivor*.

**The mutation jobs run under nextest** (`cargo mutants --test-tool nextest`, #1844),
the gate's runner, with `--fail-fast` so a caught mutant stops at its first failing
test instead of running the whole suite (the profile's `fail-fast = false` is for the
gate's summary). They once stayed on `cargo test` (#484), and the baseline broke four
times on a test the gate passed, each a test leaning on a process of its own (#1042,
#1069, #1337) or, the last, two GPU tests each holding a renderer and waiting for a
second (#1844): a runner unlike the gate's finds the next such difference in every
branch's mutation run. Plain `cargo test` stays the `cargo-test.yml` signal,
where a runner difference is the finding. The mutation jobs render: they install
lavapipe and set `RUSTY_REQUIRE_GPU=1` (#785), and the nextest `gpu` group bounds them.
Doctests are left out: nextest doesn't run them (`make test` does), so a mutant only a
doctest would catch survives. The runs pass `--test-threads 2`: the jobs' `ulimit -v`
cap (#674) is per process, so it times the test processes running at once stays within
the runner's memory (`test_gpu_config.py` holds the product). The same `ulimit` turns
core dumps off (`-c 0`, #2230): a mutant that allocates without bound aborts at the
cap, and on GitHub's runners an abort writes a core as large as the cap while the
process keeps its memory, which outlasts the test timeout and, a few mutants in a row,
the runner; with dumps off it aborts in seconds and reads as caught
(`test_limits.py` holds every capped `ulimit` to `-c 0`).

**An on-request mutant is tested by what can see it, its own crate first** (#2283).
Each mutant once ran the whole workspace's suite in nextest's order, the root
package's integration binary first and then every crate alphabetically, so a mutant in
`rusty-shell` waited 13 minutes for `rusty-shell`'s own tests and a run measured a fifth
of its plan before its budget. `mutants-on-request.yml` now runs one cargo-mutants
invocation per mutated package `P`: tested by nextest's `-E 'rdeps(=P)'` (P and every
package depending on it, dev-dependencies included), with a tool config raising
`package(=P)`'s priority so its tests run first. Before P is mutated, `cargo nextest
list` with that filter and config must succeed and select a test: cargo-mutants counts
any failing nextest run as a caught mutant, so a filter nextest refuses would report
every mutant caught. A package that fails the check is reported as unmeasured. A plan
too large for one runner (a standalone part's mutants counted in) is dealt round-robin
over up to four shards (`mutants-request.py`), whose outcomes the `report` job merges
into one report. A shard or package whose run broke is named there, its mutants counted
as never reached and the run red, beside what the rest measured.

**A torn-down job still answers.** A job whose runner died, or that was killed at its
`timeout-minutes`, runs no step of its own, so `mutants-on-request.yml`'s `report` job,
which `needs:` the others and runs unless the run was cancelled, answers for it: for
the `plan` job, or a shard that uploaded nothing, it reads the step the job died in and
GitHub's annotation from the jobs API (`mutants-torn-down.py`). A lost plan's line is
posted below any earlier report on the pull request; a lost shard is named in its
part's section beside what the other shards measured, its mutants counted as never
reached, and the run is red. What a lost job measured died with its runner.

**The jobs run their own baseline** (`--baseline skip`, #2164). cargo-mutants builds
and tests its baseline with `--package` set to the mutated packages only, whatever
`test_workspace` says, while a mutant tests the whole workspace (or, on request, the part of it that depends on the mutated crate): a member crate's
baseline timed only that crate's tests, so every mutant overran its timeout and a
member with no `dev` feature failed the baseline outright. So each job's `Baseline`
step runs what a mutant runs (the workspace build, then its tests, timed), and the
mutants' test timeout is 3× that time (at least 60 s). `--features dev` goes to
cargo-mutants itself, not after `--`, where it reached only the test phase, which then
recompiled the workspace inside the timeout. `--in-place` mutates the job's checkout,
so the mutants reuse the build the baseline made. `.github/scripts/tests/mutants/test_baseline.py`
(`make scripts`) holds both workflows' baseline commands to their mutants' arguments
(the CLI's and `.cargo/mutants.toml`'s), the mutants' `--timeout` to the `Baseline`
step's output, and the baseline to the mutants' `ulimit -v`.

Prefer `make mutants-remote` (every mutant rebuilds the crate, which is hours of
contention on a machine building sibling worktrees). Locally, the same question: time
the workspace's tests once (built first, so the time is the tests', not the build), then
pass three times that as the timeout:
```
git diff origin/main > branch.diff
cargo nextest run --no-run --workspace --features=dev   # build first, untimed
cargo nextest run --workspace --features=dev --fail-fast --test-threads 2   # the baseline: note its time
cargo mutants --workspace --test-tool nextest --baseline skip --timeout <3x secs> --features dev \
  --in-diff branch.diff -- --fail-fast --test-threads 2   # what the branch changed
```
(`--file '<glob>'` in place of `--in-diff` mutates named files; the jobs' `--in-place`
is left out here, so your worktree is never mutated.)

## Fuzzing (local-first)
Two parsers eat untrusted input, so each gets a
[`cargo-fuzz`](https://github.com/rust-fuzz/cargo-fuzz) target in `fuzz/`:

- **`scene_deserialize`** mirrors `load_from_file` (hand-edited or corrupt save
  files): arbitrary bytes → UTF-8 → `SceneData` (serde) → `apply_scene_data` (the
  rehydration that rebuilds meshes/colliders/skeletons), surfacing panics, hangs,
  and unguarded `unwrap`s.
- **`model_import`** holds the model import to what the runtime assumes: bytes →
  `asset::gltf::import::import_slice` (a `.glb` or self-contained `.gltf`) →
  `ImportedAsset::validate`, the one list of the invariants the readers index by
  (a track's values one per key time, indices within the vertices, joints within
  the skin, …). An asset that imports must pass it, and then go through those
  readers without a panic: every clip sampled, the model spawned, its skin
  palettes, hitboxes and mesh colliders built. A debug build asserts `validate`
  after every glTF import too, so the test suite holds what the fuzzer does. A
  malformed file is an import error or a warning that drops the bad part (a
  channel, a primitive, a stray joint influence), never a panic in the sim; a crash
  it finds is fixed where the import establishes the invariant, never by a bounds
  check in the reader. What the `gltf` crate itself assumes but never checks (an
  accessor's shape for its use, its elements inside its buffer view and the view
  inside its buffer, an accessor with no buffer view held to
  `conform::MAX_UNBACKED_ELEMENTS`, a sparse accessor's count and views, an animation channel's
  target, a node forest) is
  checked before the crate reads the file (`asset::gltf::conform`). A change to the
  glTF import runs it **five minutes clean** (`-max_total_time=300`), the bound it
  landed with.

Running libFuzzer is **nightly-only**, so `fuzz/` is its own workspace —
deliberately out of the root build, the determinism guard and `cargo-deny` (the
size gate and the `--rules` checks still scan it). Its build is a gate all the
same: `make fuzz-check` compiles the target on the pinned stable toolchain, into
`target/fuzz`, so an engine rename it imports through turns a PR red. It builds
against `fuzz/Cargo.lock`, which is **derived, not committed** (gitignored):
`make fuzz-lock` writes it from the root `Cargo.lock`, pruned to what `fuzz/`
needs, and `make fuzz-check` runs that first, then checks `--locked`. So the
target builds the versions the root's gates prove, and a root bump needs nothing
done here; only the fuzz-only crates (`libfuzzer-sys`, `arbitrary`) come from
outside the root lock, pinned exactly in `fuzz/Cargo.toml`. It is a second cold
engine build, so CI's `fuzz-check` job and `make gates ALL=1` run it only when the diff
matches `ci.yml`'s `fuzz` filter (and print that they skipped otherwise); by name
it always runs. The fuzzing itself is **local-first / on-demand**:

```
make fuzz-lock                                      # derive fuzz/Cargo.lock first
cargo +nightly fuzz run scene_deserialize          # fuzz until you stop it
cargo +nightly fuzz run model_import -- -max_total_time=300   # time-boxed
```

Each target's committed corpus seeds the coverage-guided mutator:
`fuzz/corpus/scene_deserialize/` the default scene plus a couple of minimal
documents, `fuzz/corpus/model_import/` the primitive glTF fixtures
(`rusty_test_support::models`, packed by `models::glb`) and, as `regression_*`,
each file a crash was found with. New interesting inputs accrete in the first
corpus directory given, so point a long run at a scratch one before the
committed corpus (`cargo +nightly fuzz run model_import /tmp/m fuzz/corpus/model_import`)
and commit only a seed worth keeping. No CI job *runs* the fuzzer — fuzzing is run for as long as the
operator wants; a short time-boxed CI smoke batch could be added later, started with
`make full-run`, if regression pressure is wanted.

## Parallel agent builds & disk

The agentic workflow runs issues concurrently in isolated git **worktrees**
(`.claude/worktrees/`), and each worktree gets its **own** Cargo `target/`. Since
#483 (one test binary) and #487 (the dev profile) that is ~2.5 GB after a dev build
and test compile and ~4.5 GB once `make gates ALL=1` has built every feature set — it
used to be 12–16 GB. Disk still fails loudest, as `No space left on device` at the
**link** step (the tell-tale ENOSPC), but it is rarely what runs out now.

**Cores and memory are.** Memory now peaks mid-build, not at the final link,
while the optimised dependencies (wgpu/naga, rapier, image) compile side by side.
And one cold build already fills the cores: two side by side take as long as the
same two back to back, three as long as three. Running more at once buys no
throughput — it spreads the same CPU across more builds and spends the memory
headroom, about 3 GB per uncapped cold build. An incremental rebuild after an edit
takes seconds and about 1 GB; a fresh worktree with a warm compile cache (below)
builds in well under half the uncached time.

The policy below was set from measurements on the operator's 8-core / 15 GB Linux
machine on 2026-09-30 — #497 has the raw numbers. On a different machine,
re-measure rather than trust them.

Policy when driving parallel sub-agents:

- **At most two heavy builds at once** — a cold build of a fresh `target/` or a
  `make gates ALL=1` run; incremental rebuilds don't count. Serialize the rest. (A PR that
  shares files with another in-flight PR must wait anyway — see the
  serialized-merge rule in `CLAUDE.md`.)
- **Half the cores each when two may overlap** — `CARGO_BUILD_JOBS=4` on 8 cores
  costs the pair nothing and saves ~2 GB; a build alone runs uncapped (capped, it
  takes ~25% longer).
- **Check headroom first** — before a heavy build, `free -g` should show ~5 GB
  available and `df -h` ~10 GB free; if not, wait for a sibling's build or clean
  finished worktree targets first.
- **Reclaim finished targets** — once a worktree's branch is pushed/merged,
  `rm -rf .claude/worktrees/<agent-dir>/target`.

This is an orchestration policy, not a hard gate: the disk ceiling belongs to
whichever machine the session runs on, so freeing space is the other lever. CI is
unaffected (each job runs on its own runner).

## The compile cache (sccache)

A worktree's own `target/` means every new worktree compiles all ~450 dependency
crates before it reaches a line of rusty. [sccache](https://github.com/mozilla/sccache)
removes most of that (#492). It stores each compile under a hash of its inputs —
source, flags, compiler, the outputs of its own dependencies — so a later worktree
gets the same artifact back. That is **not** a shared target dir: a hit is the same
output by construction, and nothing one worktree does can overwrite another's.

**Switching it on** is opt-in, once per machine: `cargo install --locked sccache`,
then `make setup` (or `make compile-cache` alone). It writes
`.claude/worktrees/.cargo/config.toml` in the main clone — gitignored, and read by
cargo in every worktree beneath it — naming sccache as the `rustc-wrapper` and
capping the cache at 2 GB (`make setup CACHE_SIZE=4G` to change it; sccache evicts
the oldest entries past the cap). Nothing else sees it: not the main checkout, not
the user's other projects, not CI, which keeps `Swatinem/rust-cache`. Without sccache
installed, `make setup` writes nothing. Delete the file to turn it off. The cache
lives in sccache's default directory (`~/.cache/sccache`) and holds a few hundred MB per
dependency set, compressed — count it when checking `df -h`.

What it does and does not cache, as measured when it was adopted (#492 has the
numbers):

- **Dependencies are cached**, and so is the C that build scripts compile through
  the `cc` crate (vendored Lua among it). A fresh worktree hit ~95% of compiles and
  its cold build took about a third of the uncached time. The misses are the crates
  whose build scripts generate code into `target/` (serde, thiserror, proc-macro2)
  and everything built on them (winit, egui-winit, gltf): that path is part of the
  hash, and every worktree's path is new.
- **rusty's own crate is never cached and stays incremental.** Cargo compiles
  workspace crates with `-C incremental`; sccache declines those and runs rustc
  untouched, so `target/debug/incremental` fills as before and a one-line edit
  rebuilds as fast as without the wrapper. This was #492's rejection condition: a
  cache that switched incremental compilation off would have slowed the edit loop,
  the loop that matters most.
- **Linked things are not cached**: build scripts, binaries and proc-macros. Linking
  rusty's own binaries is the floor under a cold build.
- **Switching the wrapper on or off does not invalidate `target/`**; cargo rebuilds
  nothing because of it.

## The shared compile cache (sccache on R2)

A cloud session starts on a fresh machine with an empty `target/`, and compiling
is about nine tenths of its gate time. The shared cache gives it the compiled
crates `main` already built: sccache sits in front of rustc and, per compiler call,
asks one Cloudflare R2 bucket for the result under a hash of the call's inputs.
Entries are content hashes, so one bucket holds every version side by side and a
branch never overwrites another's. A crate the branch changed misses, and so does
everything that imports it; the other library crates are downloaded (build scripts
and proc-macros are compiled in every session). Linking is never cached (it is about a second a program).

**Who reads, who writes.** Only CI's push to `main` writes
(`.github/workflows/compile-cache.yml`, job `fill`: it builds what the gates build,
as `warm_target.py` reads it from the `Makefile`). Everyone else holds a read-only
key: a cloud coder's session, the pull-request and merge-queue runs of `ci.yml`
(`build-test`, `blender`, `fix-proof`) and nothing on the desktop, which keeps its
local cache above. A key that could write would let a session plant a compiled
crate every later build trusts, and a build runs arbitrary code. So the write key
is a secret of the GitHub environment `compile-cache-write`, whose deployment
branches are `main` alone, and no other workflow names it (`test_compile_cache.py`
holds that; a repository secret would be readable by a `pull_request` run of any
branch pushed here). Inside a job, only the step that starts the sccache server
is given a key, so cargo and what it runs do not inherit it; a process of the same user
could still read the server's environment, so the boundary is which job holds the key,
and the one that holds the write key runs only code already on `main`.
A cache that cannot start (a failed download, a refused key, R2 down) is switched off,
and the job or session builds as before. A refused upload
(the read key's 403) is counted as a cache write error and the build goes on.

**Switching it on.** The cloud environment `rusty-cargo`, where `make coder` and
`make shepherd` start every session (`routine.ENVIRONMENT`), carries the read key under
sccache's own names (`SCCACHE_BUCKET`, `SCCACHE_ENDPOINT`, `SCCACHE_REGION`,
`AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`). When `SCCACHE_BUCKET` is set, the
session-start hook (its `cache` line) installs the pinned sccache, starts the
server before the warm-up and exports what the build must run with; in any other
environment it does nothing and a session builds as before. Both sides read that
list from `.github/scripts/compile_cache.sh env`, with the sccache version, so
they cannot drift. CI's jobs call `.github/actions/compile-cache`, which does the
same where the bucket and key are present (not for a fork or Dependabot run).

**A hit needs identical inputs.** Measured with a local sccache (two registry
crates, serde and thiserror): a different `CARGO_HOME` missed every entry, and a
different checkout path missed the crates whose build scripts write into `target/`
(3 of 8). So the writer uses `CARGO_HOME=/opt/cargo`, the same toolchain
(`rust-toolchain.toml`), the same feature sets and flags, and builds in a bind
mount at `/home/user/rusty`, the path a cloud session works in. What that gives:
- **A cloud session** at that path hits the dependencies; rusty's own crates hit
  while their inputs are unchanged.
- **CI's pull-request runs and worktrees** check out elsewhere, so they hit the
  dependencies (their `CARGO_HOME` matches) and probably miss rusty's own crates
  and whatever builds on a build-script crate. Build scripts and proc-macros are
  never cached by sccache, in any run.
- **Every `CARGO_*` variable is part of every Rust entry's key**, and so is cargo's
  colour setting: a variable set on one side only misses every entry. The cloud
  container sets `CARGO_HTTP_CAINFO` (its proxy's CA bundle), so the hook writes it to
  `/opt/cargo/config.toml` and unsets the variable; with it set, a rebuild hit 0 of 892
  Rust compiles, without it 1,012 of 1,028 (98%), 331 s against 557 s.
- **Pull-request runs** check out at `/home/runner/work/rusty/rusty`, and sccache
  hashes the working directory and `CARGO_MANIFEST_DIR`, so they miss rusty's own
  crates; they also restore `target/` from `rust-cache`, so the bucket gains them
  little. No job prints their hit rate yet.
- A different toolchain directory (`/home/runner/.rustup` against `/root/.rustup`) did
  not stop the hits above.

`CARGO_INCREMENTAL=0` is part of the list, because sccache declines a crate compiled
incrementally, and it stays for the warm-up and the gates: the cold build is paid in
every session. The variable is part of every entry's key, so with it unset a build of
the whole `dev` suite from an empty `target/` took 318 s with no hit, against 108 s at 98%.
(sccache refuses to start under `CARGO_INCREMENTAL=1`.) Only the edit loop turns it
off (*The edit loop*, below).

### The edit loop

`make loop CRATE=rusty-render ARGS='--features dev <filter>'` runs one crate's tests
built incrementally. It *unsets* the variable for that call: `--config
build.incremental=true` would not do, since the variable beats cargo's config. On a
desktop, where nothing sets it, the verb is plain `cargo nextest run`.

A line changed in one function of `rusty-render`, then one cheap test, in a cloud
session (4 cores, `target/` warm, the crate's tests built once before), three samples
or more, median:

| `cargo nextest run -p rusty-render` | each edit today | each edit, `make loop` | first `make loop`, once |
|---|---|---|---|
| default features | 33 s | 8 s | 66 s |
| `--features dev` | 48 s | 10 s | 76 s |

The first call compiles the workspace crates the one under test builds on, so the loop
pays for itself by the third edit.

- **The two kinds of build sit side by side in one `target/`**: incrementality is part
  of an artifact's file name, so neither pushes the other out (after the loop, a plain
  edit still recompiled one crate, and the loop's next edit still took 8 s). No second
  target folder; `target/debug/incremental` took 3.5 GB after both rows above.
- **Build the crate once without the loop first** (`cargo nextest run -p <crate>
  --no-run`, with the same features). A dependency compiled with the variable unset
  misses the shared cache: from an empty target folder that build took 339 s through
  the loop's environment and 233 s without (one sample each).
- **A gate run after the loop still hits the cache**: the `dev` test build from an
  empty `target/debug`, after the runs above, hit 91% of its Rust compiles.

**Reading the hit rate.** `sccache --show-stats` in the session (`Cache hits rate`,
with `Cache misses` and `Non-cacheable calls`); `fill`'s job summary prints the
same after each push to `main`. A low rate means an input differs between the
writer and the reader: compare the `rustc` command lines' paths and flags.
`target/warm.log` says how long the warm-up took.

## A cloud session's warm-up

Without the shared cache, every cloud session starts with an
empty `target/`, so its gates compile the whole workspace: in a 4-core container a
one-line round's gates took about 16.5 minutes from empty, about 15 of
them compiling. So the session-start hook (`.claude/hooks/session-start.sh`, its
`warm` line) starts `.github/scripts/warm_target.py` detached and niced: it builds
the workspace's clippy lines, the `default` and `dev` test builds (`--no-run`) and
`fuzz-check`'s compile, as the `Makefile` writes them, logging to `target/warm.log`
(last line `warm: finished`, about 13 minutes from empty). A gate run meanwhile
prints `Blocking waiting for file lock` and waits for the build it needs anyway: let
it. The same round after the warm-up took 413 s. `warm_target.py --plan` lists the
builds; its docstring has the measurements and what it leaves out.
