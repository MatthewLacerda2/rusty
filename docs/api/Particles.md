## `Particles`

**MBay**, rusty's particle system. MBay is the system's name; its API is this
`Particles` namespace.

Drive an entity's particle emitter (`ParticleEmitterComponent`). `Emit`/`Burst`
spawn at the entity's world position (a child's included) through the emitter's
own seeded path, so scripted emission stays
deterministic in a headless replay. `Emit`/`Burst` return the number of particles
actually spawned (the `max_particles` cap may swallow some).

| Function | Signature | Returns |
|---|---|---|
| `Particles.Emit` | `(id, count)` | spawned count |
| `Particles.Burst` | `(id)` | spawned count (fires the configured `burst_count`) |
| `Particles.SetActive` | `(id, active)` | — |
| `Particles.SetRate` | `(id, rate)` | — (continuous particles/sec, clamped ≥ 0) |
| `Particles.IsActive` | `(id)` | `bool` |
| `Particles.GetCount` | `(id)` | live particle count |
| `Particles.Clear` | `(id)` | — (despawns all live particles) |
| `Particles.SetShape` | `(id, kind, opts?)` | `bool` (false for an unknown kind; radii and a box's size clamped ≥ 0, a cone's angle to `[0, 90]`) |
| `Particles.SetDirection` | `(id, x, y, z)` | — (the shape's axis / launch direction, in the emitter's space) |
| `Particles.SetLifetime` | `(id, min, max?)` | — (seconds, clamped ≥ 0) |
| `Particles.SetSpeed` | `(id, min, max?)` | — (a range with a NaN or infinite end is ignored, as for every range here) |
| `Particles.SetSize` | `(id, min, max?)` | — (start size, clamped ≥ 0) |
| `Particles.SetColor` | `(id, r, g, b, a?)` | — (start tint; `a` defaults to 1; a NaN or infinite channel leaves the tint as it was) |
| `Particles.SetSubEmitter` | `(id, trigger, target?)` | `bool` (false for an unknown trigger) |
| `Particles.SetRenderMode` | `(id, mode)` | `bool` (false for an unknown mode) |
| `Particles.GetRenderMode` | `(id)` | mode name, or `nil` without an emitter |
| `Particles.SetStretch` | `(id, length_scale, speed_scale?)` | — (each clamped ≥ 0) |
| `Particles.SetMesh` | `(id, mesh?, material?)` | — (`nil` clears) |
| `Particles.SetTexture` | `(id, path?)` | — (a project-relative image; `nil` or `""` goes back to the default soft disc) |
| `Particles.GetTexture` | `(id)` | the sprite's image path, or `nil` (the default sprite, or no emitter) |
| `Particles.SetFlipbook` | `(id, columns, rows, opts?)` | — |
| `Particles.SetNoise` | `(id, strength, opts?)` | — (curl noise; `opts`: `frequency` ≥ 0, `scroll_speed`, `octaves` 1 to 3; *Forces*) |
| `Particles.SetForce` | `(id, x, y, z)` | — (a constant acceleration; *Forces*) |
| `Particles.SetVortex` | `(id, strength, opts?)` | — (`opts`: `pull`, and the axis as `x`, `y`, `z`; *Forces*) |
| `Particles.SetAttract` | `(id, strength, opts?)` | — (`opts`: the point as `x`, `y`, `z`, and `radius` ≥ 0; *Forces*) |
| `Particles.SetCollisionSource` | `(id, source)` | — (`"Depth"` or `"Static"`, any case; an unknown name is an error): what a `Gpu` emitter's *Collision* meets |
| `Particles.SetTrails` | `(id, ratio, opts?)` | — (`ratio` clamped to `[0, 1]`, 0 = off; `opts`: `time` ≥ 0, `min_vertex_distance` ≥ 0; *Trails*) |
| `Particles.SetLights` | `(id, enabled, opts?)` | — (`opts`: `ratio`, `max_lights`, `intensity`, `range`; *Lights*) |
| `Particles.SetDepthCollision` | `(id, thickness)` | — (units, clamped ≥ 0; a `Gpu` emitter's *Collision*) |
| `Particles.SetSoft` | `(id, distance)` | — (world units, clamped ≥ 0; 0 = off) |
| `Particles.SetLit` | `(id, lit)` | — |
| `Particles.SetReactive` | `(id, name)` | — (`"Auto"`, `"Off"` or `"Full"`, any case; an unknown name is an error): the sprites' reactivity under TAA (`Graphics.md` → *TAA*, #1845); `Auto`, the default, from their alpha (Alpha) or what they add (Additive). Mesh particles take their material's |
| `Particles.GetReactive` | `(id)` | reactivity name, or `nil` without an emitter |
| `Particles.SetSimulationSpace` | `(id, space)` | — (`"World"` or `"Local"`, any case; an unknown name is an error); a change forgets a `Gpu` emitter's live particles (*Simulation*) |
| `Particles.GetSimulationSpace` | `(id)` | space name, or `nil` without an emitter |
| `Particles.SetSimulation` | `(id, target)` | — (`"Cpu"` or `"Gpu"`, any case; an unknown name is an error): where the live particles are simulated (*Simulation*); a change forgets the live particles |
| `Particles.GetSimulation` | `(id)` | target name, or `nil` without an emitter |
| `Particles.GetParticles` | `(id)` | an array of particle tables, oldest first (*Custom logic*); empty without an emitter, and always empty on a `Gpu` emitter |
| `Particles.SetParticles` | `(id, list)` | the number of particles now live (0 without an emitter); on a `Gpu` emitter it changes nothing and warns once; an entry that is not a table, or a field of the wrong type, is an error that changes nothing |
| `Particles.ForEach` | `(id, fn)` | the number of particles now live (`fn` not a function is an error): `fn(p)` runs once per live particle, oldest first, on **one reused table** whose edits are written back; returning `false` kills the particle. On a `Gpu` emitter `fn` never runs, and nothing is written or warned |
| `Particles.GetArrays` | `(id, fields)` | a table holding one array of numbers per name in `fields` (`{ "x", "vy" }`), index-aligned with the live particles, oldest first; empty arrays without an emitter, and always empty on a `Gpu` emitter; an unknown name is an error |
| `Particles.SetArrays` | `(id, arrays)` | the number of particles now live (0 without an emitter): writes back the arrays a `GetArrays` table still holds; on a `Gpu` emitter it changes nothing and warns once (with `SetParticles`, one warning between them); a stale, short or non-number array is an error that changes nothing |

**Ranges.** `SetLifetime`/`SetSpeed`/`SetSize` take `min, max`: each particle
draws its start value uniformly between them from the emitter's seeded stream.
Omit `max` for a constant.

**Shapes.** `kind` is one of `Point`, `Sphere`, `Hemisphere`, `Box`, `Cone`,
`Circle`, `Mesh`, `Dissolve` (case-insensitive). `opts` is a table: `radius` (default 1), `angle`
(cone half-angle in degrees, default 25), `x`/`y`/`z` (box size, default 1), `target`
(*Mesh*), `density` (*Dissolve*) and
`surface` (`true` emits from the surface / edge instead of the volume). Shapes are
oriented by the emitter's direction, in the emitter's own space (its rotation
turns it; an unrotated emitter's direction is a world direction), so aiming a
hemisphere of sparks on an unrotated emitter along an impact normal is one
`SetDirection` call:

```lua no-run
Particles.SetShape(sparks, "Hemisphere", { radius = 0.05 })
Particles.SetDirection(sparks, nx, ny, nz)
Particles.Burst(sparks)
```

**Mesh.** Unity's *Mesh* and *Skinned Mesh Renderer* shapes: births on a mesh's
surface, uniform by area, launched along the face's normal (plus `spread`, about
the world's axes). The mesh is the emitter's own entity's, or `opts.target`'s, so
an effect can be a child of what it covers:

```lua no-run
Particles.SetShape(flames, "Mesh", { target = enemy })
```

`Component.Set` writes the same as `shape = { Mesh = { target = enemy } }`
(`shape = { Mesh = {} }` is the emitter's own mesh); a misspelled key is an error.
The saved shape also holds `external`, set with a target, so a target that was
destroyed does not read as "my own mesh".

- **Where.** The target as it stands on the tick of the birth, in world space; a
  skinned mesh in its bones' pose after that tick's animation and ragdolls, and
  before `LateUpdate` and IK (from a script, the pose as it stands at the call).
  Only the triangles picked are skinned. The target's own transform places them:
  the emitter's position, rotation and scale do not, and its `speed` is in world
  units, unscaled. A `"Local"` emitter then carries the particles with itself, not
  with the target's deformation.
- **By area** of the mesh as it is in its rest pose, under the target's scale.
  `emit_from` does nothing: the surface only.
- **No mesh.** A mesh with no triangle of any area, or none at all, warns once and
  emits from the point, as `Point` does. A named target that is destroyed or
  inactive stops the births, as does a mesh the emitter has already emitted from
  and then lost (or flattened to no area); each warns once. A sub-emitter's mesh
  births are on the target, offset as far as the parent particle is from the
  sub-emitter.
- **Cost.** The area table is built once per mesh and proportions of its target
  (proportions within 0.01% are the same ones, so a turning parent rebuilds
  nothing; a target squashed or stretched unevenly every tick rebuilds it every
  tick); a
  skinned target also resolves its bones once per emitter per tick.
- **Kept between ticks:** that table, and that a mesh was sampled and warned
  about. Stop, a scene load, `SetShape` and a `Component.Set` of a different shape
  forget them; a reloaded or edited mesh
  and a new `simulation` target build or keep the table as above; a
  floating-origin shift leaves it (it is in the mesh's own space).

**Dissolve.** The death effect of *God of War* (2018): a body whose material's
`dissolve` block (`Shader.md`) cuts it away breaks into particles where it is cut.
Every pixel cut since the last frame becomes one, at its place on the surface, in the
colour it was lit. The emitter is a `"Gpu"` one **on the entity that dissolves**:

```lua no-run
Shader.Bake({ pass = "surface", name = "to_dust", blocks = { { id = "dissolve" } } })
Material.SetShader(enemy, "to_dust")
Material.SetShaderTexture(enemy, "mask", "assets/textures/noise.png")
Scene.AddComponent(enemy, "Particles")
Component.Set(enemy, "Particles", {
  simulation = "Gpu", shape = { Dissolve = { density = 0.5 } }, max_particles = 100000,
  size = { min = 1.5, max = 5 }, speed = { min = 0.1, max = 0.4 }, spread = 0.5,
  lifetime = { min = 1.4, max = 2.4 },
})
Particles.SetForce(enemy, 1, 0.5, 0) -- the wind
-- from the frame after, in Update: 0 → 1 over the death
Material.SetShaderParam(enemy, "dissolve.amount", t)
```

- **The mask is the choreography.** Noise eats the body everywhere at once; a ramp over
  the body (`Texture.BakeMeshMaps`' `position`) with some noise added sweeps across it.
- **`density`** (0 to 1, default 1) is the share of the cut pixels that become
  particles. `max_particles` is a ring: past it the oldest are overwritten.
- **`size` counts pixels**: 1 is as wide as the pixel it was born from, near or far, so
  about `1 / sqrt(density)` covers what was cut. It keeps that size in the world.
- **`speed`** is along the surface's normal, in world units, and `spread` as for `Mesh`.
  `color` multiplies the surface's colour. Leave `SetLit` off: the colour is lit already.
  A `Transparent` surface's particles take its opacity and add the light it did: give the
  emitter the surface's own `blend`, `"Alpha"` or `"Additive"`. `direction` and `emit_from` do nothing.
- **Only while it is seen.** The screen's base camera spawns them, in the first view a
  frame draws; what is off screen, behind something opaque, or cut with no frame drawn
  makes none. The whole does not depend on the frame rate.
- **Only a rise.** `amount` standing still or falling makes none, and a jump from 0 to 1
  makes them all at once. Neither does the first frame the body and its emitter are drawn
  (a spawn, a scene load, Play, a `Clear`): there is no last amount to have risen from.
  Set the shader and the emitter a frame before the amount rises.
- **The renderer counts them, the sim does not**: `GetCount` returns 0, `Emit` and `Burst`
  do nothing and return 0, `rate` and `burst_count` are not read, and the `birth`
  sub-emitter never fires (warned). On a `"Cpu"` emitter it warns once and emits nothing.
- An unlit material, which no surface block changes, makes none. With several `dissolve`
  blocks in one shader, the first one's cut does.
- **Cost.** The body is drawn once more on the frames it is cut, shaded only near the cut;
  every slot of `max_particles` is stepped and drawn while any may live, and nothing after.

**Simulation space.** Unity's *Simulation Space*. `"World"` (the default): a
particle, once born, stays where physics takes it, and the emitter moving leaves
it behind (smoke, debris, a trail of sparks). `"Local"`: live particles keep
their position, velocity and orientation relative to the emitter, so they move,
turn and scale with it and with any parent bone (a muzzle flash or jet parented
to a gun, an exhaust on a vehicle); a mesh particle turns with the emitter on
top of its own tumble. In **both** spaces the shape and `SetDirection` are in
the emitter's own space, as Unity's Shape module is: a world-space emitter on a
muzzle launches along the gun, then leaves its particles behind. The emitter's
frame follows Unity's default *Local* Scaling Mode: its world position and
rotation under its **own** scale, every parent's scale ignored, so a viewmodel
rig at a 0.01 root scale does not shrink its flash; the emitter's own scale
scales the shape, the launch speed and a local emitter's live particles.
Particle size is never scaled. An emitter scaled to zero keeps its local
particles where they were and puts them back when it is scaled up again.
Gravity always pulls in world space. A sub-emitter fired from a local particle
spawns at that particle's world position. Particles are drawn, lit, sorted and
collided at their resulting world position, so every render mode looks the same
in either space. Unity's third option, `Custom` (relative to another entity), is
not offered yet: the scene format has no field that references another entity
by value.

```lua no-run
Particles.SetSimulationSpace(muzzle_flash, "Local")
Particles.Burst(muzzle_flash) -- stays on the gun while the player turns
```

**Simulation.** Niagara's per-emitter *sim target*. `"Cpu"` (the default): the
sim moves the live particles, so they collide with the physics world, fire every
sub-emitter and a script reads and rewrites them; the right choice for gameplay particles. `"Gpu"`:
the renderer keeps the live particles in a GPU buffer, moves them in a compute
pass and draws them straight from it, so one emitter holds 100,000 particles and
more (a room of smoke, an explosion's debris, rain) with nothing per particle
rebuilt, sorted or uploaded per camera. Births still happen on the CPU, through
the same seeded path, so `Emit`/`Burst` return exact counts, every shape and
start range works as on `"Cpu"`, and `GetCount` and the `max_particles` cap are
exact and deterministic (each particle's lifetime is known at birth: no readback).
The `Dissolve` shape is the one exception.
Each sim tick moves the particles one step of that tick's `dt` (gravity, the
forces, the drag and rotation-speed curves, velocity, age), so the same run draws the same
particles on one GPU whatever the frame rate; across GPUs the floats may differ,
which only the picture sees. One exception: a `"World"` emitter with a force over
life, a vortex or an attraction (*Forces*) that moves or turns. Its ticks are
moved when a frame draws them, all with the force placed where the emitter stands
then, so its trail's shape follows the frame rate. Both simulation spaces work. A `Gpu` emitter's
particles are **visual only**; what it does not do:

- collide with the physics world: it collides with what the camera sees, or
  with the static geometry (*Collision*);
- fire the `death` or `collision` sub-emitter (warned too); the `birth` one
  fires (but for a `Dissolve` shape), and a `Gpu` emitter can be any sub-emitter's target;
- draw trails (warned);
- carry lights (*Lights*, warned);
- let a script read or write its particles: `GetParticles`, `GetArrays` and
  `ForEach` see none, and `SetParticles` and `SetArrays` change nothing (one
  warning).

Its `"mesh"` particles look as a `"Cpu"` emitter's do (*Render modes*), in one draw
for the whole emitter, so thousands of casings, shards or chips cost no CPU per
particle after birth. They differ in four ways: light and reflection probes are read
where the emitter stands, not at each particle; a bounce leaves a particle
`bounciness` of its spin as of its speed, so a chip at rest lies still; they are in
no depth prepass, so ambient occlusion under them is that of what is behind; and a
Transparent material's particles sort back to front among themselves, while the
emitter sorts with the other glass as one, by where it stands. What one emitter
draws, no `"Depth"` collision meets, its own included. An emitter no camera has in
view costs its simulation alone, except a `Dissolve` one, one whose material moves
its vertices, and one whose particles can gain speed without a bound (a drag below 0,
a `bounciness` above 1, a bounce under an unevenly scaled `Local` emitter): those are
always drawn.

Its sprites sort as a `"Cpu"` emitter's do. An `"Alpha"` one's draw back to
front, each camera in its own order, worked out on the GPU (depth is compared in
65,535 steps, finest near the camera; particles within a step draw in slot
order). An `"Additive"` one's sum the same in any order and are not sorted.
Emitters sort back to front among themselves, a `Gpu` one by where the emitter
stands, so two emitters' particles do not interleave.

A `Gpu` emitter holds at most **1,000,000** particles, whatever its
`max_particles`: the same cap on every machine and every GPU, so `GetCount`
never differs between them. A `max_particles` above it is stored as given and
warned about (when it is set, or when the emitter switches to `"Gpu"`); the
emitter behaves as the cap, and switching back to `"Cpu"` holds the stored value
again. So `Component.Set(e, "Particles", { simulation = "Gpu", max_particles =
3000000 })` and the two fields set one at a time end the same. Changing a `Gpu`
emitter's simulation space forgets its live particles, as changing its target
does: they were stored in the old space. A `Local` one at a scale of 0 holds its
particles where they stood, under the last frame it had with a non-zero scale,
as a `"Cpu"` one does; one that emits before it ever had a non-zero scale (a
scale-in from 0 that bursts on its first tick) keeps those particles where they
were born, and they follow the emitter from its first non-zero frame, as a
`"Cpu"` one's do.

The over-life curves and gradient are sampled into a 64-step table per emitter,
linear between steps. The sim keeps each live particle's birth record on the CPU
(about 100 bytes each) until it dies. The renderer replays the last 256 ticks one
`dt` at a time; one that drew nothing for longer (a long `Harness.Step`) moves the
particles over the older ticks in one closed-form jump, aged by the time those
ticks took (a pause at `Time.timeScale` 0 included) and moved at their mean `dt`.
In edit mode an emitter draws nothing on either target, as no tick runs.

```lua no-run
Particles.SetSimulation(smoke, "Gpu")
Component.Set(smoke, "Particles", { max_particles = 100000 })
Particles.SetLifetime(smoke, 2)
Particles.SetRate(smoke, 50000) -- 100k live at a 2 s lifetime
```

**Collision.** `collision` (`"None"`, the default, `"Die"` or `"Bounce"`) and
`bounciness` are set with `Component.Set` or in the inspector, on both targets. A
`"Cpu"` emitter collides with the physics world, static and moving. What a `"Gpu"`
one collides with is its `collision_source` (`SetCollisionSource`): `"Depth"`, the
default, or `"Static"`. A `"Cpu"` emitter reads none of it, so `"Static"` changes
nothing there.

Under `"Depth"` it collides with the **depth buffer** (Niagara's *Scene Depth*
collision): the opaque
surfaces the screen's base camera drew in the view's last frame, moving and
skinned ones included, not glass, not other particles and not what an overlay
camera draws.

- A particle hits when a tick's step crosses a seen surface and ends within
  `depth_collision.thickness` behind it (default 0.5). One already farther behind
  passes on, so it does not jump to the front of a thin wall; one moving more
  than the thickness past a surface in one tick goes through it.
- What the camera does not see is not there: a particle off screen or behind
  something falls on, and there is no collision in a view's first frame, or the
  frame after a resize, a camera switch, `Camera.ResetHistory`, Play, Stop or a
  scene load. A change of render scale and a floating-origin shift keep it.
- A view keeps the depth only while a colliding `"Gpu"` emitter is in Play, emitting or
  not. So one that starts when there was none (an impact burst spawned on a hit) has no
  collision in the first frame that draws it, and a spark born just above a floor can end
  that frame below it and fall through. A colliding emitter already in the scene avoids it.
- `"Die"` stops drawing the particle, which `GetCount` still counts until its
  lifetime ends: the sim never reads the GPU, so the count stays exact and the
  same on every machine. The `death` and `collision` sub-emitters never fire.
- The ticks a frame draws all test that frame's one depth, and the closed-form
  jump past 256 ticks ignores collision (*Simulation*). So a colliding `"Gpu"`
  emitter's picture follows the frame rate and the camera, and in a
  `Harness` script it collides over the ticks a `Harness.Render` follows.

```lua with=smoke
Scene.AddComponent(smoke, "Particles")
Component.Set(smoke, "Particles", { collision = "Bounce", bounciness = 0.4 })
Particles.SetDepthCollision(smoke, 0.3)
```

Under `"Static"` each tick's step is one ray through the **ray tree** of the scene's
static geometry (the one SSR's `"Mixed"` rays and the surface cache trace, on the
GPU's ray tracing hardware where it has any), so a particle lands on it off screen
and behind things alike, from the first frame.

- It meets only what the tree holds: entities marked Static, drawn by an opaque
  material, from the sides that material draws (a *Ray mesh* stands in for its
  model, one the engine makes for a plant too: [`Mesh`](Mesh.md#ray-mesh)). Moving and skinned objects, translucent and `"Cutout"` materials, grass and a
  streamed world's stand-ins are passed through, even while another effect traces
  movers. So is an entity on a layer no active camera's culling mask draws.
- A particle at rest still traces each tick while gravity moves it; one that does
  not move at all traces nothing. `thickness` is not read.
- The tree is first built when a `"Static"` emitter with a collision response is
  in Play and active, and kept up to date only while something traces it. Its
  memory (`Debug.Stats` `ray_tree_mb`) is held until the scene is unloaded. A load
  of a scene holding such an emitter, or a piece that joins while one traces,
  builds its mesh trees in the warm-up.
- A step ends no closer to a surface than 2 mm, stopping short along its own path, so
  a particle at rest on a slope stays where it is.
- A scene whose tree does not fit the GPU falls back to `"Depth"`, said once on the
  console.
- The ticks one frame draws are all traced, so a `Harness` script's particles land
  at its next `Harness.Render`, up to the last 256 ticks (*Simulation*).

```lua with=smoke
Scene.AddComponent(smoke, "Particles")
Component.Set(smoke, "Particles", { simulation = "Gpu", collision = "Bounce" })
Particles.SetCollisionSource(smoke, "Static")
```

**Forces.** Four, all off by default (a strength of 0), on `"Cpu"` and `"Gpu"`
alike; each adds an acceleration (units/s²) on top of gravity, before drag:

- **Noise** (Unity's *Noise*, Niagara's *Curl Noise Force*): swirls that never
  bunch particles up. `strength` scales it, `frequency` is noise cells per unit
  (default 1), `scroll_speed` is cells per second the field moves through, so it
  churns in place, and `octaves` (1 to 3) adds finer, weaker swirls. It is
  sampled at the particle's position in the emitter's **simulation space** (a
  `Local` emitter carries its swirls with it) at the emitter's running time. A
  floating-origin shift does not move a `World` emitter's swirls against its
  particles.
- **Force over life** (Unity's *Force over Lifetime*): a constant acceleration,
  scaled by a curve over each particle's life (authored; empty is 1). No
  scene-wide wind exists: give an effect that needs one this force.
- **Vortex**: `strength` around an axis through the emitter (right-handed about
  `axis`, default up; negative turns the other way), and `pull` toward the axis.
- **Attraction**: `strength` toward a point, fading linearly to nothing at
  `radius` from it (default 5; negative strength repels; radius 0 is off).

The force, the axis and the point are in the **emitter's own space**, as its
shape and direction are (an unrotated, unscaled emitter's are world directions
and offsets from it). Every verb keeps the parts of that force it is not given.
`Component.Set(e, "Particles", { forces = { noise = { strength = 2 } } })` and
the inspector write the same fields, and the force curve with them
(`forces.force.over_life`); `Component.Set` keeps what its table leaves out too,
and a misspelled key is an error. The `"Gpu"` renderer places a force by where the
emitter stands when it draws, and the one-jump it takes over ticks older than
the last 256 (*Simulation*) ignores all four.

```lua with=smoke
Particles.SetNoise(smoke, 1.5, { frequency = 0.8, scroll_speed = 0.3, octaves = 2 })
Particles.SetForce(smoke, 0.4, 0.8, 0)
Particles.SetVortex(smoke, 2, { pull = 0.5 })
Particles.SetAttract(smoke, 3, { y = 2, radius = 4 })
```

**Trails** (Unity's *Trails*, Niagara's *Ribbon Renderer*). A `ratio` of the
particles (0, the default, is off; spread evenly over births, drawing nothing
from the seeded stream) each draw a ribbon behind them. `time` (default 0.5) is
how many seconds a point lives, `min_vertex_distance` (default 0.1) how far the
particle moves before a new point starts, and `style` is a `Trail`'s (width and
colour over the trail's length, 0 at the particle; texture, `texture_mode`,
`blend`). Points are recorded on the fixed tick, after `LateUpdate`, so they
follow a particle a script moves; a `SetParticles`, `ForEach` or `SetArrays`
write keeps each trail with its particle. A trail holds at most 32 points,
thinning from the oldest. It outlives its particle until its last point fades
(`GetCount` counts particles only); at most `max_particles` fade at once, the
oldest dropped, so at `ratio` 1 an emitter holds `2 × max_particles` trails.
`Particles.Clear`, a tick at `ratio` 0, a switch to `"Gpu"` and Stop forget them; a `"Local"`
emitter's points move with it; a floating-origin shift moves them with the
particles. All of an emitter's trails are one draw. A `"Gpu"` emitter draws
none (warned).
`Component.Set(e, "Particles", { trails = { ... } })` and the inspector write the
same fields and the style; `Component.Set` keeps what its table leaves out, and
a misspelled key is an error.

```lua with=sparks:Particles
Particles.SetTrails(sparks, 1, { time = 0.3, min_vertex_distance = 0.05 })
Component.Set(sparks, "Particles", { trails = { style = { blend = "Additive" } } })
```

**Lights.** Unity's *Lights* module, Niagara's *Light Renderer*: some particles
carry a point light, so embers, sparks and fire light what is near them. Off by
default. `ratio` (`0` to `1`, default 1) is the share of particles born carrying
one and `max_lights` (default 8, at most 256) the most live particles of the
emitter that do; a particle born past it carries none for life. Which particles do
is drawn at birth from the emitter's seeded stream, only with the module on. The
light has the particle's colour (with *color over life*), its intensity is
`intensity` (default 1) times the particle's alpha, and its reach is `range`
(default 10) times the particle's size, in metres (with *size over life*): a
0.05 m ember at range 30 reaches 1.5 m.

The lights join the frame's point lights, so they light whatever one would, lit
particles included, their own emitter's too. Each camera shades 64 point and spot
lights and each cluster 32: where those are short, the scene's own lights come
first and particle lights are dropped, dimmest and farthest first
(`Debug.Stats` `lights_dropped`, `cluster_lights_dropped`). They cast no shadow,
are no entities and are the picture's only: the sim, the realtime GI's surface
cache and the bakes do not see them. A `"Gpu"` emitter lights nothing, and says so
in the log when its lights are turned on. A particle a script adds with
`SetParticles` carries none.

```lua with=smoke
Particles.SetLights(smoke, true, { ratio = 0.25, max_lights = 8, intensity = 2, range = 6 })
```

**Sub-emitters.** `trigger` is `"birth"`, `"death"` or `"collision"`; `target` is
another entity with an emitter (usually a child whose own emission is off,
`Particles.SetActive(target, false)`), or `nil` to clear. The target entity must be
active in the hierarchy: an inactive one never fires.
When one of this emitter's particles is born, dies or hits a collider (the
emitter's collision response must not be `None`), the target fires its
`burst_count` at that particle's position, inheriting the fraction of its velocity
set by the emitter's `inherit_velocity`.

**Render modes.** `mode` is one of (case-insensitive):

- `"billboard"` (default) — a quad facing the camera, turned with the view's roll (so it tilts with a rolled camera, and stays square to the screen at any pitch), spun by the particle's rotation.
- `"stretched"` — a quad stretched along the particle's velocity: length =
  `size × length_scale + speed × speed_scale` (`SetStretch`). Sparks, tracers,
  shell-ejection streaks. A particle at rest draws as a billboard.
- `"horizontal"` — flat on the ground plane (XZ), spun about Y. Splashes, rings.
- `"vertical"` — faces the camera but stays upright. Fire columns, standing smoke.
- `"mesh"` — each particle is the mesh set by `SetMesh` (a primitive name such as
  `"Box"`, or a model reference, `path::sub_object`), drawn with the named scene material exactly like an
  entity carrying it (lit, receives shadows, fogged; no shadow cast). Size scales
  the mesh; rotation tumbles it about a random per-particle axis. The emitter's
  colour and gradient do not apply — the material is the look. Casings, debris,
  glass (a Transparent material sorts with the glass). For more than some hundreds, use
  a `"Gpu"` emitter (*Simulation*).

**Texture.** `SetTexture(id, path)` sets the sprite image (the inspector's
*Texture* and `Component.Set(id, "Particles", { texture = … })` write the same
field). An emitter with no texture draws Unity's default particle: a soft white
disc whose alpha falls to 0 at its rim, tinted by the emitter's colour. A path
that fails to load draws the renderer's missing-texture checker instead, so a
typo shows. Mesh particles ignore it (the material is the look).

**Flipbooks.** `SetFlipbook(id, columns, rows, opts)` treats the texture as a
`columns × rows` sprite sheet read left-to-right, top-to-bottom; each particle
plays it over its life. `opts`: `cycles` (plays per life, default 1) and
`random_start` (start each particle on a random frame, default false). `1, 1`
is a plain sprite.

**Soft and lit.** `SetSoft(id, d)` fades each sprite out over the last `d` world
units before the surface behind it, so smoke never cuts a hard line into a wall.
`SetLit(id, true)` shades sprites by the scene: ambient (the light-probe field
when one covers the emitter) plus the directional, point and spot lights. Unlit
sprites show their own colour — right for fire and muzzle flashes, wrong for smoke.

Alpha-blended particles are drawn back to front within each emitter, and emitters
back to front among themselves.

```lua with=sparks,smoke,casings
Particles.SetRenderMode(sparks, "stretched")
Particles.SetStretch(sparks, 1, 0.05)
Particles.SetTexture(smoke, "assets/textures/smoke_sheet.png")
Particles.SetFlipbook(smoke, 4, 4, { random_start = true })
Particles.SetSoft(smoke, 0.5)
Particles.SetLit(smoke, true)
Particles.SetRenderMode(casings, "mesh")
Particles.SetMesh(casings, "assets/models/casing.glb::Casing", "Brass")
```

Over-life curves (size, colour gradient, drag, rotation speed) are authored in the
inspector or the scene file, not scripted.

**Custom logic.** A rule the emitter's modules cannot express (sparks homing
on a moving target, colour by speed, a custom kill rule) is plain Lua
in a script's `Update` or `LateUpdate`, written one of three ways. A particle is
flat and in world space, for a `World` and a `Local` emitter alike; each field is
one number:

- `x`, `y`, `z` — position (units); `vx`, `vy`, `vz` — velocity (units/second);
- `age`, `lifetime` — seconds; the particle dies when `age >= lifetime`;
- `size` — its start size (the size curve still scales it over life);
- `rotation` — degrees;
- `r`, `g`, `b`, `a` — its start tint (the colour gradient still scales it);
- `custom1` to `custom4` — four numbers, zero at birth, that the engine never
  reads: per-particle state a rule keeps (a phase, a target, a "has bounced"
  flag), Unity's *Custom Data*. They stay with their particle as older ones die
  and indices shift.

**Whole arrays, for a rule that runs every tick.** `GetArrays(id, fields)` reads
only the fields named, as one plain Lua array each, and `SetArrays(id, arrays)`
writes back every array the table still holds, index for index: a rule is then
one loop over arrays, with no call, table or string per particle (Unity's
job-system access, `ParticleSystemJobData`). Set a field's array to `nil` before
writing to leave that field alone. An entry left a NaN or an infinity keeps its
value; one set to `age >= lifetime` kills its particle (no `death` sub-emitter
fires, as below). The arrays can neither add particles nor remove one otherwise,
so every hidden field stays with its particle. They are tied to the read: once
anything has changed the emitter since (a tick, an `Emit`, `Burst` or `Clear`,
a sub-emitter firing into it, or a write through `SetParticles`, `ForEach` or
`SetArrays`), `SetArrays` refuses them, as it refuses an array of the wrong
length or holding a non-number, and changes nothing. Read and write in the same
function.

```lua
-- sparks pulled toward a point 2 m up
local FIELDS = { "x", "y", "z", "vx", "vy", "vz" }
return { Update = function(id, dt)
  local a = Particles.GetArrays(id, FIELDS)
  local x, y, z, vx, vy, vz = a.x, a.y, a.z, a.vx, a.vy, a.vz
  for i = 1, #x do
    vx[i] = vx[i] + (0 - x[i]) * 4 * dt
    vy[i] = vy[i] + (2 - y[i]) * 4 * dt
    vz[i] = vz[i] + (0 - z[i]) * 4 * dt
  end
  a.x, a.y, a.z = nil, nil, nil -- read, not written
  Particles.SetArrays(id, a)
end }
```

**`GetParticles` and `SetParticles`** are Unity's pair, one table per particle,
for a rule that adds, removes or reorders particles. `SetParticles` replaces the
live particles with `list`. Each table `GetParticles` handed out stays tied to
the particle it was read from, wherever the script moves it in the list, so
removing an entry (`table.remove`, or copying the survivors into a new list) and
reordering are safe. A field an entry leaves out, or gives a NaN or infinite
number, keeps its value; a field that is neither a number nor `nil` is an error
naming the entry and the field, and nothing is written. A shorter list kills the
rest, and an entry with `age >= lifetime` is dropped; neither fires the `death`
sub-emitter, since the script removed the particle and the engine never saw it
die. A table the script built itself adds a particle, up to `max_particles` (the
rest are dropped; the return value says how many are live): it starts at the
emitter, at rest, aged 0, with the lifetime, size and colour ranges' minimums and
its own fields written over them. What a script cannot set (a mesh particle's
tumble axis, its flipbook start frame, the turn a `Local` emitter gave it) stays
with its particle. A table is tied to its particle only until the emitter's next
`GetParticles` or until anything changes the emitter (the same list as for the
arrays: a tick, an emit, a clear, a write by any of the three): one from an
older `GetParticles`, from before an `Emit` or a `SetParticles`, `ForEach` or
`SetArrays` on that emitter, or read in `Update` and written in `LateUpdate` is
the script's own data, and adds a particle with its fields and those defaults.
Read and write in the same function.

**`ForEach(id, fn)`** is a per-particle rule without a table per particle: `fn`
gets one table, refilled for each particle, and only the fields it changed are
written back, as `SetParticles` would; `return false` kills the particle (no
`death` sub-emitter either). An error in `fn`, or a field of the wrong type left
in its table, changes nothing. Keep no reference to the table: once `ForEach`
returns (or fails), any read or write of it is an error.

Every way is deterministic like any script: `Update` and `LateUpdate` run inside
the fixed tick. `Update` runs before the tick integrates the particles, so it
reads last tick's state and the tick moves what it writes; `LateUpdate` runs
after, so it reads this tick's and the next tick moves what it writes (the frame
draws it as written). A `Local` emitter is carried to where it stands before any
read or write, even while it is inactive, so a script that moved it reads and
writes where its particles draw. Outside Play the calls read and write whatever
is live, as `GetCount` and `Emit` do. Neither `fn` nor the code between a read
and its write should emit into the same emitter: `SetParticles` and `ForEach`
replace what is live with what was read, and `SetArrays` refuses the write.

**Cost.** Measured on the committed bench (`tests/particles/live/bench.rs`), a
round trip over 1,000 particles in a release build: the arrays cost a few
hundredths of a millisecond per field touched (about 0.1 ms to change one
velocity component, about 0.3 ms for the attractor above); `ForEach` costs
four to ten times that for the same rule (about 0.7 ms for one write, 1 ms for the
attractor), since every particle is a Lua call and a refilled table; the pair
costs about twice `ForEach` (about 1.8 ms), since every particle is a new table.
At 60 ticks a second a frame's whole budget is 16 ms, so a rule over thousands
of particles every tick belongs in the arrays.
