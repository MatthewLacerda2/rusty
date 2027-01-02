# CLAUDE.md — the renderer

This file loads when you work under `crates/render/src/`. The shaders live in
`engine/shaders/`, which has no CLAUDE.md of its own: **read this file before editing
a `.wgsl` there too.** The root `CLAUDE.md` keeps the project-wide rules;
`docs/testing.md` is the reference for GPU tests.

## Where render sits
- **Platform layer, downstream of the sim.** Render depends on the sim crates its row in
  `tools/lint/src/layers/table.rs` lists; no sim crate depends on `rusty-render`,
  `rusty-uidraw`, `rusty-ibl`, `rusty-postfx`, `rusty-rays`, `rusty-gpu`, `wgpu` or `egui`, not even in its tests (`make layers`). What the sim needs from shaders (validating a
  bake, say) lives in a sim module render reads, as `shadergen` does, never in a call up into render.
- The module root opts out of the clock ban because GPU timing is wall-clock; the opt-out stays at the root, never in a file below it.

## The retained scene
- **A camera's mesh solids come from `render::scene`, not a walk of the ECS**. The extract
  (`Renderer::extract_scene`, once per frame in the `extract` frame stage) keeps one
  `RenderObject` per mesh entity per scene, updated from the change log (`ecs::changes`): a
  move re-places the object, any other change re-derives it, and a frame that changed nothing
  walks no object. Batch keys name a mesh by its `MeshHandle` (`Renderer::gpu_mesh_of`).
- **A new per-object input is kept or read per camera, on purpose.** Kept: derive it in
  `extract_object` or `pose_object`, and make sure whatever changes it re-derives the object
  (a change channel, a scene value's revision read in `scene/inputs.rs` (`scene::revision`),
  or `Retained::touch` at the renderer-side write, for an input every key reads). Per
  camera: read it in `scene/draw/mod.rs`. `scene/inputs.rs` lists every input by which way it is
  held. Add a case to `scene/equivalence_tests.rs`, which holds that an incrementally kept
  scene equals one built from scratch.
