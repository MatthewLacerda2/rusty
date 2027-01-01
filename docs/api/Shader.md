## `Shader`

Agent-composed **WGSL shader authoring** (#272): compose a *recipe* — a base pass
plus a list of curated **building blocks** — and **bake** a `.wgsl` module that
conforms to the engine's existing pass + bind-group contract. This is the shader
leg of the authoring layer; it works in *text*, not pixels (cf. `Texture`).

The bake **validates the assembled module by composing it through `naga_oil`** — the
**same loader path the engine uses** (`ShaderRegistry`, with `common.wgsl` and the
engine's other shader modules registered) — and **rejects a module that won't compile, writing no file**. So a bad
shader is caught at authoring time and never ships. On success the module is written
to the authored-shader workspace (`assets/shaders/<name>.wgsl` by default),
registered by name, with its runtime-param layout (`<name>.params.json`) and its
recipe (`<name>.recipe.json`) beside it. A **surface** module is then used by naming it on a material —
`Material.SetShader(id, "enemy_toon")` or a recipe's `shader` key (see `Material.md`);
re-baking it in a running session rebuilds it on the next frame. An edit made to a
`.wgsl` module (or its `.params.json`) **outside** the engine, in a text editor, is
picked up only by the **editor**, whose file watch notes it (#1327); a headless or
MCP-embedded session, or the standalone player, sees it only once it is baked again
with `Shader.Bake`. A **ui** module is
used by naming it on a UI graphic — `UI.SetShader(id, "hud_glitch")` (see
[*The `ui` pass*](#the-ui-pass)).

**A baked module follows the engine** (#1638), as Unity recompiles a shader when
its includes change. Its first line is a fingerprint of what it was composed from
(the assembled module, its params and the engine shader modules it can import).
When the renderer loads it (a surface, ui or post-FX module, or the editor's shader
preview), or boot seeds the default scene's `default_rim`, and the engine's shaders
have changed since the bake, it is **re-baked from its `<name>.recipe.json`** in
place, with one console line naming it: re-baking by hand after an engine update is
never needed. A shipped player never writes into its install: it re-composes a
stale module from its recipe in memory and leaves the files as shipped.

- **An edited recipe** takes effect at the module's next load (a restart, or the
  next write to the module), not live; `Shader.Bake` applies one at once.
- **No recipe, no re-bake.** A `.wgsl` with no recipe beside it (hand-written, or
  baked by `Shader.Bake` before #1638) is left alone; if it no longer composes, the
  renderer logs that once and draws the standard shader.
- **A deleted module stays deleted**, even with its recipe left beside it.
- **A hand edit to a baked module** lasts until its recipe or the engine changes,
  when the re-bake replaces it; delete the recipe to keep it for good. That includes
  the seeded `default_rim`, whose recipe was seeded with it: a hand edit to it is
  replaced at the first engine update.
- **A re-bake that fails** (its recipe names a block since removed, say) is logged
  once, and the module is loaded as it is.

This is authoring shaders that **fit the engine**, not a general-purpose shader
compiler: a recipe composes blocks from the curated library, and the output targets the
existing contract (no new passes, bindings, or render features). Where no block draws the
look, a surface recipe's [`custom` block](#your-own-wgsl-the-custom-block) runs a function
you write, inside the same contract.

| Function | Signature | Returns |
|---|---|---|
| `Shader.Bake` | `(recipe [, out_dir])` | the written `<out_dir>/<name>.wgsl` path |
| `Shader.Validate` | `(recipe)` | array of the composed module's entry-point names (dry-run; **writes nothing**) |
| `Shader.ToJson` | `(recipe)` | the recipe's canonical JSON string |
| `Shader.Blocks` | `(pass)` | the curated blocks for `pass` (`"surface"` \| `"postfx"` \| `"ui"`): `{ {id, desc, params = { {name, default, arity, runtime, choices?} }, textures = {slot…}, stage }, … }` — `stage` is `"color"`, `"uv"` or `"vertex"`; a **choice** param (`phosphor_mask`'s `kind`) lists the names it takes in `choices`, its `default` the first choice's name (a string, not a number or array). `custom` lists no params: they are the recipe's |

`recipe` is a table **or** its serialized JSON string (from `Shader.ToJson`, or a
saved `.json`) — both forms decode alike, with the same errors. Its enum value `pass` is read in any case; a stored file holds the canonical spelling. `out_dir` defaults to `assets/shaders`. Use `Shader.Validate` to
compose-check a recipe before committing to a bake, and `Shader.Blocks` to discover
the catalog rather than guess block ids or params.

`Shader.Blocks` reads the same catalog the bake checks params against, so it is
always current (#411). Each block has its `id`, a one-line `desc`, and its `params`
in the order the block declares them: `name`, `default` (a number, or for a vector
param an array of `arity` numbers — the broadcast default, ready to paste), `arity`
(1 scalar, 2–4 vector) and `runtime` (whether the param can be changed per material
without a re-bake, #399). `textures` lists the extra texture slots the block
samples (`{"mask"}` for `dissolve`, empty for most) — the `shader_textures` keys a
material using it should name (#400).

```lua
for _, b in ipairs(Shader.Blocks("postfx")) do
  print(b.id, b.desc)
  for _, p in ipairs(b.params) do print("  ", p.name, p.arity, p.default) end
end
```

### The recipe shape

```lua
{
  pass = "postfx",          -- "surface" | "postfx" | "ui" (the contract the output honours)
  name = "warm_grade",      -- baked file becomes <name>.wgsl, registered by this name
  blocks = {                -- applied in order; each transforms the running color
    { id = "tint", params = { color = {1.0, 0.85, 0.6} } },
    { id = "sharpen", params = { amount = 0.4 } },
    { id = "scanline" },    -- params optional; each block has sane defaults
  },
}
```

Each block has an `id` from the pass's catalog and an optional `params` map (a param
is a scalar like `0.6`, a small float array like `{1,0.5,0.25}` for a color, or, for a
**choice** param, one of its names as a string like `kind = "slot"`).
Unsupplied params fall back to the block's defaults. A `custom` block also has `code`, the
WGSL it runs; on any other block `code` is an error.

**Params are checked, not guessed.** A param the block doesn't declare (`strenght`),
an array where a number is expected, a color with the wrong number of components,
or a choice param given anything but one of its names (`kind = "stripes"`, or a
number; the error lists the choices) is an **error** naming the block, its position (`blocks[i]`), the bad key and the
params the block declares. The one convenience: a single number for a vector param
broadcasts to every lane (`color = 0.5` is mid-gray). Unknown keys on the recipe or a
block entry (`param` for `params`) are errors too.

**A block may appear more than once.** Each entry is its own instance with its own
params — two tints at different points in the chain, two `fresnel_rim`s in different
colors, or a second fog band all compose. (In the assembled WGSL each instance's
params are constants named `<id>_<index>_<param>`, `index` being its position in
`blocks`, passed into the block's helper function, which is emitted once.) The assembler templates the
blocks into a complete module **deterministically** — the same recipe always
assembles byte-identical WGSL.

### Pass kinds & the contract

- **`surface`** — varies the *look* of the forward/surface pass. The full PBR
  lighting is kept **verbatim** (so the variant binds against the forward pipeline
  unchanged — the same vertex (`PackedVertex`, which `unpacked` turns into the
  `VertexInput` the stage reads: `forward/vertex.wgsl`), the `LightingUniforms`, the per-draw group's `draw`
  and material record, the material group's maps, and `vs_main`/`fs_main` entry points); each colour block restyles
  the shaded color before the final write. The vertex stage is the standard one
  too, unless a **vertex-stage** block (`impostor`, `plant_sway`, `vertex_waves`, below) moves the vertices.
  The bind groups: global 0, the material 1, the pass's scene inputs (shadows, AO,
  the opaque copy) 2, the per-draw group 3 (last, as it changes every draw). The
  per-draw group is the instanced layout (#470): the small per-draw `draw` uniform (its
  transform, joint base and record index), the draw's material record read through
  `material()` (#1616: tint, PBR scalars, map flags, cutout, the transparent-surface
  and mapping terms), and a per-instance `instances` array (world matrix, probe SH).
  The shadow casters bind the same `draw` and record, so `material()` reads in the
  shadow stage too. A variant baked with a recipe beside it is re-baked
  automatically when the engine's shaders change (above), so the notes below
  about variants baked before a change apply only to recipe-less modules (baked
  before #1638): bake them once more with `Shader.Bake`. One baked before #1616
  imports the old per-draw `entity` uniform, which no longer exists, so the
  renderer refuses it: it logs that once and draws the material with the standard
  shader until the variant is re-baked.
  Surface decals (#638) are folded into `fs_main`'s material inputs before the
  lighting, so a variant carries them like the standard shader. A surface variant
  baked before #638 carries the old `fs_main` and **shows no decals** until it is
  re-baked (it still draws correctly otherwise). A surface variant baked before
  #1526 lacks the `fs_velocity_ssr` entry point (what a view running SSR draws with),
  so the renderer refuses it: it logs that once and draws the material with the
  standard shader until the variant is re-baked. So is one baked before #1523, which
  lacks `fs_depth_postpass` (a translucent's depth postpass) and returns through the
  old fog line rather than `transparent::composite`: a variant inherits the
  transparent-surface knobs (`Material.SetBlendMode`, refraction, absorption,
  translucency, …) from the standard shader only once re-baked. One baked before
  #1845 lacks `fs_transparent` (a translucent's draw in a view running TAA, which
  writes TAA's reactive mask) and is refused the same way until re-baked. So is one
  lacking `fs_main_ssil`, `fs_velocity_ssil` or `fs_velocity_ssr_ssil`, what a camera
  running SSIL draws opaque surfaces with.
  Each surface block also says how it changes the environment reflection that SSR
  replaces (#1526): a block adding light (a rim, a glow) keeps it, one scaling the
  colour (a tint, a `mix` toward a colour such as `hit_flash`) scales it alike, and one
  that isn't a per-channel scale (`toon_ramp`, `hologram`, `desaturate` above 0), or
  whose effect the engine cannot know (`custom`), gives its pixels no SSR.
- **`postfx`** — a self-contained **fullscreen-triangle** fragment program over the
  **tonemapped** scene color (`vs_fullscreen` + `fs_main`), the most self-contained
  pass; each block grades the sampled color, and sampling blocks may also tap
  the input at offsets. A baked postfx module runs
  in a game once a volume lists it: `Graphics.SetCustomEffects({"crt"})` (see
  `Graphics.md`, *Custom effects*). The renderer loads it from the default output
  dir, so bake it there (no `out_dir`).

- **`ui`** (#427) — restyles **one UI graphic** (an `Image`, a `Shape` or a `Text`). The module
  is the engine's UI shader (`ui.wgsl`) kept verbatim — both entry-point pairs,
  `vs_main`/`fs_main` (screen canvases) and `vs_world`/`fs_world` (world canvases),
  with their sRGB handling, SDF text, fog, RectMask clip and Mask coverage — except
  `graphic()`, the function both fragment entry points take a graphic's colour from,
  which folds the blocks over it (clips and masks apply after it). It adds one
  binding: group 3, the per-graphic uniform (rect, clock, runtime params). See [*The `ui` pass*](#the-ui-pass).

### Shader inputs

What a block's helper can read (#398), a `custom` block's code included. Surface blocks get
the forward contract:

- `in` — the interpolated `VertexOutput`: `world_position`, `world_normal`,
  `tex_coords`.
- `camera` — the `CameraUniforms`: `view_proj`, `camera_pos`, `fog`, and
  **`camera.time`**, the sim's game time in seconds (the same clock as Lua's
  `Time.time`). It is scaled by `Time.SetTimeScale`, freezes while the game is paused,
  and is **0 in edit mode, in `Debug.Preview` and in a probe bake's capture**, so
  previews stay pixel-comparable, a replay renders the same frames and a bake is
  reproducible. Pulses, scrolling, flicker: drive them off this.
- **`toward_eye(in)`** — the unit vector from the surface to the camera; in a light bake, which
  has no camera, the surface's own normal. A view-dependent look reads this, never
  `camera.camera_pos`, or it bakes as seen from the world's origin.
  `dot(normalize(in.world_normal), toward_eye(in))` can round to just above 1: `saturate` it
  before a `pow` of what it leaves, which is undefined below 0.
- `material()` — the draw's material record (#1616): `color_tint`, `metallic`,
  `roughness`, `emissive`, `alpha_cutoff`, the `use_*` map flags and the surface
  and mapping terms, as `MaterialData` in `forward/bindings.wgsl` lists them;
  `draw` — the per-draw uniform (`model_matrix`, `bone_base`); the material maps (`t_diffuse`,
  `t_emissive`, …), each with its own sampler (`s_diffuse`, `s_emissive`, …) that
  carries the texture's wrap and filter import settings
  ([`Assets.SetTextureImportSettings`](Assets.md#texture-import-settings)).
- **`t_mask`** — the material's extra *mask* texture (#400), sampled with
  `s_mask`: whatever texture the material names under `shader_textures.mask`,
  **white** when it names none or the file is missing. Only blocks that list
  `mask` in their `textures` read it, and a module declares it only when one of
  its blocks does. A `custom` block asks for it by naming `t_mask` or `s_mask`.
- **`scene_behind(offset)`** — in a `custom` block only: the opaque scene's colour behind
  this pixel, `offset` away in screen uv (see
  [*Your own WGSL*](#your-own-wgsl-the-custom-block)).

Postfx blocks see the sampled color `c`, the fragment `uv` (moved by a uv-stage
block such as `barrel`, so a scanline curves with the glass), the fragment's pixel
position `in.pos.xy` (`phosphor_mask`), and **`game_time()`** —
the same game clock (it reads the post params' `camera_pos.w`, bound at binding 0).
**Sampling blocks** (#402) also read the module's input at other places:
`source_tap(uv)` samples it (clamped at the screen edge) and `source_texel()` is
one pixel's size in uv, for stepping by whole pixels. A sampling block reads the
module's **input** — what the chain handed this module — not the colour the blocks
before it in the same recipe produced; it adds the offset taps' *difference* from
the centre tap to the running colour. First in a recipe that is exactly the
classic effect; after a grade it layers the same fringe or detail on top. Put
sampling blocks first when that distinction matters.

### The block library (curated)

`pass` selects which catalog is valid; `op` is each block's `id`. Surface blocks fold
into the lit color; postfx blocks grade the sampled scene color.

- **Surface** (forward-pass fragment looks): `toon_ramp {steps}` (cel banding);
  `fresnel_rim {color*, power, strength*}` (view-dependent rim glow); `tint
  {color*}`; `emissive_boost {color*, strength*}` (glow masked by the emissive map);
  `uv_scroll_stripes {frequency, strength, speed}` (stripes scrolling along V at
  `speed` stripes per game second); `desaturate
  {amount*}`; `height_fog {color, top, bottom}` (world-height fog blend);
  `hit_flash {color*, amount*}` (blend toward a flash color; `amount` 0 = off, 1 =
  solid, default 0 — hit feedback driven from a script);
  `pulse_glow {color* = 1, speed = 1, strength* = 1}` (emissive that breathes
  between 0 and `strength`, `speed` pulses per game second — pickups, objectives);
  `hologram {color* = 1, line_freq = 20, flicker = 0.15}` (scanlines along world
  height, `line_freq` per unit, rolling with game time, plus a Fresnel rim and a
  stepped flicker, in `color` over a faint copy of the surface — set `color`, e.g.
  `{0.3, 0.8, 1}`; pair it with a Transparent material for see-through);
  `uv_scroll {speed = 0.25}` (a **uv-stage** block: offsets the UVs by `speed`
  — a 2-vector, uv per game second, in the mesh's UV space where v runs down the image, so +y scrolls the texture up the surface — *before* any map is sampled, so the base,
  normal, metallic/roughness and mask maps all move together: conveyors, flowing
  energy, water. Its place in the recipe doesn't matter; every color block sees the
  moved UVs).
  `vertex_waves {amplitude* = 0.03, wavelength = 2, speed = 0.5, direction = {1,
  0.3}, count = 3, steepness = 0}` (a **vertex-stage** block, #1524: gentle swells
  that move the surface itself, water left to the wind. A sum of `count` waves (1–8)
  in world XZ, each turned and shortened off the first so they don't line up:
  `wavelength` and `amplitude` are the first wave's, in metres, `speed` its metres
  per game second along `direction`. The surface moves along its normal, and its
  lighting normal is the moved surface's own (analytic). `steepness` 0 is round sine
  swells; toward 1 the crests pinch (Gerstner), the surface sliding toward them.
  World space, so neighbouring meshes join without seams. It needs vertices to move:
  a `Plane` with `subdivisions` ([`Scene.md`](Scene.md)), or a grid from Blender.
  See *Moving the vertices* below);
  `plant_sway {strength* = 0.03, speed = 0.3, direction = {1, 0.3}}` (a
  **vertex-stage** block: a tree, a bush or a reed swaying on one sine. A vertex leans
  `strength` metres to each side per metre it stands above its object's **origin**, so
  the root is still, the top moves most, and one strength suits a bush and a tree;
  `speed` is sways per game second, `direction` the world XZ line it sways along.
  Each object is out of step with the ones around it, from its position, in a pattern
  that repeats every 1024 m, so a floating-origin shift changes no pose. Nothing is
  authored in the mesh but its origin, at the root. See *Moving the vertices* below);
  `impostor {}` (a **vertex-stage** block with no params: the far picture
  [`Editor.BakeImpostor`](Editor.md#a-far-picture-of-an-object) makes. Of the mesh's eight
  cards it draws the one whose side is nearest to where the object is seen from, turned about
  the object's up axis to face the camera, or the light when it casts a shadow. The bake
  writes a shader named `impostor` holding this block alone. Put `plant_sway` after it in a
  shader of your own and the picture sways too).
  Sampling the material's **mask** texture (see *Extra textures* below):
  `dissolve {amount*, edge_width = 0.05, edge_color* = 1, tiling = 1}` (fragments
  whose mask is below `amount` are cut away, a band `edge_width` wide above it
  glows `edge_color`; `amount` 0 = whole, 1 = gone — dissolve-on-death);
  `detail_overlay {tiling = 4, strength* = 1, scroll = 0}` (the mask tiled
  `tiling` times as an overlay: 0.5 gray is neutral, darker darkens, lighter
  brightens; `scroll` is uv per game second, so a non-zero `scroll` is a moving
  energy pattern); `triplanar_detail {scale = 0.5, strength* = 1}` (the mask
  projected in **world space** from the three axes and blended by the normal, so
  it tiles evenly across level geometry with no UV stretching or seams; `scale`
  is tiles per world unit, 0.5 gray neutral like `detail_overlay`). Both
  multiply the **lit colour**, highlights and reflections included; to change a
  surface's albedo, roughness or normal before lighting, use the material's
  detail layer (`Material.SetDetailMap`, #1997).
  `custom {your own params}` runs a function you write: *Your own WGSL* below.
  Params marked `*` are **runtime**: see below.
  Every surface variant is also fogged by the **scene fog** (`Graphics.SetFog*`,
  #437), applied after the blocks; `height_fog` is a per-material *look* layered
  under it (a glowing floor mist on one material), not a substitute for scene fog.
- **Postfx** (fullscreen grades over the tonemapped color, `[0, 1]`): `tint
  {color}`; `grayscale`; `scanline {count, strength}`; `posterize {levels}`.
  Animated by game time: `damage_vignette {color = 1, intensity = 0.5, pulse_speed
  = 0}` (edges blend toward `color` — set it, e.g. `{0.8, 0, 0}` for damage red;
  `pulse_speed` is radians per game second, 0 holds it steady). Sampling:
  `sharpen {amount = 0.5}` (5-tap unsharp mask); `radial_blur {strength = 0.05,
  center = 0.5}` (8 taps toward `center` in uv — speed/impact streaks). A CRT
  look (#1679): `barrel {amount* = 0.08, corner_radius = 0.03}` (a **uv-stage**
  block, the glass's curve — Unity's Lens Distortion at a positive intensity: it
  moves where the frame is sampled, outward by `amount` toward the edges, *before*
  anything samples it, so every block reads the curved picture whatever its place
  in the recipe. What falls past the curved screen, and past its rounded corners
  (`corner_radius` in uv), draws **black**, after every colour block);
  `phosphor_mask {kind = "aperture", scale = 1, strength* = 0.3}` (the RGB
  phosphor pattern in **screen pixels** of the image the chain runs at: the scene target (output size × render scale) on the bilinear path, where the chain runs before the upscale, so at any scale but 1 the stripes beat against the output pixels or wash out; on a camera upscaling through TAA the chain after TAA runs at the output's size, so the stripes are whole output pixels at any scale:
  `kind` names it — `"aperture"` vertical R/G/B stripes, `"shadow"` the stripes
  staggered a pixel per row, `"slot"` stripes broken into staggered slots; `scale`
  is pixels per stripe; the lit stripe is brightened so each channel's mean
  display value stays where it was — short of clipping: where the picture is
  bright the lit stripe saturates at 1 and the area dims, so lower `strength`
  for a bright game. The chain runs before FXAA, which softens 1-pixel stripes;
  a `scale` of 2 or more keeps them crisp). Pair them with `scanline` for the tube. The volume's grain and chromatic aberration are applied before the authored chain, so `barrel` warps them too (grain magnifies toward the edges). Params
  marked `*` are **runtime**, driven per frame on the volume with
  `Graphics.SetPostParam` (see below): `scanline.strength*`,
  `damage_vignette.color*` and `.intensity*`, `sharpen.amount*`,
  `radial_blur.strength*`, `barrel.amount*`, `phosphor_mask.strength*`; the rest
  are baked. Exposure, saturation and contrast
  are **not** blocks: the volume already grades them in HDR (`Graphics.SetExposure`,
  `SetSaturation`, `SetContrast`), so a recipe naming them is refused as an unknown
  block (#397). Nor are `vignette`, `film_grain` and `chromatic_aberration`: they
  are the volume's **lens effects** now (`Graphics.SetVignette*`,
  `SetFilmGrain*`, `SetChromaticAberration*`; `Graphics.md`, #1439).

### Your own WGSL: the `custom` block

Unity Shader Graph's *Custom Function* node, in its String mode. The recipe holds the code, so
a re-bake needs nothing else. `surface` only; `postfx` and `ui` have no such block.

```lua no-run
Shader.Bake({ pass = "surface", name = "heat_haze", blocks = { { id = "custom",
  params = { tint = { 1.0, 0.9, 0.8 }, bend = 0.02 },
  code = [[
fn wave(p: vec2<f32>) -> vec2<f32> {
    return sin(p.yx * 40.0 + camera.time * 6.0);
}

fn custom(c: vec4<f32>, in: VertexOutput, tint: vec3<f32>, bend: f32) -> vec4<f32> {
    return vec4<f32>(scene_behind(wave(in.tex_coords) * bend) * tint, 1.0);
}
]] } } })
Material.DefineAsset("haze", { shader = "heat_haze", render_mode = "Transparent" })
Material.SetAssetShaderParam("haze", "custom.bend", 0.05)
```

- **The function** is `fn custom(c: vec4<f32>, in: VertexOutput, <params>) -> vec4<f32>`. `c.rgb`
  is the lit colour so far, not multiplied by its opacity, and `c.a` that opacity (with
  `preserve_specular`, what the reflection adds to it included). What it returns takes their
  place: a `Transparent` surface blends the returned colour over what is behind by the returned
  alpha, held to 0 to 1 (`"Additive"` adds the colour times the alpha, `"Multiply"` ignores the
  alpha), and an opaque or cutout one ignores the alpha. Fog comes after it. It sits in the
  chain where the recipe puts it, before or after any other block.
- **Helpers**, structs, constants and `var<private>`s of its own go beside it, under any name but
  `scene_behind`. Two `custom` blocks in one recipe share no name.
- **Params** are the recipe's: each name maps to its default, a number (`f32`) or an array of 2 to 4
  (`vec2<f32>` to `vec4<f32>`). The function takes each one by its name, in any order. All are
  runtime (below), as `custom.<name>`, or `custom.<index>.<name>` when the recipe has more than
  one `custom`.
- **It reads** what *Shader inputs* lists for a surface block, and `mapping::` helpers such as
  `mapping::lookup(t_mask, s_mask, uv)`, the material maps' sampling. Lights, shadows and the
  engine's other textures are refused by name. It writes only the colour: `discard` cuts the
  pixel from the picture and not from the shadow or the depth (use `dissolve`).
- **`scene_behind(offset: vec2<f32>) -> vec3<f32>`** is the colour of the opaque scene at this
  pixel plus `offset`, in screen uv (1 is the whole screen, +y down), held at the screen's
  edge. It is the opaque copy a refracting material reads ([`Material`](Material.md#transparent-surfaces)),
  so other translucents are not in it, and a visible `Transparent` material whose shader
  calls it has the copy made. **It is black on an opaque or cutout material** (the bake cannot
  know which material will wear the shader, so this is no error), in a light bake, and to the grains a
  `dissolve` with `dust` sheds, which take the colour the function gives them over black. It takes one
  of the 16 runtime param slots.
- **An unlit surface runs it too** (the mesh of an entity with a `Light`), and no other block:
  `c.rgb` is then the base colour.
- **In a light bake** it runs as the other blocks do, seen head-on at time 0: once over the
  surface's glow and once over its glow and albedo, and the surface casts the colour returned. The
  opacity returned scales it only where `preserve_specular` is on; off, the whole colour is cast,
  however faint the surface draws.
- **Refused at the bake**, writing no file, each naming the block and the line of *your* code:
  WGSL that does not compile, no `custom` of that shape, bindings, entry points or `override`s of
  its own, a `#` directive, and any character that is not ASCII outside a comment. So is code past what compilers take
  safely: 64 KiB of it, brackets nested 48 deep, 512 tokens with no `;`, `,` or brace between
  them, 256 declarations, 64 `else if`s, or 8192 bytes of variables in a function.
- **An endless loop is not caught.** The GPU runs it until the driver resets, which can take the
  game or the desktop down: give every loop a fixed count.

### The `ui` pass

Bake with `pass = "ui"`, then `UI.SetShader(id, name)` (see `UI.md`); the model —
batching, the clock, fallback — is in [`docs/ui.md`](../ui.md#custom-shaders). Every
ui block's helper is
`fn ui_<id>(c: vec4<f32>, in: VertexOut, f: UiFrag, <params…>) -> vec4<f32>`, where:

- `c` — the graphic's colour so far, **premultiplied, display space** (what the UI
  pass blends): the texture × tint (or gradient), a Shape's SDF, or the SDF text with its outline and glow, with
  CanvasGroup alpha folded in. Colour beyond alpha *adds* light over what is under
  the graphic (the hologram's glow).
- `f.uv` — **rect-local**, `(0, 0)` at the graphic's bottom-left to `(1, 1)` at its
  top-right, following its rotation; `f.size` — the rect in pixels (target pixels
  on a screen canvas, reference units on a world one); `f.pixel` — the fragment's
  position in target pixels; `f.time` — the **UI clock**: unscaled seconds
  (`Time.unscaledTime`), so a paused menu (time scale 0) keeps animating; 0 in edit
  mode.
- Sampling blocks re-shade the graphic at a rect-local offset (`ui_shift`): the
  tap's difference from the centre is added to the running colour, and a tap off
  the rect is transparent — so a slice that jumps sideways leaves a gap.

The blocks (`*` = runtime, settable per graphic with `UI.SetShaderParam`):

- `scanlines {spacing = 4, strength* = 0.35, speed = 0}` — horizontal lines
  `spacing` px apart fade the graphic; `speed` scrolls them (px per second).
- `rgb_split {offset* = 3, angle = 0}` — red and blue re-sampled `offset` px apart
  along `angle` degrees: a cyan/yellow fringe at the edges.
- `glitch_slices {bands = 8, amount* = 12, density = 0.35, rate = 12}` — the rect cut
  into `bands` horizontal bands; a `density` fraction of them jumps sideways up to
  `amount` px, re-rolled `rate` times a second. `amount` 0 is off — drive it on a hit.
- `noise_flicker {strength* = 0.35, rate = 24}` — the whole graphic dims by up to
  `strength`, re-rolled `rate` times a second.
- `hologram {hue = 190, strength* = 1, spacing = 3, speed = 30, flicker = 0.12}` —
  luminance recoloured to `hue` degrees (190 cyan, 0 red, 120 green, 240 blue),
  glowing additively, with scan bands scrolling up at `speed` px/s and a flicker.
- `dissolve {amount* = 0, scale = 12, edge = 0.08, edge_color = 1}` — value noise
  (`scale` cells across the rect's height) eats the graphic: `amount` 0 whole, 1
  gone; the burning edge, `edge` wide, glows `edge_color`.
- `wipe {progress* = 1, angle = 0, softness = 0.05}` — reveal sweeping toward
  `angle` degrees (0: left → right, 90: bottom → top): `progress` 0 hidden, 1 shown.
- `radial_wipe {progress* = 1, start = 90, clockwise = 1, softness = 0.01}` — a
  clock sweep around the rect's centre from `start` degrees (90: twelve o'clock),
  clockwise unless `clockwise` is 0.

```lua no-run
Shader.Bake({ pass = "ui", name = "holo_call",
              blocks = { { id = "hologram", params = { hue = 185 } }, { id = "scanlines" } } })
UI.SetShader(callScreen, "holo_call")
UI.SetShaderParam(callScreen, "hologram.strength", 0.6)
```

### Runtime params (surface, postfx)

A surface param marked **runtime** above is not baked as a constant: the shader
reads it at draw time, and `Material.SetShaderParam(id, "hit_flash.amount", 1)`
changes it for one entity (`Material.SetAssetShaderParam` for every entity sharing
the material) with no re-bake (see `Material.md`). Its recipe value is the default a
material starts from. A bake also writes `<name>.params.json` beside the module,
recording each runtime param's name and slot, so the engine resolves names without
reading WGSL. One shader holds at most 16 runtime params; more is a bake error (15 with
a `custom` block that calls `scene_behind`).
A **postfx** shader's runtime params live on the post-processing volume instead
(#671): `Graphics.SetPostParam("damage_vignette.intensity", 0.7)` sets it for every
effect the active volume runs that has it (see `Graphics.md`); the module reads them
from its own group-1 uniform. A **ui** shader's
runtime params work the same way, per graphic: `UI.SetShaderParam(id,
"dissolve.amount", 0.5)` (see `UI.md`).

### Extra textures (surface)

Some surface effects need a *pattern* — a noise to dissolve along, a grime map
to overlay. A material names one per **slot** in `shader_textures` (see
`Material.md`); v1 has one slot, `mask`. Blocks that read it list it in
`Shader.Blocks`' `textures`. A material with no mask samples white, so
`dissolve` stays whole and `detail_overlay` brightens. Slot names are strict: an
unknown slot is an error naming it.

The natural producer is `Texture.Bake` (see `Texture.md`): bake a tiling noise and
point the mask at the PNG it wrote — or name an `rt:<name>` render texture. Bake
it with slot `data`: a mask holds values, not colour, so the renderer samples its
bytes raw (a mid-grey 128 reads ≈ 0.5), like every data map (#647). A render
texture reads as the linear values its camera shaded.

```lua no-run
Shader.Bake({ pass = "surface", name = "enemy_die",
              blocks = { { id = "dissolve", params = { edge_color = {1, 0.4, 0.1} } } } })
Material.SetShader(enemy, "enemy_die")
Material.SetShaderTexture(enemy, "mask", "assets/textures/noise.png")
-- each frame while dying:
Material.SetShaderParam(enemy, "dissolve.amount", t)   -- 0 → 1
```

The cut reaches every pass that draws the mesh (#648): a dissolved fragment casts
no **shadow** and leaves no ambient occlusion, reading the same `amount` and mask
as the colour pass. At `amount = 1` the entity is invisible, shadow and all — no
need to hide it to finish the effect. A `Particles` emitter with the `Dissolve` shape
turns what is cut into particles (`Particles.md`). Behind a UV-stage block (`uv_scroll`) the
cut samples the moved UVs in every pass.

Behind `uv_scroll` alone, a Cutout material's alpha-tested shadow and depth clip
at the moved UVs too (#1499). Only a shader with a cutting, UV-stage or
vertex-stage block pays for depth pipelines of its own; every other shader keeps
the shared ones.

### Moving the vertices

A **vertex-stage** block (`impostor`, `plant_sway`, `vertex_waves`) moves each vertex's world
position, normal and tangent in every stage that draws the mesh: the colour pass,
the depth prepass (so SSAO and the depth the colour pass tests agree), the shadow
casters (the shadow follows the swell or the tree) and the motion vectors, which move it again
at last frame's game time, so moving water or leaves write their own motion instead
of smearing. It runs on game time, so it is still in edit mode and while paused.

```lua no-run
local pool = Scene.CreateEntity("PoolWater", "Plane")
Scene.RemoveComponent(pool, "Collider")   -- water is seen, never stood on
Component.Set(pool, "Mesh", { subdivisions = 64 })
Shader.Bake({ pass = "surface", name = "pool_water",
              blocks = { { id = "vertex_waves", params = { wavelength = 3, count = 4 } },
                         { id = "uv_scroll", params = { speed = {0.02, 0.01} } } } })
Material.SetShader(pool, "pool_water")
Material.SetShaderParam(pool, "vertex_waves.amplitude", 0.05)   -- live, no re-bake
```

A **Static** moving surface still casts a moving shadow: a variant whose shadow follows
the clock (`plant_sway`, `vertex_waves`, a cut with `uv_scroll`) is drawn in the dynamic
shadow sweep every frame, never frozen into the cached static map. One that cuts or turns
without it (`dissolve`, `impostor`) is kept in the sun's cached cascades and drawn again when
its material changes; a lamp's shadows draw it every frame. What a bake captures stays as modelled:
the lightmap baker sees the flat mesh, and a reflection probe captures the surface
at the moment it was baked. It is drawing only: colliders, raycasts and scripts see the
mesh where it was modelled. Culling, a camera's and a light's, widens a `plant_sway`
object's bounds by what its strength may lean it (a skinned mesh keeps its posed
bounds), and the baked occlusion never hides one while its strength is not 0, so a level
of static trees is culled by its walls only where the wind is still; `vertex_waves` is culled by the mesh's bounds as modelled, so keep `amplitude`
small against the mesh's size (swells, not towers). A second scrolling normal-map layer
is not a block: blocks restyle the colour, move the UVs or move the vertex, and a
blended second normal sample is none of those.

A tree is its trunk and its leaves: give both materials the shader, with the same
params, and both meshes one origin at the root (two slots of one mesh, or a child at
the parent's position), and they sway as one. The test game `grove` is a wood of them.

```lua no-run
Shader.Bake({ pass = "surface", name = "plant",
              blocks = { { id = "plant_sway", params = { speed = 0.25 } } } })
Material.DefineAsset("bark", { base_color = {0.3, 0.2, 0.1}, shader = "plant" })
Material.DefineAsset("leaves", { base_color_map = leaves, render_mode = "Cutout", render_face = "Both",
                                 transmission = 0.5, shader = "plant" })
for _, asset in ipairs({ "bark", "leaves" }) do   -- the wind rises, live
  Material.SetAssetShaderParam(asset, "plant_sway.strength", 0.08)
end
```

Example — bake a stylized surface variant and load it by name:

```lua no-run
Shader.Bake({
  pass = "surface", name = "enemy_toon",
  blocks = {
    { id = "toon_ramp", params = { steps = 3.0 } },
    { id = "fresnel_rim", params = { color = {1.0, 0.2, 0.1}, power = 4.0 } },
  },
})  -- → "assets/shaders/enemy_toon.wgsl" (validated, ready to load)
Material.SetShader(enemy, "enemy_toon")  -- the enemy's material now renders with it
```

> **Faithfulness:** the read-site is the engine's `ShaderRegistry` — the same loader
> the shipped shaders use. The module is validated through that identical `naga_oil`
> compose path **at bake**, so a baked variant is, by construction, one the engine can
> load.
