## `Scene`

The structural-authoring surface: the API equivalent of the editor's GameObject
menu (create), the Hierarchy's Destroy and the inspector's parenting + Add
Component menu. Every verb routes through the shared `edit::authoring` module, so
it behaves identically to the editor and uses the same default values.

| Function | Signature | Returns |
|---|---|---|
| `Scene.FindEntityByName` | `(name)` | `id` of the first entity so named that is active in the hierarchy, "first" in the scene's entity order, as Unity's `GameObject.Find` (or `nil` if none, as `null` there). Unlike Unity's it is cheap: the engine keeps a name index, so a call costs about the same on a map-sized level as on an empty one and calling it in `Update` is fine (except where many inactive entities share the name ahead of the active one: each is checked) |
| `Scene.CreateEntity` | `(name, [primitive])` | new entity `id` |
| `Scene.Deactivate` | `(id)` | — |
| `Scene.DestroyEntity` | `(id)` | `true` if an entity existed at `id` |
| `Scene.AddComponent` | `(id, kind)` | `true` if the entity exists |
| `Scene.RemoveComponent` | `(id, kind)` | `true` if the entity exists |
| `Scene.AddScript` | `(id, path, [fields])` | `true` if the entity exists — see below |
| `Scene.SetParent` | `(id, parent_id)` | — (errors on a parenting cycle); a `nil` parent unparents, as Unity's `SetParent(null)` |
| `Scene.ClearParent` | `(id)` | — |
| `Scene.GetName` | `(id)` | the entity's name, as Unity's `gameObject.name` (`nil` for a missing or `nil` id) |
| `Scene.SetName` | `(id, name)` | `true` if an entity existed at `id` — renames it, as the inspector's name field does, and in edit mode the new name is saved with the scene (a rename during Play reverts on Stop, like every Play-time change). As in Unity, an empty name and a name another entity already has are both allowed (`FindEntityByName` returns the first match) |
| `Scene.SetActive` | `(id, active)` | `true` if an entity existed at `id` — Unity's `SetActive`; its callbacks follow the edge (`OnEnable` / `OnDisable`) |
| `Scene.IsActive` | `(id)` | Unity's `activeSelf`: the entity's own `active` flag (`false` for a missing or `nil` id; an inactive ancestor still hides it) |
| `Scene.IsActiveInHierarchy` | `(id)` | Unity's `activeInHierarchy`: `true` when the entity and every ancestor are active (`false` for a missing or `nil` id) — what decides whether it draws, simulates and ticks |
| `Scene.SetStatic` | `(id, static)` | `true` if an entity existed at `id` — the inspector's **Static** checkbox. Unlike Unity's editor-only `GameObject.isStatic`, rusty's flag is live: from the next tick a static entity is a fixed physics body (a Rigidbody stops moving, any solid pair left with no dynamic side ends, and any trigger pair with another static collider: `OnCollisionExit` or `OnTriggerExit` fires though the two still touch), its shadow moves into the cached static bake, and probe lighting skips it. The navmesh and the lightmap read it at their next bake, so rebake after changing it (`Lighting.md`) |
| `Scene.IsStatic` | `(id)` | the entity's Static flag (`false` for a missing or `nil` id) |
| `Scene.GetParent` | `(id)` | the parent's `id`, or `nil` (also for a `nil` id) |
| `Scene.GetChildren` | `(id)` | array of child ids, in hierarchy order (empty for a `nil` id) |
| `Scene.FindChild` | `(id, path)` | the descendant at name path `path` (`"Viewport/Content"`), or `nil` (also for a `nil` id) |
| `Scene.GetScript` | `(id, name)` | the entity's live script instance named `name`, or `nil` (also for a `nil` id) — see below |
| `Scene.Save` | `([path])` | the written path — with several scenes loaded, a bare `Save()` writes each to its own file and returns the active one's path; see *Authoring several scenes* |
| `Scene.New` | `([path])` | `nil` — with a `path`, Unity's `NewScene` in `Additive` mode: an empty scene at `path` joins the loaded ones (edit mode only; errors when a file is already there or `path` is loaded); see *Authoring several scenes*. With none, the editor's File ▸ New: the World becomes an empty scene (no entities, default ambient, sky and layers) with no current scene file, so `GetActivePath()` reads `nil` and a bare `Save()` errors until `Save(path)` names one. An unsaved scene is discarded without asking, as `Load` discards it; an open editor drops its entity selection and its unsaved mark. Edit mode only: errors during Play |
| `Scene.Load` | `(path, [mode])` | `nil`, or in edit mode a warning string when the scene loaded but its lighting sidecar did not (errors, naming `path`, if there is no file there). `mode` is Unity's `LoadSceneMode`, `"Single"` (the default) or `"Additive"`, any case — see *Additive scenes*; in edit mode an `"Additive"` load joins at once, errors when `path` is already loaded (the first scene's included), and returns a warning string when the scene's layers differ or it carries bakes it does not apply |
| `Scene.LoadAsync` | `(path, [mode])` | Unity's `LoadSceneAsync`: an operation id (an integer) for the load, prepared in the background and swapped in on a later tick — see *Loading scenes*. In edit mode the scene loads at once, as `Load`, and the operation is already done (errors, naming `path`, if there is no file there). `mode` as `Load`'s |
| `Scene.Unload` | `(path)` | — Unity's `UnloadSceneAsync`: the loaded scene at `path` (the `"Single"` one or an additive one) leaves the loaded set at once and its entities are destroyed at the tick's tail (errors when `path` is not loaded, and for the last loaded scene); in edit mode they are removed at once — see *Additive scenes* |
| `Scene.MoveTo` | `(id, path)` | — Unity's `SceneManager.MoveGameObjectToScene`: the root `id` and its children join the loaded scene at `path` (errors for a child, a dead id, or a `path` not loaded) |
| `Scene.SetActiveScene` | `(path)` | — Unity's `SetActiveScene`: the loaded scene at `path` becomes the active one, whose settings the World takes and which run-time spawns join (errors when `path` is not loaded) |
| `Scene.GetLoaded` | `()` | array of the loaded scenes' paths, in load order (the `"Single"` one first; `""` for a scene with no file) |
| `Scene.Of` | `(id)` | the path of the scene the entity belongs to, Unity's `gameObject.scene`: its root's scene, or `"DontDestroyOnLoad"` under a `DontDestroyOnLoad` root (`nil` for a missing or `nil` id, and for a scene with no file) |
| `Scene.GetOrigin` | `()` | `x, y, z`: the metres the [floating origin](#the-floating-origin) has shifted the World by, so a World position plus them is the authored one (`0, 0, 0` outside Play and while the setting is off) |
| `Scene.SetOriginFocus` | `(id)` | — the entity whose distance from zero decides a [shift](#the-floating-origin) (a `nil` or missing one goes back to the main camera) |
| `Scene.GetLoadProgress` | `(op)` | the operation's `progress`: from `0` toward `0.9` while loading (in the editor's Play and the player, as the worker and the GPU warm-up go; `0` throughout on a headless run), `0.9` once ready (it holds there while activation waits), `1` once swapped in; `0` for one that failed, was replaced or is unknown |
| `Scene.IsLoadDone` | `(op)` | its `isDone`: `true` once swapped in, failed or replaced, and for an id this Play session never opened |
| `Scene.GetLoadStatus` | `(op)` | `"loading"`, `"ready"` (prepared, waiting for activation or the tick's end), `"done"`, `"failed"`, `"replaced"` (another load came first), or `"gone"` for an id this Play session never opened |
| `Scene.SetAllowSceneActivation` | `(op, allow)` | `true` if `op` is a queued `LoadAsync` operation, not yet activated — its `allowSceneActivation` (default `true`): while `false` the operation holds at ready, the current scene running, until it is set back |
| `Scene.GetActivePath` | `()` | the active scene's file, or `nil` |
| `Scene.DontDestroyOnLoad` | `(id)` | `true` if an entity existed at `id` (errors outside play) |
| `Scene.SavePrefab` | `(rootId, path)` | the written path |
| `Scene.Instantiate` | `(path, …)` — see below | new entity `id` |
| `Scene.InstantiateUnpacked` | `(prefabPath, [parentId])` | new entity `id` (an unlinked copy) |
| `Scene.RevertPrefabOverrides` | `(instanceRootId)` | — (drops overrides, restores the source) |
| `Scene.ReimportPrefab` | `(instanceRootId)` | — (re-baseline from source, re-apply overrides) |
| `Scene.ApplyPrefabToSource` | `(instanceRootId)` | count of entities written back into the `.prefab` |
| `Scene.ApplyPrefabFieldToSource` | `(entityId, key)` | — (writes one override to the `.prefab`) |
| `Scene.RevertPrefabField` | `(entityId, key)` | `true` if an override was reverted, `false` if there was none at `key` |
| `Scene.ListPrefabOverrides` | `(instanceRootId)` | array of `"localId:key"` strings (a JSON pointer, `+/component`, `-/component`) |

**Active, self and in the hierarchy (#1363).** As in Unity, `SetActive(pivot, false)`
hides and stops the whole subtree under `pivot`: its children stop drawing (meshes,
skinned meshes, particles, lights, decals, UI), simulating (bodies, colliders, nav
agents, audio) and ticking (scripts, Animators), and each child's scripts get
`OnDisable`. The children's own flags are untouched, so `IsActive(child)` stays
`true` while `IsActiveInHierarchy(child)` reads `false`; reactivating the pivot
brings back exactly the children that were active on their own. An `AudioSource`
stops its voice when its entity goes inactive and, when `play_on_start` is set,
plays again when it comes back (Unity's play-on-enable). Meshes and textures stay
uploaded while hidden, so showing a holstered weapon costs no load.

**Hierarchy reads (#422).** `FindChild` walks one level per `/`-separated
segment, taking the first child with that name in hierarchy order — Unity's
`transform.Find`. A widget script finds its own parts this way (a slider's
`"Handle Slide Area/Handle"`), so nothing stores an id a prefab stamp would
invalidate. `GetScript(id, name)` is Unity's `GetComponent<T>()` for script
components: `name` is the script's file stem (`"button"` for `button.lua`), and the
result is the very table the script's callbacks run on — so an owning script reads
a widget's state and hands it callbacks (`Scene.GetScript(b, "button").on_click =
function(id) … end`). It is `nil` outside play, and for an entity spawned this tick
until its scripts load at the head of the next (see the spawn note in
[`index.md`](index.md)). From a scenario, which runs in a VM of its own, the
result is a handle instead: fields copied by value, and a function field a proxy
that runs the game script's function in the gameplay VM (`GetScript(p,
"fp_controller"):Refill(30)`, #1580; `docs/testing.md`, *What a scenario can
call*). A call's side effects stand even when its return cannot cross back (a
function, or a table holding one): the error says the call itself ran.

**`primitive`** (optional) is one of the GameObject menu's primitives,
case-insensitive: `Box`, `Sphere`, `Plane`, `Cylinder`, `Capsule` (meshes) or
`PointLight`, `DirectionalLight`, `SpotLight`. The sizes are Unity's: the Box is
1 × 1 × 1, the Sphere diameter 1, the Cylinder diameter 1 and height 2 along Y
(−1..1), and the Capsule radius 0.5, full height 2, along Y. The Plane is 15 × 15 on XZ, one quad; for vertices a
vertex shader can move (`vertex_waves`, [`Shader.md`](Shader.md)), cut it into a grid
with `Component.Set(id, "Mesh", { subdivisions = 64 })`: 1–256 quads per side,
`(n + 1)²` vertices, the same size and UVs, saved with the scene (the Inspector's
Mesh card has the same field). A count out of range, or on another shape, is an
error. As Unity's `GameObject.CreatePrimitive`, a mesh primitive comes with the
`Collider` matching its mesh, so a level built from primitives is solid (rays hit
it; the navmesh bakes on the parts marked `Scene.SetStatic(id, true)`, as it reads only
static colliders): the Box a `Box` 1 × 1 × 1, the Sphere a `Sphere` of
radius 0.5, the Capsule *and the Cylinder* a `Capsule` of radius 0.5 and height 2
along Y (Unity gives a cylinder a capsule too), and the Plane a `Mesh` collider
(`convex = false`) on its own mesh. A light primitive gets none. A light primitive
(or a `Light` added with `Scene.AddComponent`) casts shadows, where
Unity's new point and spot lights cast none (a lamp must not shine through a wall
unasked; `Light.md`, *Shadows*; `Light.SetCastShadows(id, false)` turns them off). It is
`Baked` in edit mode and `Realtime` while the game plays, since no bake can take in a
light made at runtime (`Light.md`, *Mode*). For a draw-only
part, remove it: `Scene.RemoveComponent(id, "Collider")`. The editor's Create menu
makes the same entity. Omit `primitive` (or pass an unknown name) to create a bare entity carrying
only its mandatory `Transform` — the menu's **Create Empty**.

**`kind`** is one of the Add Component menu's first-class components,
case-insensitive: `Mesh` (aliases `MeshFilter`, `MeshRenderer`), `Light`, `Animator`, `Collider`, `RigidBody`,
`Texture` (alias `Material`), `NavMeshAgent` (alias `NavAgent`), `NavMeshObstacle` (alias
`NavObstacle`), `OffMeshLink` (alias `NavMeshLink`), `NavMeshModifierVolume` (alias
`NavModifierVolume`), `NavMeshModifier` (alias `NavModifier`), `AIPerception` (alias `Perception`), `Camera`, `Particles` (alias `ParticleSystem`),
`PostProcessing`, `Audio` (alias `AudioSource`), `AudioReverbZone` (alias
`ReverbZone`), `Canvas`, `RectTransform`,
`Image`, `CanvasGroup`, `RectMask` (alias `RectMask2D`), `Mask`,
`BackdropFilter` (alias `Backdrop`), `Text` (aliases
`TextMeshPro`, `TextMeshProUGUI`), `Shape`, `Selectable`, `LayoutGroup`, `LayoutElement` (alias
`ContentSizeFitter`), `Joint` (aliases `FixedJoint`, `HingeJoint`,
`CharacterJoint` — all add a default `Fixed` joint; set its kind with
`Joint.SetKind`), `Breakable`, `CharacterController` (alias `Character`), `LODGroup` (alias `LOD`),
`GrassRenderer` (alias `Grass`),
`LightProbeProxyVolume` (aliases `ProxyVolume`, `LPPV`), `Trail` (alias `TrailRenderer`),
`Line` (alias `LineRenderer`).
Each is added with the inspector's default values; adding an
existing kind replaces it. An unknown kind is an error that lists the kinds.
`Mesh` is Unity's Mesh Filter and Mesh Renderer in one: adding it attaches the
toolbar's `Box`, and, as adding an existing kind replaces it, adding it to an
entity that already has a mesh replaces that mesh with the `Box`, an imported or
skinned one included. Removing it keeps the entity, its id and its `Collider`, so
a blockout box can stay an invisible collider (Unity's
`Destroy(GetComponent<MeshRenderer>())`). A `Mesh`-shaped collider (the one an
imported model gets) keeps the removed mesh as its own, Unity's
`MeshCollider.sharedMesh`: the entity still collides and still reaches the navmesh,
and the scene saves the mesh's reference on the collider (`shared_mesh`) and
rebuilds it on load and when its model is re-imported (a changed Scale Factor or
file; a sub-object that now imports empty keeps the old copy). Adding a `Mesh` back drops that copy, and the collider follows the new
mesh, its box refit to it. A collider's collision mesh (`Physics.md`, *Collision
mesh*) is neither kept nor dropped by either: it stays, and still sizes the box. As in Unity, where a renderer holds its materials, removing the
`Mesh` drops the entity's `Material` reference too (the library asset stays). (Scripts attach by path, not as a defaulted kind: see
`AddScript`.)

**`AddScript(id, path, [fields])`** is the Add Component menu's script entries:
it appends the script at `path` (project-relative, as the inspector stores it:
`"assets/scripts/ui/dropdown_item.lua"`) to the entity's scripts, never replacing
one, since an entity holds many. `fields` sets the script's `fields` values away
from their defaults, as the inspector does: numbers, booleans and strings only
(anything else is an error and attaches nothing), and a name the script does not
declare is ignored. In Play the script loads at the head of the next tick, like a
spawned entity's, so `GetScript` sees it from then on. The engine's Dropdown
attaches its list items' click script this way.

A script file is read and compiled once per Play (#1710), as Unity compiles a
MonoBehaviour class once: each instance re-runs the compiled file for a table of
its own, so its top level still runs once per instance (a top-level
`_ENV = setmetatable({}, …)` gives each instance its own globals), and spawning a
thousand copies reads the file once. A file that fails to compile is compiled once
too, and every instance attached to it logs the error. A file the engine re-writes,
or that the editor's file watch sees edited (in Play too), is read again for
instances made after that; live instances keep the version they were made from. A
build with no file watch (`play`, the player, a headless session) sees an outside
edit at the next Play. An error names the file and line
(`assets/scripts/enemy.lua:12: …`): `Syntax error compiling` when the file does not
compile, `Error running` when its top level fails.

**Component dependencies (`RequireComponent`).** A first-class component may
*declare that it requires another* — rusty's analog of Unity's
`[RequireComponent(typeof(T))]`. The rule is one declaration enforced identically on
every surface (editor Add menu, this API, and scene load):

- **Adding** a dependent auto-adds its requirement with defaults if missing, so
  `AddComponent` never fails on a missing dependency — `Scene.AddComponent(id,
  "PostProcessing")` on a camera-less entity also attaches a `Camera`.
- **Removing** a required component cascades to the dependents that require it —
  `Scene.RemoveComponent(id, "Camera")` also removes the entity's `PostProcessing`.
- **Loading** a scene validates the same rule: a hand-edited document with a
  dependent but no requirement gets the requirement auto-added (with a console
  warning), so the loaded scene always satisfies the rule.

The declared dependencies are **`PostProcessing` requires `Camera`** (a
color/bloom/SSR post-processing stack is inert without a camera to process) and
**`Image`, `Text`, `Shape`, `RectMask`, `Mask`, `BackdropFilter`, `Selectable`,
`LayoutGroup` and `LayoutElement` require `RectTransform`** (a graphic fills, a mask clips to, and a layout arranges
a rect — Unity's `Graphic`, `RectMask2D`, `Mask` and layout components declare the same),
and **`Joint` requires `RigidBody`** (a joint constrains a body — Unity's `Joint` too).

**`Scene.Deactivate`** is Unity's deferred `Object.Destroy`: it sets `active =
false` but leaves the entity in the scene. **`Scene.DestroyEntity`** is the
editor's Edit ▸ Delete (#1915): it actually removes the entity **and its whole subtree**,
as Unity's `Object.Destroy` does (#1283): its children and theirs, so a skinned
entity's bones and what hangs from them, and a bone's descendant bones (see
[`Animator`](Animator.md), *Bones are GameObjects*). In Play every script on the
subtree gets `OnDisable` (if active) then `OnDestroy`, each pass children before
parents. Unity documents no order here: the one public test (Unity 2017.4) saw
`OnDisable` children first but `OnDestroy` parents first, so rusty's `OnDestroy`
order is its own choice, kept the same as `OnDisable`'s (#1298). An engine destroy
in Play (a stale hitbox `Physics.GenerateHitboxes` drops) is queued the same way.
To keep a child, unparent it first: `Scene.SetParent(child, nil)`.

**Nothing keeps naming a destroyed entity** (#1264). Every reference to it is dropped, live and in the next
save: the selection, `DontDestroyOnLoad`, its lightmap entry, and each component
field that names it, which falls back to that field's `nil`. A `Joint` to it then
holds to the world (as Unity's does), a `Selectable`'s target graphic becomes the
Selectable itself, a sub-emitter slot or an LOD renderer is gone, a
[marker](RectTransform.md) that followed it loses its target and stays hidden (its
scripts keep running, so it can be given a target again), and a linked prefab
instance's override that named it becomes `nil` (an override in a list, such as an
LOD renderer, drops that element; the instance's other overrides are untouched). A
`Scene.Load` treats what it leaves behind the same way: an entity carried across by
`DontDestroyOnLoad` keeps no reference to an entity that did not survive, its
skeleton included: a bone left behind (one a script moved under an entity that was
not carried) is a missing slot, never an id the new scene's entities could be
given. A
reference to a bone is kept by the bone's name, so it survives a save, a load and a
re-import of the model.

**`Scene.Save([path])`** persists the live world. With no path it writes back to
the current scene file (the file the editor/session loaded); an explicit path
writes there and becomes the new current file (Save As). It errors if no path is
given and no current scene file is set, and during Play: the live world then holds
the play state, never the authored scene, so a save is refused and the file is left
as it was (#1340, Unity's rule). It writes what the editor's File ▸ Save writes (the
document and the bake files beside it) and clears the editor's unsaved mark as that
does; a save that errors leaves the mark.

### Loading scenes (#432)

**`Scene.Load(path)`** is Unity's `SceneManager.LoadScene`: it replaces every loaded
scene with the scene file at `path` (`"Single"`, the default mode). `Scene.Load(path,
"Additive")` loads it beside them instead: *Additive scenes*, below.

- **During play it is deferred to the tick's tail.** The call only records the
  request (a later `"Single"` call replaces every pending one; an `"Additive"` one
  queues behind them, and one load is swapped in a tick, in request order); the swap happens
  in the scene-load phase after the destroy phase, so it never happens in the
  middle of a callback and a replay swaps on the same tick every time. Code after
  the call still sees the old scene, and `Scene.GetActivePath()` still names the
  old file until the swap.
- **A window does not catch up on the load.** In the editor's Play and the
  player, the frame that swaps a scene in runs that scene's first tick and no other
  after it, and the time the load took is not owed to the game (as on entering
  Play), so the new scene opens without a burst of catch-up ticks, and no pose of
  the outgoing scene is blended into its first frames. A headless run steps one tick
  at a time either way.
- **A window draws a loaded scene only once its scripts have started.** That first
  tick runs before the frame draws, so `Awake`, `OnEnable`, `Start` and one `Update`
  shape the first picture, as in Unity: a camera `Start` turns, or an object it
  hides, is never seen as authored. It holds for `Load` and `LoadAsync`, `"Single"`
  and `"Additive"`, and for a load made as Play begins. The tick is lent, not added:
  the next one comes a tick later, so the game keeps its pace and a demo replays the
  same. A `Start` that loads another scene has it swapped in within that same tick,
  so the frame runs the next scene's first tick too and draws only the last of
  them, up to 8 such ticks a frame. While the game is paused (`Time.Pause`), only
  the ticks `Time.Step` asks for run, so a scene that a step swaps in shows as
  authored until the next step; so does a demo opened in the editor, which stands
  on the exact tick its timeline names.
- **Unload lifecycle.** Every script of the outgoing scene gets `OnDisable` (if
  its entity was active) then `OnDestroy`, exactly as `Scene.DestroyEntity`
  would, in the same order (children before parents). Its timers and coroutines stop, its sounds stop, and UI focus, hover
  and press state on it is dropped. Physics and the navmesh are rebuilt from the
  new scene. The new scene's scripts `Awake` / `OnEnable` / `Start` at the head
  of the next tick, before any `Update` — like spawned entities. Scripts their
  `Start`s attach (a widget from `UI.Create`, `AddScript`) load and wake before that
  `Update` too, as on entering Play, after a load of either mode.
- **`Scene.DontDestroyOnLoad(id)`** keeps the entity **and its children** alive
  across loads — the music player, the game manager, the persistent HUD canvas.
  Survivors keep their **ids**, components and running scripts, timers and
  coroutines; their scripts do not re-run `Awake`. A new-scene entity whose id a
  survivor already holds gets a fresh id instead, and keeps its baked lighting
  (its lightmap, a baked light's shadowmask channel) and its place in the baked
  occlusion culling under it; a survivor never inherits the new scene's. Its
  saved navmesh (or the one `Scene.LoadAsync` baked) is still used, since the
  navmesh holds no ids, unless a
  survivor itself carries a navmesh input (a static collider, a carving
  `NavMeshObstacle`, a modifier volume or an `OffMeshLink`): then the level is no
  longer what was baked, and it bakes in full on the swap tick. A survivor whose parent does
  not survive becomes a root, and the materials it uses come along unless the
  new scene defines one of the same name. Physics state (velocities) restarts
  from the survivor's transform, since the physics world is rebuilt. The mark
  lasts until the entity is destroyed or play stops; it is an error in edit mode.
- **Decals** go away with the scene, except those spawned with `persist = true`
  (`Decals.md`, #1518): those stay on a surviving owner, are re-attached by
  hierarchy path to the incoming entity where their owner was left behind, or
  stay put in world space, keeping their id and age.
- **Edit mode:** `Scene.Load` is the API face of the editor's File ▸ Open — the
  scene loads immediately (no callbacks: no scripts run in edit mode) and becomes
  the current scene file that `Scene.Save()` writes back to. It drops every
  decal of the old scene, `persist = true` ones too, as do File ▸ Open and the
  editor reloading a scene file changed on disk: persistence is for a Play-mode
  load only (#1649). If the scene document
  loads but its lighting sidecar does not, the scene is still loaded and still the
  current file (probes keep zero SH); `Load` returns the warning as a string.
- **Editor Play:** a `Scene.Load` swaps the running world, and **Stop restores
  the scene Play was pressed in** (and its scene file), not the one play ended in
  — Stop rewinds to the edit snapshot, as always. The standalone player has no
  Stop; it simply keeps running the loaded scene.
- **Errors:** a path with no file errors at the call, naming the path. In edit
  mode a file that fails to load errors at the call too, and the current scene
  stays. During play a file that exists but fails to parse at the swap is reported
  to the console, and the current scene keeps running.
- **Cost:** a `Scene.Load` does all its work at the tick's tail, so the window
  stops for as long as it takes. In a `dev` build each play-mode load logs what it
  cost, step by step, as one `Scene load <path>: <ms> (…)` console line, and
  `Debug.Stats()` keeps the same figures as `load_ms` and `load_<step>_ms`
  (`Debug.md`). To keep the game running meanwhile, use `Scene.LoadAsync`.

#### Loading in the background (#2123)

**`Scene.LoadAsync(path)`** is Unity's `SceneManager.LoadSceneAsync`: the next scene
is read, its meshes rebuilt, its sidecars read, its entities, physics world and
navmesh built off the tick (the navmesh baked when none is saved), while the current
scene keeps running and drawing; then it is
swapped in at a tick's tail exactly as `Scene.Load` swaps — same unload lifecycle,
same `DontDestroyOnLoad` survivors, same world. It returns an **operation id**: rusty's
namespaces hand out ids, not objects, so Unity's `AsyncOperation` is polled through
`GetLoadProgress`, `IsLoadDone`, `GetLoadStatus` and `SetAllowSceneActivation`, as
`EnvironmentQuery.Request`'s ticket is.

- **When it lands:** the operation becomes ready at the head of a tick, and with
  activation allowed it is swapped in at that tick's tail (its new scripts
  `Awake`/`Start` at the next tick's head, as after `Load`). Headless runs (`play`,
  `game --test`, a scenario) read it ready on the tick after the call, every run,
  with one exception: a call from `Awake` or `Start` on entering Play comes before
  that first tick's head, so it is prepared and swapped in on that same tick. In
  the editor's Play and the player a worker thread prepares it (a model it imports
  spreads over every core but two, which stay the running game's), then the renderer
  makes its GPU resources (below), and it is ready on the first tick head after both
  finish. Which tick that was, and the progress a script read meanwhile, are recorded
  in the demo, so a replay swaps on the same tick and reads the same progress.
- **Progress:** in the editor's Play and the player, `GetLoadProgress` climbs from `0`
  to `0.9` while loading: the worker's steps fill its first half and the GPU warm-up
  the second, published at a tick's head in whole percent. A headless run reads `0`
  until ready, as it has nothing to wait for.
- **One load at a time:** a later `"Single"` `Load` or `LoadAsync` replaces every
  pending operation (`"replaced"`, `IsLoadDone` true) and their preparation is
  abandoned: the worker stops at its next step. So does a pending one's when Play
  stops. An `"Additive"` one queues instead: the first pending load is prepared, then
  swapped in, then the next is prepared, so one held back with
  `SetAllowSceneActivation(op, false)` holds back every load behind it, as in Unity.
- **Errors:** a path with no file errors at the call. A file that does not parse
  ends the operation `"failed"`, reported to the console, and the current scene keeps
  running.
- **The GPU warm-up:** before a windowed host reports the operation ready, the
  renderer makes what the prepared scene draws with, while the current scene still
  draws: each mesh's buffers, every material map, the textures of its UI images,
  particles, trails and lines, the sky's panorama (and, on the load's own thread, the
  ambient light `Skybox` mode takes from it), the lightmap pages, its materials'
  custom shaders and bind groups, the targets of its active texture cameras
  (`target_texture`), the shadow maps its lights may cast into
  (`Light.md`, *Shadow memory*), and room for its records in the renderer's tables. Image files are
  read and decoded, and shaders compiled, on worker threads; a frame only takes what they
  finished. It spends at most a frame's budget at it, Unity's
  `Application.backgroundLoadingPriority` (`Application.SetBackgroundLoadingPriority`:
  4 ms a frame by default), and at least one resource a frame, so the new scene's
  first frame finds them made (`Debug.Stats()`'s `level_change_asset_uploads` and
  `level_change_pipelines_built` read `0`; its other `level_change_<count>` rows say what
  was left to that frame). The budget is checked between resources, so one resource can
  run past it by its own GPU upload (a texture's levels and mips, a lightmap page array).
  A retry of the level already loaded makes nothing: its meshes, maps, shaders and
  groups are still resident.
  Still made on that frame: its objects' records, the shadows of its static objects, the
  bind group of a material whose custom shader has parameters, its
  reflection probes' cubes, the meshes of its own library (`Mesh.Create`), a new
  sky's panorama binding and reflection cube, the mesh of a `.prefab` edited since
  the scene was saved, a texture camera's post effects, and whatever its scripts make in
  `Awake`, `Start` and the first `Update` (a decal, a HUD's textures, a camera with a
  `target_texture` the level before had not), which no file names.
  Headless hosts warm nothing; their first frame uploads it all.
- **What the old scene leaves:** after the new scene's first frame, the renderer
  releases the meshes, textures and lightmap page arrays no loaded scene still uses
  (Unity's unload of unused assets on a non-additive load), so a session of many
  levels holds one level's assets, not all of them; one both levels use stays, and
  so does what a `LoadAsync` still pending has warmed (`Debug.Stats()`'s
  `mesh_count`, `mesh_bytes`, `texture_bytes` and `lightmap_bytes`). A texture is
  kept while a loaded scene can draw it: a material map of any of its entities
  (inactive ones included), and its UI images (hidden ones and `SpriteSwap` sprites
  included), particles', ribbons' and mesh emitters' textures and its sky. The edit
  scene a Play started on counts as loaded until Stop, so Stop uploads nothing again;
  if Play's first tick loads another scene (a bootstrap scene's `Start()`), that edit
  scene keeps only what it drew, and Stop reads the rest again. Decal maps live in
  their own atlas and are not released.
- **What stays on the tick:** the swap itself — the outgoing scene's teardown, then
  the World, physics world and navmesh built off the tick put in place. With a
  `DontDestroyOnLoad` survivor the physics world and the navmesh are built there
  instead, over it, and the entities too when an id has to make way for a survivor's.
  An `"Additive"` load tears nothing down: its entities join the World there, and
  physics and the navmesh pick them up as they do a spawn's.
- **Loading screens:** a `DontDestroyOnLoad` canvas, shown before the call and
  hidden once the operation is done:

  ```lua
  local Loader = {}

  function Loader.Go(id, path)
      Scene.DontDestroyOnLoad(id)                -- the loading canvas survives
      Scene.SetActive(id, true)
      local op = Scene.LoadAsync(path)
      Timer.StartCoroutine(id, function(id)
          coroutine.yield(Timer.WaitUntil(function() return Scene.IsLoadDone(op) end))
          Scene.SetActive(id, false)
      end)
  end
  ```

  Set `Scene.SetAllowSceneActivation(op, false)` to hold a prepared scene (progress
  0.9) until the player presses a key.

#### Additive scenes

**`Scene.Load(path, "Additive")`** (and `LoadAsync`'s) is Unity's
`LoadSceneMode.Additive`: the scene at `path` joins the World beside the scenes
already loaded, which keep running untouched. A persistent scene holding the player
and the HUD beside a level, or a level made of pieces that come and go, is built
this way. In edit mode an additive load joins at once, and each scene is saved back
to its own file: *Authoring several scenes*, below.

- **One World, several memberships.** Every entity belongs to one loaded scene,
  `Scene.Of(id)`: a child to its root's scene (a root parented under another
  scene's entity moves into that scene, and a child detached with
  `Scene.SetParent(id, nil)`, or left by a parent's destroy, stays in the scene it
  was in), a root spawned at run time to the scene
  that was active when it was spawned, and a `DontDestroyOnLoad` root and its
  children to `"DontDestroyOnLoad"`. `Scene.GetLoaded()` lists the loaded paths in
  load order. During play the same file may be loaded twice; a path then names the
  first copy. In edit mode a file is loaded once.
- **Fresh ids.** The incoming entities are renumbered past every id the World has
  handed out, in the file's order, so an additive load never moves an entity
  already loaded and its ids depend only on what was loaded before it, in request
  order. Ids are never reused: a script holding one of an unloaded scene's ids
  sees it dead, and loading that scene again gives new ids.
- **When it lands:** as a `"Single"` load, at a tick's tail (`LoadAsync`: once ready),
  one load a tick in request order; its scripts `Awake` / `OnEnable` / `Start` at the
  next tick's head, which a window runs before it draws the scene (*Loading scenes*).
  The scenes already loaded keep their pace: the frame's other ticks still run, and
  what moves in them is drawn moving evenly across the join. Physics takes its bodies in on the next step, as it takes a
  spawned entity's. The active scene stays the active one.
- **`Scene.Unload(path)`** removes the scene from the loaded set at the call and
  destroys its entities at the tick's tail, exactly as `Scene.DestroyEntity` on each
  of its roots: `OnDisable`, then `OnDestroy`, their sounds and timers stop, their
  bodies leave physics. Unloading the active scene makes the first scene left the
  active one. The last loaded scene cannot be unloaded. After the frame that drew
  without it, the renderer releases the meshes, textures and lightmap pages only it
  used, as after a `"Single"` load.
- **`Scene.SetActiveScene(path)`**: the active scene's settings are the World's (the
  sky and skybox, ambient light, fog, the lighting and navigation settings), as in
  Unity; an additive scene's own take over when it is made active, and come back to
  it each time. `GetActivePath()` names the active scene. Layers and the collision
  matrix are the `"Single"` scene's: an additive scene whose own differ keeps none of
  them, with one console warning. Materials and library meshes merge by name: an
  incoming material of a name already taken with other values is renamed
  `"Name (1)"` for the incoming entities, as a prefab's is, and so is a library mesh
  (the entities drawing it and a Mesh collider keeping its copy follow the rename);
  an equal material or mesh is shared.
- **Baked data:** an additive scene brings its light probes and reflection probes,
  sampled together with every loaded scene's ([`Lighting`](Lighting.md#probes-per-loaded-scene)),
  its occlusion culling (PVS), which culls only its own objects
  ([`Lighting`](Lighting.md#occlusion-culling), *Per loaded scene*), and its lightmaps,
  which join the World's ([`Lighting`](Lighting.md#lightmaps-per-loaded-scene)).
  Its saved navmesh is not applied yet, with one console warning. The navmesh stays the World's: on the next tick it
  rebakes the regions an additive scene's static colliders and carving obstacles
  touch, as for a spawn's (in full when they reach past its bounds), so a large
  additive scene costs that tick a bake; an unload rebakes the regions it leaves. A piece
  [`Streaming`](Streaming.md) loads or unloads is rebaked a tile a tick instead.
  Making a scene active whose navigation settings bake differently rebakes it in full.
- **A `"Single"` load** with several scenes loaded replaces them all, but the
  `DontDestroyOnLoad` survivors, and the loaded set is that one scene again.
- **Editor Play:** Stop puts back the one scene Play began in, whatever was loaded,
  unloaded or made active meanwhile.
- **Errors:** `Unload` and `SetActiveScene` with a path that is not loaded error,
  naming the path and the loaded ones; so does an unknown mode.

#### Authoring several scenes

Unity's multi-scene editing: an agent builds a streamed map as pieces, each its own
scene file, loaded side by side in edit mode with `Scene.Load(path, "Additive")` or
started empty with `Scene.New(path)`.

- **Each scene saves to its own file.** `Scene.Save()` (and the editor's File ▸ Save)
  writes every loaded scene to the file it came from, each holding only its own
  entities; `Scene.Save(path)` with a loaded scene's path (however it is spelled: `./`,
  a symlink) writes that one and returns its loaded path, and with
  any other path saves the active scene there (Save As), which becomes its file. A
  scene with no unsaved edits saves byte-identical to what was read. A file keeps its
  own ids (the join renumbered them in the World), and an entity it never held takes
  one past the file's own `next_entity_id`. Materials and library meshes go back
  under the file's own names (an additive load may have renamed one `"Name (1)"`),
  and an entity moved in brings what it uses, renamed `"Name (1)"` if its name is
  taken there. A material or mesh no loaded scene held before goes to the file of the
  scene whose entities use it, and one nothing uses to the active scene's file; once
  saved, it is that file's.
- **No reference crosses scenes in a saved file.** A reference from an entity to one
  of another scene (a joint's connected body, a LOD renderer, a sub-emitter) is not
  written, and the console warns naming both entities and the other scene. In edit
  mode `Scene.SetParent` refuses a parent in another loaded scene; `Scene.MoveTo` the
  root there first. An entity no loaded file holds yet (one created since its scene
  was loaded or last saved: a prefab stamped, a rebuilt bone) is no move: it joins its
  parent's scene, as Unity's `Instantiate(original, parent)` does. During play a root parented under another scene's entity moves
  into that scene, as above.
- **Settings and bakes.** Each file keeps its own settings (the active scene's are
  the World's while it is active), and its own light and reflection probes, which it
  saves whichever scene is active, and its own lightmaps (its pages and entries, as it
  loaded or last baked them). The layers, collision matrix, occlusion, navmesh and probe
  SH files are the first scene's, which a save writes beside it; an additive scene's
  own are written back as it read them, and its bake files on disk are left as they
  are. `Lighting.BakeLightmaps()` bakes the loaded scenes together and writes each
  one's pages and file entries ([`Lighting`](Lighting.md#lightmaps-per-loaded-scene)).
  Every other verb that writes bake files beside the active scene is refused while
  several scenes are loaded, naming the others: Generate Lighting
  (`Lighting.Generate()`, `GenerateAsync()`, the button), Bake Occlusion,
  `Lighting.Bake()`, `Reflection.Bake()` and, in edit mode, `Navigation.Bake()`; a bake
  still writes one file's lighting from the whole World.
  `Probe.Bake()` writes no file beside the scene (its probes are the active scene's own,
  saved with it) and is not refused. Unload the others, or bake each scene alone with
  `Lighting.GenerateScenes`. With one scene left after an unload, the first scene bakes
  as it would alone: its lightmap entries and occlusion rows are written under its
  file's ids, as a save writes them, an entity made after the join included. A scene
  that joined additively, left alone, still bakes its navmesh (`Navigation.Bake()`) and
  reflection cubemaps (`Reflection.Bake()`), whose files name no entity, and its
  lightmaps in edit mode (`Lighting.BakeLightmaps()`, as above); its other bakes
  are refused until it is opened alone (`Scene.Load(path)`), as its entities hold other
  ids than its file's, and one never saved is told to save first.
- **An edit-mode unload drops what was never saved**: a library entry made since the
  load and used by nobody once the scene leaves (the active scene's unused materials
  included) goes with it, and the console warns, naming each one.
- **While a bake runs** (the editor's Generate Lighting, Bake Occlusion or bake
  queue), an additive load and `Scene.New(path)` are refused: the bake writes the
  loaded scenes' files, and the queue reopens the set it found.
- **An edit-mode unload** takes the scene's entities, and the materials and library
  meshes it brought that no other loaded scene holds and no staying entity uses (a
  root moved out of it keeps what it wears), so the next `Scene.Save()` writes nothing
  of it, a material it made since the join and never saved included. An edit made before it in
  the same console line still marks the scene unsaved.
- **Unsaved edits are per file.** The editor's hierarchy shows one group per loaded
  scene, the active one in bold and an unsaved one marked `*`; a group's right-click
  menu makes it the active scene, saves it, or unloads it. A file changed on disk
  reloads that scene alone (several changed at once each reload): the others keep
  their unsaved edits.
- **Play and Stop:** Play starts with the scenes loaded as they are, and Stop puts the
  same scenes, active scene and memberships back; a scene unloaded during Play comes
  back saved or unsaved as it was before Play.

### The floating origin

Unity's floating-origin script, built in: in a world tens of kilometres wide, the
World is shifted now and then so the action stays near zero, where a 32-bit position
still steps by a fraction of a millimetre (at 30 km it steps by 2 mm, which shows as
shaking near the camera and as bodies straying off course).

- **Off by default**, a project setting: `"floating_origin": { "enabled": true,
  "threshold": 4096 }` in `project.rusty`. `threshold` is in metres, at least 1024;
  a bad value keeps the default with one warning naming it.
- **When it shifts:** at a tick's tail, after the scene loads, when the focus (the
  entity `Scene.SetOriginFocus` named, else the main camera) is farther than
  `threshold` from zero along x or z. Each far axis moves by a whole number of
  1024 m steps, rounded, so the focus lands within 512 m of zero. The World never shifts
  more than 2^20 steps (about a million kilometres) from authored space: a focus past that
  (a body flung to 1e13 m) is refused with one warning, and the World stays where it is.
  Never vertically:
  heights (fog, a sea level, the navmesh's) stay as authored, and 10 km up a position
  still steps by a millimetre. It is decided from
  the sim's state alone, so a replay shifts on the same tick.
- **What moves:** every root `Transform` (children ride them), every physics body
  with its velocity kept, the navmesh and every agent's path (nothing is rebaked while
  1024 m is a whole number of the navmesh's tiles, as at the default spacing and 32 m tiles;
  any other tile rebakes it on the shift),
  obstacles, particles (on the GPU too), trails, world-space `Line` points, IK points
  (`Animator.SetIKTarget`, `Animator.SetIKHint`), decals,
  debug lines, AI memory, `Transform.position` tweens, environment queries in flight,
  the camera and what audio remembers, so nothing reads the
  shift as motion: no doppler chirp, no motion-vector streak, no blend across it.
  For the renderer the shift is a cut (as `Transform.Teleport`).
- **What does not:** baked data in authored coordinates (light probes, reflection
  probe boxes, the PVS) is read with the offset added; scene files stay in authored
  coordinates. A static keeps matching its occlusion bake after any number of shifts
  and through an `"Additive"` join, so culling stays on. Stop puts the World back where it was authored; a `"Single"` load
  shifts it back to authored space before the new scene lands (its
  `DontDestroyOnLoad` survivors with it, and a focus that was not one goes back to
  the main camera); an `"Additive"` scene joins at the shifted place, with the
  world-space data its file stores (a world-space `Line`'s points, an agent's target).
- **Scripts** see shifted positions everywhere. One that keeps positions in its own
  variables moves them in `OnOriginShift(id, dx, dy, dz)`, which every active script
  gets on the shift tick (and the survivors of a `"Single"` load get before it lands,
  with the offset back to authored space); `Scene.GetOrigin()` gives the accumulated offset, to
  report or store an absolute position.

### Prefabs

A **prefab** is a configured GameObject — a root entity plus its whole child
subtree, every component configured and every asset reference intact — saved to its
own `.prefab` asset so it can be stamped into any scene. It is the configure-once,
stamp-many template (Unity's prefab) and the runtime spawn primitive a wave-spawner
script calls.

Two flavours of instance, matching Unity:

- **Linked** (the default) — the instance keeps a live link back to the `.prefab`. On
  every scene load and on an explicit re-import, the instance is re-baselined from the
  current source so a later edit to the prefab propagates into all its instances. Per-
  instance edits are **overrides** the moment they are made, and survive that propagation.
- **Unpacked** (the v1 copy) — an independent snapshot with no link back to the asset;
  editing the source never touches it.

**`Scene.SavePrefab(rootId, path)`** extracts the subtree rooted at `rootId` and
writes it to `path` (a `.prefab` JSON document with local 0-based ids, the referenced
material slice, and no GPU buffers). Returns the written path; errors if no entity
has that id, an entity of the subtree draws a scene mesh, or the file cannot be
written. This is the same verb the hierarchy's right-click **Save as Prefab** runs:
the click writes `assets/prefabs/<name>.prefab`, says a failure in the console as an
error, and replaces a prefab already there with a console warning naming it.

**`Scene.Instantiate(path, …)`** is the single spawn verb; it dispatches on whether
`path` is a `.prefab` or an importable asset reference, so prefabs and assets share
one name and never drift.

- **`Scene.Instantiate(prefabPath, [parentId])`** — loads a `.prefab` and stamps a
  **linked** instance (the default): fresh deterministic ids, the prefab's materials
  merged into the scene library (an identical existing material is reused; a name-
  conflicting one is inserted under a uniquified name and the instance's references are
  rewritten to it), the new root parented under `parentId` (or the scene root when
  omitted), and a live link to `prefabPath` stamped on **every** entity of the instance.
  Returns the new root's id.

- **`Scene.InstantiateUnpacked(prefabPath, [parentId])`** — the same stamp **without**
  the link: the v1 independent copy. Use it when you want a one-off that must not track
  later source edits.

- **`Scene.Instantiate(modelPath, [name], [x, y, z])`** — a bare model path (no
  `::`) spawns the **whole model** as Unity's model prefab, the same verb as the model
  inspector's *Instantiate into Scene*: a root named `name` (the file name without its
  extension when omitted) at `(x, y, z)`, and under it one child per glTF node with
  that node's local transform, each mesh node carrying its sub-object as below. An
  empty node is an empty child; a `_LOD<n>` set of sibling nodes is one LODGroup (an
  Alt+D copy, `Crate_LOD0.001`, is a group of its own); a `_BREAK<n>` node hangs inactive
  from its whole ([`Assets`](Assets.md), *Models made to break*); what a skeleton's joint holds
  (a mesh on the joint, a gun under `Hand`) hangs from that bone's entity, so it
  follows the animation. Each skinned entity whose model has at least one clip (its own
  or borrowed through `clipsFrom`) gets an `Animator` playing the model's first clip, as
  Unity's model instance does, so `Animator.*` works with no `AddComponent`; a model
  with no clips gets none. Returns the root's id. The spawn is a **linked prefab
  instance of the model** (#1637): every entity links to the model file, keyed by its
  node path, so a Scale Factor change (`Assets.SetModelImportSettings`) or a re-written
  file rebuilds the open scene's instances from the new import at once and every other
  scene's on load, and an edit made to a part (a moved wall, a renamed node) is an
  override that survives it. The model's materials (`kit.glb::Wood`, or the one
  `kit.glb::#default` its unmaterialled nodes share) are the scene's once placed: an
  edit to one (`Material.SetColor`) shows on every instance of the model and survives
  a re-import, Play→Stop and a load, as Unity's extracted material does. The prefab verbs below work on it (`ListPrefabOverrides`,
  `RevertPrefabOverrides`, `ReimportPrefab`, `RevertPrefabField`) except the two
  apply-to-source ones, which error: a model is read-only, as in Unity. The instance
  takes the file's node tree too (#1665): a node added to the file is spawned under
  its parent node's part, and a node removed (or renamed) takes its part away with
  that part's overrides. What you added under a removed part (an entity of your own,
  another model's instance) is kept: it moves to the nearest part left, staying where
  it is in the world, as Unity keeps an orphaned added object; so does a part of the
  instance you moved under it, with its overrides. A part **you** remove is not a
  node the file gained: destroying one in edit mode (`Scene.DestroyEntity`, the
  hierarchy's Destroy) records it on the instance as a **removed part** (Unity's
  *Removed GameObject* override, listed as `"0:-part/<node path>"`), so a load, a
  re-import or a Scale Factor change never stamps it back; `RevertPrefabField(rootId,
  "-part/<node path>")` or `RevertPrefabOverrides` brings it back. A destroy during
  Play records nothing, since Stop restores the scene anyway. Moving a part out
  of its instance (`Scene.SetParent`, the inspector's parent field) **unpacks** it:
  it keeps its values, loses its link, and is recorded as removed the same way, so
  it is never stamped twice (Unity refuses that move without unpacking). Reverting
  that removed part brings back a **new** linked copy from the model; the unpacked
  one stays a plain entity beside it. Moving a part elsewhere inside its own
  instance keeps it linked, and a part you moved under another goes with it: destroy
  or unpack that one, and both are recorded removed. glTF has no stable node
  ids, so a part is matched to its node by path, and same-named sibling nodes by
  their order among themselves (`Kit/Cube`, `Kit/Cube[1]`): reordering two of them
  in the file swaps which part takes which node, and removing the first of two from
  the file destroys the **last** one's part (the survivor takes `Kit/Cube`, so
  `Kit/Cube[1]` is the node that went), its overrides with it.

- **`Scene.Instantiate(assetRef, [name], [x, y, z])`** — spawns one entity from an
  importable model sub-object reference (`path::sub_object`, the `reference` field
  `Assets.Manifest()` hands back), placed at `(x, y, z)` (the origin when omitted) and
  named `name` (the sub-object id when omitted). This is the API equivalent of dragging
  a glTF into the scene from Unity's Project window: it runs the importer to build the
  mesh, applies the sub-object's glTF material (deduped into the shared library, or the
  engine default when the glTF names none), and syncs a mesh collider when the asset's
  `.meta` sidecar records one. Returns the new entity's id; errors (without spawning)
  when the reference is malformed, the file fails to import, or the sub-object is absent.
  A reference splits on its **first** `::`: the sub-object name after it may itself
  hold `::` (`hero.glb::Body::Mesh`, taken verbatim from the model), so the path before
  it must end in a model extension and must not hold `::`. That is rusty's rule, not
  the OS's (Linux allows `:` in names); a project folder whose own name holds
  `::` is fine, because references are project-relative. A model under a folder such
  as `assets/my::kit/` is refused with an error naming the path and the rule, never
  spawned with a mesh that loads empty.
  A converted source (`.fbx`, `.blend`) is never converted during Play: as Unity refreshes its
  assets before Play and its runtime loads never import, entering Play brings every
  converted source under `assets/` up to date (and every instance in the scene with
  it), and Play then reads that import. A source changed during Play keeps its last
  import until Stop converts it. A source whose conversion failed plays from its
  earlier import, with a warning, when it has one; with none, or when it appeared
  during Play, the load fails with "import it in edit mode first", and a mistyped
  path with "file not found". The standalone player refreshes and holds the same way.
  A sub-object name that is the **base of a `_LOD<n>` set** (`props.glb::Crate` for
  objects named `Crate_LOD0`, `Crate_LOD1`) spawns the whole set as one entity carrying
  an `LODGroup`, one child per level, and returns the group's id — see
  [`LODGroup`](LODGroup.md).
  A sub-object with `_BREAK<n>` pieces (`props.glb::Vase`) comes with them, as inactive
  children ([`Assets`](Assets.md), *Models made to break*).

In every case the geometry is stored only as a reference and rehydrated on the next
scene load, exactly like a primitive's `primitive_type` — no GPU buffers are inlined.

#### Linked-instance overrides (revert / reimport / apply-to-source)

A linked instance's divergence from the source is its **diff** against the source as
the instance last took it (when it was stamped, loaded or reimported), held the way
Unity holds a prefab instance's overrides, in three kinds (a model instance adds a fourth, removed parts). It covers every present and
future component with no per-component code. Each override has a **key**, the name
`ListPrefabOverrides` lists it by and the field verbs take:

- **Property modifications**, one per changed leaf, keyed by its JSON pointer
  (`"/transform/position/0"`). A list's elements are addressed by index, and a list
  whose length changed has one **size entry**, `"<list>/#size"` (Unity's `Array.size`):
  removing a script is a size entry (plus the leaves of the scripts that moved up a
  slot), adding one is a size entry plus one entry holding the new script whole. The
  elements both lists hold keep following the source, so a source edit to a script
  the instance didn't touch still reaches it. A list whose length changed is **one
  override to Apply or Revert**, as Unity applies a whole array: `ApplyPrefabFieldToSource`
  or `RevertPrefabField` on its size entry or on any entry under that list takes the
  size and every entry of the list together. A size over 65 536 is skipped with a
  warning. A field the leaf diff can't split (an
  enum switched variant, such as a collider's shape) is one entry holding it whole.
- **Added components** (Unity's *added components*), keyed `"+/<component>"`
  (`"+/light"`): a component the instance has and the source lacks, held whole, so a
  Light or a Collider added to an instance child keeps all its values.
- **Removed components** (Unity's *removed components*), keyed `"-/<component>"`
  (`"-/camera"`): a source component the instance removed.
- **Removed parts** (Unity's *removed GameObjects*), on a model instance's root
  only, keyed `"-part/<node path>"` (`"-part/Kit/Wall"`): a part you destroyed or
  moved out of the instance (above). It is recorded when you do it, not diffed.

An entity id inside any of them (a Joint's `connected_body`, inside an added Joint
too) follows its entity: it is remapped when the bones respawn on Stop or a load, and
written to the source as the source's own id by the apply-to-source verbs.

As in Unity, **an edit to an instance is an override the moment it is made**, whatever
made it: the gizmo, the Inspector, a Lua setter such as `Transform.SetPosition`, the
MCP. There is nothing to record. The overrides save and load with the scene, survive
Play (leaving Play restores the edit-mode world exactly), and are re-applied when the
source changes, so a source edit still reaches every field the instance did not edit.
The instance **root's position and rotation are always the instance's own**: they never
come from the source and are never overrides. A source applied to during Play reaches
the edit-mode instances on Stop, each keeping its own edits.

The overrides are exactly the instance's current diff: an edit the author reverts (a
component removed and re-added, a collider shape switched back, an added component
removed) leaves no override behind. So an override on a component or field the source
has **removed** is dropped; Unity keeps it as an "unused override", rusty doesn't.
While an instance's source file is **missing** (it was loaded without one),
the instance keeps the overrides it was saved with, but an edit made meanwhile is not
tracked as an override until the source is back: the edit stays in the scene, and the
source, once it returns, overwrites it on the next load or reimport.

Edits flow in two directions. **On-instance** verbs keep edits local to this instance;
the **apply-to-source** verbs push them up into the shared `.prefab` so *other* instances
get them.

On-instance:

- **`Scene.RevertPrefabOverrides(instanceRootId)`** — drop every override and rebuild
  the instance straight from the current source (it becomes a pristine copy; a model
  instance takes the model's node tree too).
- **`Scene.ReimportPrefab(instanceRootId)`** — re-baseline from the source and re-apply
  the overrides on top: non-overridden fields pick up the latest source,
  overridden ones win. This is the same propagation that runs automatically on scene
  load.
- **`Scene.ListPrefabOverrides(instanceRootId)`** — the read verb: the instance's
  overrides as `"localId:key"` strings, sorted (e.g. `"1:+/light"`, `"1:-/camera"`,
  `"1:/scripts/#size"`, `"1:/transform/position/0"`, and on a model instance's
  root a removed part, `"0:-part/Kit/Wall"`).

Apply-to-source (the Unity "Apply → Prefab" direction):

- **`Scene.ApplyPrefabToSource(instanceRootId)`** — write *every* override back
  into the source `.prefab` document on disk, then clear them on the instance (it now
  matches the source). Other instances of that prefab pick the change up on their next
  scene load, `ReimportPrefab` or leaving Play. Returns the number of entities written.
- **`Scene.ApplyPrefabFieldToSource(entityId, key)`** — write *one* override back
  into the source (a leaf, a list's size, an added component, or a removal), then drop
  just that override and reimport so it re-tracks the source (the instance's other
  overrides are untouched). `key` is one `ListPrefabOverrides` lists, without the
  `localId:` prefix. A key in a list whose length changed applies that whole list
  (its size entry and every entry under it): applying after removing the first of
  two scripts leaves the source with only the second. `entityId` may be any instance
  entity — root or child; the verb
  resolves the instance root itself. Errors if the entity carries no override at
  `key`.

Its per-field opposite:

- **`Scene.RevertPrefabField(entityId, key)`** — Unity's *Revert* on one override:
  drop just that override and reimport, so what it covered tracks the source again (a
  reverted `"+/light"` takes the added light away, a reverted `"-/camera"` brings the
  source's camera back, a reverted size entry or element of a list whose length
  changed gives the whole list back to the source).
  The instance's other overrides are untouched. `entityId` may be any instance
  entity. Returns `false`, changing nothing, when there is no override at `key`, and
  errors on a model part whose node left the file since the instance last took it (it
  has nothing to revert to; the next reimport removes it). The
  prefab card's per-field revert button.

The verbs error if `instanceRootId` (or, for the field form, `entityId`) is not a
**linked** instance entity. **Scope (#216):** a `.prefab` instance is flat —
added/removed/reparented child entities are out of scope there (propagation matches
entities by the link's source `local_id`, adding/removing nothing structurally); a model
instance takes its file's node tree (above). Nested prefabs are out of scope too, but an
instance placed under another instance's part, even of the same source, stays its own
instance: the verbs on one never reach the other.
Saving an already-linked instance back out with `SavePrefab` bakes it down into a fresh
flat prefab (no nested links).