- **The shadow sweeps gather from the objects too**: a caster's cast mode, clips and
  static-bake terms are kept on its `RenderObject`; the static bakes' key,
  `RenderScene::statics_key`, is refolded only when a static object was re-derived. A new
  input a shadow reads is kept or read per frame the same way, and `shadows::statics_key` (the
  tests' from-scratch digest) folds it too; one a `Casts::ByView` static's shadow reads
  (`passes::shadows::kept`) touches it or joins `Seen`, and `EVENTS`. A static sweep keeps what it read of each static (`casters::statics`) until the index drops it: its `Candidate` holds only what the object says, and what a camera or a frame decides is asked at each sweep. Sweeps and camera culls
  gather through a BVH of the statics (`scene/casters/`, `tree_equals_walk`), rebuilt with that key.
- **A static opaque object's draws are kept as a row** (`scene/statics/`), gathered with no
  `DrawItem`, nearest depth bucket first by a counting sort (`NearestFirst`). A path changing a static without re-deriving it touches it there and
  in the BVH (as a pose does), which draws it item by item until a rebuild; so does what one
  camera decides (an outline, a proxy volume: `cull_scene`). `draws_as_items` holds both equal.
- **What an object holds lives on the GPU in its slot**: its `ObjectData` (world matrix,
  probe SH, lightmap) sits at its slot of the object table (`scene/table.rs`), written where
  it changed (`gpu/draw_buffers/objects.rs`). A camera's `InstanceData` is 16 bytes naming
  the slot plus what the camera decides (reflection probes, proxy volume, motion history in
  the joint array). A new per-object value the shader reads goes into `ObjectData` (Rust and
  `forward/bindings.wgsl`), written in `pose_object`; a per-view one into `InstanceData`,
  and the fragment stage gets it through `VertexOutput::instance`, which binds 8 of its 16
  storage buffers and never the instances.
- **An `LODGroup`'s cross-fade is a share of the pixels** (`LodSelection::fade`), in the top byte
  of `InstanceData::motion` and in `CasterData::lod_fade`. Every fragment entry drawing a solid
  ends in `fade_clip`: last, as a dropped pixel's neighbours take their texture level from it. **A mesh's generated level is a camera's**, picked once where its solids are gathered (`lod::mesh_levels::LevelPick`) and carried as the batch key's index range: a pass takes its range from the batch, never from the mesh, or its depth disagrees. A kept row holds every level's batches, so a change rebuilds nothing. A capture, a shadow, a ray and a mesh whose shader moves its vertices use the full one.
- **A material's record lives on the GPU in its slot too**: one `MaterialData` per (scene,
  library material, `Variant`) in the material table (`scene/records.rs`), written where it
  changed; a batch key names the slot (`BatchKey::record`) and carries what the CPU decides
  a pass by (`BatchKey::traits`). Each frame names a slot by its value class's least slot
  (`scene/classes.rs`, `MaterialRecords::rep`) before it batches, so equal records under
  different names (each entity's own `Material.Set*` material) share a draw; a record is
  written only through `MaterialRecords`, which keeps the classes. A library edit that moves
  only a record's values (a colour, a scalar, the params: `records::rekeys` false) rewrites
  its records and param buffer in place and re-derives no object; any other edit re-derives
  only the objects naming that material (`RenderScene::by_material`). A record never reads
  the entity: a per-object input is a `Variant`, the object record, or the instance.
- **Occlusion culling reads the scene's baked PVS** (`scene/occlusion/`): one per loaded
  scene (`Scene::pvs_sets`), each hiding only that scene's members, and re-checked against a
  baked object's fingerprint only after that static object changed (a whole bind when the
  PVS, the objects or the `LODGroup`s' renderers changed); it may keep what is hidden, and
  culls what a camera sees only through a gap the bake's sampled points miss (about a metre,
  `docs/api/Lighting.md`, *What it can miss*). A new path that decides what a camera draws
  reads it through `Renderer::occlusion_eye`, so a capture, an orthographic camera and a far
  near plane cull nothing. A light's shadow views read it through
  `OcclusionBinding::shadow_row` (the light's cell, culling nothing while a matching
  occluder casts no shadow) and only for a tile whose statics are drawn into it. No
  PVS hides an object that leans (`RenderObject::outside_pvs`). A light inherits the camera's
  gap caveat, and a still light's cached tile keeps a shadow so lost until it re-bakes. **A streamed world's stand-ins are no `RenderObject`s** (`passes::stand_ins`): the scene pass draws them after the solids, writing their own depth, so no Hi-Z, shadow, ray tree or bake sees one, and a prepass only on the surface cache's camera (`ScenePassFrame::stand_ins_laid`), which lights them by it. **A `Gpu` emitter's meshes are none either** (`passes::particles::gpu::solid`): one batch an emitter (`BatchKey::emitter`), whose instances `forward/bindings.wgsl` reads from the particles' buffer, drawn in the `debris` stage, after the depth particles collide with is kept; a new pass over `FrameDraws::transparent` gets the glass ones through `draw_batches`, one over the opaque batches adds `FrameDraws::debris` itself. **Grass is no `RenderObject`** (`grass/`): its clumps, a pure function of seed, ground and settings, are grown an 8 m cell at a time and kept in one buffer, bound where the instances are, in the order they outlast each other as the camera leaves: `grass::thin` draws a cell's first, and `forward/grass.wgsl` fades each by the same rule (change both). `grass::cull` then keeps, on the GPU, the clumps in view that stand (`there` and `widened`, shared with the draw), nearest first, as `GrassDraws::culled`: a new way to move a clump widens its bounds there (`FieldRow`). `draw_solids` draws a batch a cell (`OpaqueBatches::grass`) in every pass but the depth ones, after the other solids and before the grounds it stands on (`BatchKey::ground`: the object that carries the `GrassRenderer`, in a batch of its own), so a pass drawing solids goes through it. So WGSL reads an instance through `instance_of`. A clump shades as its ground: the ground's own `ObjectData`, normal and lightmap UV (`forward/clump_light.wgsl`), so an input that lights a ground by its object lights its grass. It reads the Hi-Z pyramid and is in none; no ray tree or bake sees it, and only the sun's first cascade its shadow (`grass_casters`), when it casts, each clump thinned there as the camera sees it (`shadow_caster.wgsl`, `cast_of`).
- **Then the GPU culls what is left by depth** (`passes::hiz`): a camera's draws are decided in
  this order: mask, LOD, frustum and size (`scene/cull.rs`), the PVS row, then its `occlusion`
  stage, which draws last frame's visible set's depth, builds the Hi-Z pyramid and tests every
  opaque instance's bounds, leaving `SolidResources::culled`: the kept instances and one
  indirect draw per opaque batch. Every pass that draws the opaque batches goes through
  `Renderer::draw_solids` with it (the forward and velocity pass; the depth prepass (SSAO's,
  SSIL's or the priming one) draws only its late set, `Culled::late`, over phase one's kept
  depth, so a new pass that draws depth before the forward pass loads that depth too); the
  batches are an `OpaqueBatches`, which hands out no slice, so the compiler refuses them to
  `draw_batches` (the translucents' path), which would draw what the cull hid. A transparent
  batch is never culled. `Renderer::hiz_culls` says which camera culls (the preset's
  `gpu_occlusion_culling`, the camera's flag, no capture); under `Auto`, `Renderer::plan_cull` decides before the solids are gathered, from last frame's triangles and a cull's counts (how many it saves, and what share) read a fixed number of frames later (`passes::hiz::auto`: a new input is a count, never a time). Under `On` the stage skips one testing fewer
  than `passes::hiz::MIN_INSTANCES` objects and drawing no batch by cluster
  (`Renderer::hiz_draws_enough`), leaving it drawn as with the flag off. Whatever the setting, a camera drawing fewer opaque instances than
  that is primed (`SolidResources::floored`: a prepass of its few batches), but in a static capture. An object is
  tested only when `camera_solids` lists it in `CameraSolids::tested`, so a new kind of instance
  (a particle, a ringed object) stays drawn. A material whose vertices move past the mesh's
  bounds (`RenderObject::moving`) is never listed (`scene/draw/mod.rs`, `hiz_testable`);
  `RenderObject::lean` pads a plant's bounds; an `impostor` card turns inside its own. What those indirect draws drew is the GPU's:
  `Debug.Stats`' `triangles` takes it from their args, read back with the stage's counts
  (`passes::hiz::drawn`), so a new pass drawing through `Culled` counts its calls on the CPU and
  its triangles from that read (`RenderCounters::add_read_draws`), the batches' whole count
  standing in only until a read has come back.
- **A big mesh is then culled by cluster** (`passes::hiz::clusters`): the import splits a
  static mesh of at least `asset::clusters::MIN_TRIANGLES` into clusters and reorders its
  indices to match (`MeshComponent::clusters`, valid only at the revision it was built for,
  so an edit drops it), and its GPU mesh leases rows of the renderer's one cluster table and
  a copy of its indices in one pool (`GpuMesh::clusters`, `clusters::pool`), so each cluster
  stage is one dispatch for the frame. In phase two a batch of such a mesh is drawn per
  instance from the camera's compacted cluster indices (`Culled::clusters`, `ClusterDraws`):
  `Renderer::draw_solids` does that for every opaque pass, so a new opaque pass gets it for
  free. Phase one still draws whole meshes. A cluster test reads the same pyramid through
  `hiz/hidden.wgsl`; both cull shaders import it and `hiz/scan.wgsl`, which keeps a batch's order.
- **The shadow maps are stand-ins until a scene needs them** (`passes::shadows::maps`), so no
  bind group of them is kept on a view, which would hold maps let go: `bind_shadow_maps` rebuilds
  the renderer's one, and any other is made and dropped within its frame; a new kind of light that casts is counted in `Casting`. The lamps' atlas changes size in `size_lamp_atlas` alone, before a frame's tiles are planned (`atlas::fit`); a cache that holds room in it counts what it needs in `Want::of`.
- **Rays trace the scene's static geometry through `rusty-rays`** (`crates/rays/`, named again as `render::rays`, which lists the objects for it: `Renderer::ray_objects`): a two-level tree (one
  per mesh, shared by its instances, and a top one over the static objects) kept on
  `RenderScene::rays`, rebuilt only after `RayTree::touch` (the hooks that touch the casters)
  left a static object placed or drawn otherwise, or an active camera's culling mask changed,
  and built the first time `Renderer::ray_tree` is asked. A pass tracing every frame takes it
  with `Renderer::take_rays` before any pass records and holds it until `release_rays`; a
  load's warm-up makes mesh trees ahead (`Renderer::warm_ray_tree`: copied on the GPU if a kept scene holds it, hardware rays only) when its
  volume traces (SSR's *Mixed*, the surface cache), a worn material traces its refraction or an emitter collides with `Static`, or for a piece joining while the World's rays (shaded or a particle's) run. A mesh stays in the tree as long as its `GpuMesh`, at its revision. A tree past the
  device's limits is refused whole, said once. A shader imports `rt::trace` and binds the tree
  at `rays::GROUP`; `trace_any` is a shadow ray, which passes what casts none (`top::CASTS_NONE`) and alone meets a `"ShadowsOnly"` stand-in (`top::UNSEEN`); a hit names the object's slot and its run's material record (`hit_record`).
  Only what an opaque material draws of a still, static object, shown or a stand-in, is in it (`rays::traced`,
  `rays::placed`); a new way to leave one out goes there (`rays::lit_records` reads it, and `rays::hit`, moving ones too), and a path changing a static
  object without re-deriving it touches the tree. A mesh's `ray_mesh` (`scene/ray_meshes.rs`) is hit
  in its place, with no `GpuMesh` and a colour for a record; a plant that names none gets a shape made on a worker (`scene/ray_meshes/plants/`). With ray queries `rt::trace` asks the GPU's
  structures (`crates/rays/src/hardware/`, `rt::query`), which hold only the faces the materials draw, one a mesh for each way it is worn (`hardware/worn.rs`), so one culled query answers; else, or after a failure, it walks. A release build runs those queries without wgpu's check (`hardware::load_on`, which loads every shader that asks one), so `rt/query.wgsl` alone calls them (`make rules`, `ray-query`) and keeps wgpu's rules. A pipeline
  over it is a `RayPipeline`, picked by the path the tree came with (`rays::Taken`). **Rigid moving
  objects get a second top** (`moving.rs`), gathered on the tracing camera's mask; after a whole upload all is
  written in place, a buffer out of room grown by a GPU copy (`gpu/place.rs`). A mesh keeps its place there (`gpu/arena.rs`) and its tree leaves the CPU once written: what needs it again builds it from the mesh (`rays::ahead::source_tree`). `walk.rs` there is the shader's CPU twin. A bake's: `rays::bake`.

## Shaders
- **Shared WGSL is a naga_oil composable module, never a copy.** WGSL has no
  `#include`. Every shader composes through `shadergen::compose`, the one GPU-free
  composition path, which registers `common.wgsl` as `"common"`; a shader pulls
  it in with `#import "common"`. When two shaders need the same struct or function,
  move it into a module rather than pasting it.
  The fullscreen triangle is one: `#import fullscreen`, and `make rules` flags a copy.
- **Derivatives only in uniform control flow**: `dpdx`, `dpdy`, `fwidth` and an
  implicit-LOD `textureSample` sit before any branch on a per-pixel value, as
  `fold_decals` and `ui.wgsl`'s `shade` do. Inside one, a quad neighbour outside the
  branch leaves them undefined (on Metal they change frame to frame).
  No gate holds it: naga's validator skips the fragment stage's uniformity check, and
  a text match can't tell a per-pixel branch from a uniform one.
- **The forward fragment stage binds 16 of its 32 samplers** (16 free), all 25 of its
  sampled textures and 8 of its 16 storage buffers, counted from the layouts by `setup::limits`'
  test against the floors the device asks for. A new engine-owned texture in group 0 reads through
  the shared `s_linear_clamp` (`gpu::linear_clamp`); a floor is raised only as far as every Vulkan
  adapter kept reports. Opaque, SSIL and the surface cache take the translucents' slots. **What the opaque pass writes for SSIL alone goes in its `_ssil` entries** (`SsilPipelines`, drawn with only while a camera runs SSIL), never behind a flag in the plain ones, where the value stays live to the end of every pixel; a new opaque entry gets its twin there and in `stand_in.wgsl`. A dissolving surface's `fs_dust` binds two more storage buffers and writes particles (`passes::particles::gpu::dust`): a fragment entry that writes a buffer forces the early depth test, or it writes behind walls too.
- Shaders are read from disk at runtime (`ShaderRegistry`): an edit needs no Rust rebuild.
- **A mip level that varies from pixel to pixel is read through a sampler**
  (`textureSampleLevel` at the texel's centre), and its size is the first level's halved:
  `textureLoad` and `textureDimensions` at such a level read the wrong level on lavapipe
  while NVIDIA and Metal read the right one. A level uniform across the draw may use either.
- wgpu, naga and naga_oil upgrade as a unit (`Cargo.toml`).
- **A mesh's vertex is packed at upload** (`gpu::mesh::pack`: positions, then surfaces) **and decoded in one place**, `forward/vertex.wgsl`'s `unpacked`: change a format in both. A pass that needs only where a vertex is binds `POSITIONS` (`GpuMesh::bind_positions`, `bare` in the shader), any other `VERTICES` (`bind`). Joints are rows of one storage buffer (`gpu/mesh/skins.rs`, read by `vertex_index` in `forward/skin.wgsl`), so a skinned and a static mesh share every pipeline; a group bound at `groups::DRAW` binds it, and is remade when it grows.

## Reuse `render::gpu` before building a layout or pipeline by hand
What takes only a device, a queue and its settings lives in **`rusty-gpu`** (`crates/gpu/`), named again here beside the solid path's own; its tests take a `rusty_gpu::test_gpu::device_or_skip`. The in-game UI is drawn by **`rusty-uidraw`** (`crates/uidraw/`), between the two: `ui/` here hands it the textures, targets and settings it reads, and holds the tests that need a whole renderer. So does `ibl/` for **`rusty-ibl`** (`crates/ibl/`), which keeps the reflection probes' cubes, the realtime probes' updates and the sky's: here are rendered the faces it asks for (`RealtimeProbes::next_step`). And `postfx/` for **`rusty-postfx`** (`crates/postfx/`), the post chain and every effect that reads only the frame (*Adding a post effect*). `layout_entries` has one uniform, texture, sampler, depth or storage entry.
- `render::gpu::groups`: the solid path's bind-group indices (`rusty_shadergen::groups`,
  by how often each changes, the per-draw group last). A solid-path pipeline layout is
  built through `Groups::layout`, and its `set_bind_group` names `groups::DRAW` and the
  rest, never a number (any other pass names its own `const`; `make rules`,
  `bind-group-index`); `groups`' tests hold the WGSL `@group`s to them.
- `render::gpu::DEPTH_FORMAT`: every view depth target and every pipeline drawing into
  one; shadow maps keep their own format in `passes::shadows`. A view's depth runs
  reversed (near 1, far 0): a pipeline compares by `gpu::depth::NEARER` or
  `NEARER_OR_EQUAL` and a pass clears by `gpu::depth::CLEAR`, a projection comes from
  `rusty_scene::camera::depth`, and a shader reads depth through `#import depth`
  (`is_sky`, `nearer`, `behind`, `before_near`, `on_far_plane`), never a 0 or 1 of its
  own. `make rules` (`depth-direction`) holds the Rust side; no check holds the WGSL,
  since a shader's `>= 1.0` or `max(` is mostly a colour or a weight, not depth.
- `render::gpu::commands::Commands`: the frame's stages (`draw::frame::passes`, state on
  `FrameCtx`) and a camera's (`CAMERA_PASSES`, into `CameraCtx::commands`) are rows declaring
  `[reads, writes, uploads]`: new per-frame work is a row, never a line in `render`; a list kept across frames is a `gpu::ops::KeptList` row (`docs/testing.md`, *A still scene's budget*). One
  check walks the frame rows with the camera rows spliced in where they run
  (`draw::graph::order`; a read before its writer is only last frame's), and debug builds
  panic on an undeclared counted write (a shared resource is a `rusty_gpu::frame::graph::FrameResource`, its objects in `draw::graph::tags`).
  A read-back maps through `after_send`; an upload after a read is a recorded copy or a `flush`.
- `render::gpu::kept::Kept`: a bind group or draw kept across frames, rebuilt only
  when a resource its key names was replaced (the Hi-Z cull's, SSR's targets).
- `render::gpu::fullscreen::Fullscreen`: any fullscreen-triangle pass (post-FX, SSAO,
  the UI blur, the shadow-atlas blit). A target a view draws into is made with `counted_target` (`PostFx::target` does) and held as the `TargetTexture` or `TargetView` it gives, or `Debug.Stats`' `video_memory` puts it in `other`.
- `render::passes::blended`: the globals uniform and the alpha and additive pipelines
  into the HDR target that test depth without writing it (particles, ribbons).
- `render::gpu::pipelines::LazyPipeline`: a pipeline a frame may not draw (an
  editor overlay, a blend mode, a pass only some scenes use) is built on its first
  draw, not with the renderer: on lavapipe each pipeline is an LLVM compile, and every
  GPU test builds its own renderer. A lazy pipeline must be listed in
  `Renderer::lazy_pipelines` (`render::setup::warm`), so `warm_pipelines` builds it
  when a windowed renderer starts: a game never compiles one mid-frame.

## Adding a post effect
A post effect is a module in every layer: it adds its own files and **one
row per registry** (each folder's `mod` list counts as one), and edits no shared
struct, shader body or list position. The chain and the simple effects are **`rusty-postfx`**'s
(`crates/postfx/src/effects/`, which knows no renderer); one that needs the renderer itself (its
rays, its solids) stays in `render/postfx/effects/` and puts its row in `CORE_EFFECTS`, which joins
the same list (`postfx::effects::all`). Group a family (`grading/`, `lens/`) the same way
in every layer. The vignette, the smallest real effect, is the worked example: grep
`vignette` for every file and row.
- **Settings** — `components/rendering/post_processing/<effect>.rs` (serde, `Default`, the
  clamp constants) and one field on `PostProcessingComponent`, plus its line in that
  struct's `Default` (the compiler asks for it: the volume applies by default, so the impl
  is written out). A camera effect keeps its knobs on `CameraComponent`, named `<effect>_…`.
- **Ops** — `edit/authoring/rendering/post_processing/<effect>.rs`: its ops, its
  `Effect` (its field-table row through `effect!`, and its `Knob`s, which give the
  Inspector's sliders, `Graphics.Get/Set<api>` pairs and the `Graphics.<effect>.<knob>`
  tween paths) and its row in `EFFECTS`.
- **API** — `api/graphics/effects/<effect>.rs`, a `register` (knobs through
  `knobs::register`), and its row in `REGISTRARS`.
- **Inspector** — `editor/inspector/components/camera/post_processing/<effect>.rs`, a
  `Section` with its display `order` and `group`, and its row in `SECTIONS`
  (`CAMERA_SECTIONS` for a camera effect).
- **Render** — `crates/postfx/src/effects/<effect>.rs` (or a folder) and its row in `POST_EFFECTS` (or the core's folder and `CORE_EFFECTS`, above):
  composite functions (`Phase::Hdr` before the grade, `Phase::Display` after it), grade functions (the LUT bake) and/or passes (`Pass::Scene` before
  the composite, `Pass::Ldr` after it; TAA has one of each), **each placed by the order it declares**. Its WGSL is a module at
  `engine/shaders/postfx/effects/<effect>.wgsl` with `#define_import_path postfx::effects::<effect>`: a function takes the colour, the `Frag`
  (composite only), one `texture_2d<f32>` per composite texture and one `vec4` per slot it declares, reads the chain's bindings from `postfx::frame`,
  and leaves the colour as it was when its slots say it is off. Its `pack` writes only its own slots. A scene pass takes the `PostFx` and a `PassCx`,
  plain values `Renderer::run_post_fx` fills (the velocity view, the clock, the history key): what it lacks is a field there, never a scene or a
  renderer. One that redraws the scene names its target in `redraws`, which later passes then read. A pass with pipelines of its own adds them to
  `effects::ChainPasses` (and lazy ones to its `lazy_pipelines`); one in the core with a pass in the chain puts them in `ChainPasses::above`
  (`Passes::new`). Its per-view targets are its own type in `PostFx::targets` (`effects::Slots`: `get_or` while it runs, `remove` when it doesn't; a
  resize drops every slot), never a `PostFx` field.
- **Touches** — each pass's `touches(reads, last, writes)`: its targets as `Effect("<effect>")`,
  `scene_color` as `postfx::reads::SCENE_COLOR`, a history in `last` and `writes`; a composite
  lists its passes' targets in `reads`. The order check walks the chain where `post_fx` runs,
  whose `CAMERA_PASSES` row is the chain's union (`Effects::access`), never hand-kept.
- **Size** — a pass after TAA's (a `Pass::Scene` ordered after 15, and every `Pass::Ldr`) sizes its targets by `PostFx::chain_size`, **never**
  `full_size` or `RenderView::scene_size()`, and refits when it changes: they differ only while TAA upscales (TAAU), when the chain after TAA runs at
  the output's size, so a scene-sized pass goes wrong only there. One reading velocity or depth (scene-size) from a chain-size image maps its pixel by
  the ratio (`motion_blur.wgsl`'s `velocity_at`); one before TAA (depth of field, SSR) sizes by `full_size`. `effects::chain_size_tests` fails on a
  scene size; a line that must read one says so (`chain-size: scene <why>`).
- **Composite textures** — a composite function that reads a texture of its effect's own (a target its pass drew, a texture it picked) declares it in
  its `textures` ([`CompositeTexture`](../../postfx/src/effects/textures.rs): a name and a `view` fn of the `PostFx`). The registry binds it in the
  composite's group 1 and passes it to the function (`effects::textures`), so no effect edits `postfx/frame.wgsl`, the io layout or `PostFx::run`. A
  `view` of `None` binds one shared black texel, so the function must draw nothing when it reads black (bloom's dirt, the lens flare), and an effect
  that is off skips the fetch on a slot's on flag, as bloom and the flare do (`p.w`), so per pixel it costs a uniform branch, not a texture read. It
  samples with the chain's own samplers (`s_color`, `s_skybox`).
- **Gate** — its `PostEffect::gate`: the player option, when it is player-facing.
  It asks through `EffectCx::runs(EFFECT.gate, on)`, no shared `match`; no preset gates one.
- **History** — its `PostEffect::history`: `History::Reads(runs)` when it keeps
  per-view state a later frame reads (TAA, SSIL, the fog), else `History::None("<why>")`.
- **Quality** — an effect with a cost knob carries an `EffectQuality` selector and its
  `Custom` values on its settings, and its row in `core::settings::quality::QualityValues`
  (three `Levels`); its render code picks with `quality.pick(&graphics.quality.<row>, custom)`.
- **Option** — a player-facing effect adds its `GraphicsOption` row, named as the effect.
- **Docs** — a `<!-- effect: <name> -->` section in `docs/api/Graphics.md` naming each
  tween path, its rows in the sorted function table, and its *Player options* row.
- **Tests** — beside the effect, over a device alone (`fixture::Stage`, `grade::gpu::chain`); one that needs a whole renderer goes in
  `render/postfx/effects/<effect>/`.
- **Completeness** — `render::postfx::completeness` fails when any layer lacks the
  effect's part, a composite texture it declares isn't bound and passed at its place in
  its own function's call, or a pass's `Touches` is malformed. Pixels of every other
  effect stay byte-identical: no other offset or struct moved. Three layers sit above
  this crate's live code: the authoring layer (the field tables, `EFFECTS`, the camera's
  knob tables), handed in as an `Authored`, and the `Graphics.*` registrars and the
  Inspector's sections. The gate's own cases (`tests/post_effect_cases/`) fill those two
  with the renderer's names and cannot see either missing: `tests/post_effect_layers.rs`
  hands the real ones in, and catches a missing registrar or Inspector section.

## Adding a debug view mode
A view mode is **one WGSL file and one row**, plus its docs row; no shared shader is edited
(`"Normals"` is the plain example, `"MipLevel"` one with a new input). The row goes in
`rusty_core::view_mode::VIEW_MODES` (sorted, a fresh `id`, `on_white` for a lighting mode),
the only list: the composer generates the dispatch from it (`shadergen::compose::view_modes`).
The file is `engine/shaders/forward/view_modes/<snake_name>.wgsl`, module
`forward::view_modes::<snake_name>`, `fn color(v: ViewInputs) -> vec3<f32>`, a data channel
through `data()`. A new input is a `ViewInputs` field (`forward/view_inputs.wgsl`) and its
value in `forward/view_mode.wgsl`'s `lit` and `unlit`. Docs: its row in `docs/api/Camera.md`'s
table. Tests: copy `gpu_tests.rs`'s on `gpu_fixture::wall`; `added_mode_tests.rs` adds one.

## GPU tests
- **The name says it renders**: in-crate tests are named `gpu_*`, integration tests
  live under `tests/gpu/`. nextest's `gpu` group selects them by name (a `gpu::`
  path only in the integration binary: this crate's `gpu` module is no GPU mark), and a test that
  builds a renderer without such a name panics in debug (`gpu::headless::gpu_rule`).
- A test reaches a GPU only through `render::test_gpu::headless_or_skip`
  (`make rules`, `test-gpu-entry`); with no adapter it skips. A test that keeps two
  renderers alive at once takes both budget slots together with
  `headless_pair_or_skip`: a second single one on a thread that holds the
  first panics, since under plain `cargo test` two such tests deadlock.
- **They run on lavapipe** in Linux CI and in cloud sessions (the SessionStart hook
  installs it). `RUSTY_REQUIRE_GPU=1` turns "no adapter" into a failure: set it
  to know they rendered. CI has no real GPU (`make test-gpu` on the operator's
  desktop is that check, `docs/testing.md`), so pair anything load-bearing with an adapter-free unit test of the predicate. Lavapipe has no
  `TIMESTAMP_QUERY`: GPU-timing code is measured only on a real GPU (`make bench`).
- **A tolerance holds on lavapipe and a real desktop GPU**, and says beside it
  what it was measured on; one added or moved runs on a desktop GPU before it merges
  (`make test-gpu ADAPTER=<gpu>`, `docs/testing.md`, *Which adapters a GPU tolerance
  holds on*).
- A new GPU test that runs CI out of memory lowers both caps to 1 (the nextest `gpu`
  group and `MAX_CONCURRENT_HEADLESS`) before the test is weakened.

## Pixels
- **Bless by name, and look.** Re-bless one capture or snapshot at a time, by its test name, and
  open its PNG. A container's Mesa may differ from CI's: say so in the pull request.
- **A pixel change is looked at, before and after** (`docs/testing.md` § *Looking at a change*):
  open both renders and say what they show in the pull request's `Looked at` line; no PNG goes to
  GitHub. A refactor that claims no pixel change proves it by comparison.
- No pixel goldens of the editor: fonts differ across adapters.
