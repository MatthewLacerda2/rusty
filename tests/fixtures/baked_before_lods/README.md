# A level baked before levels of detail

`tests/bakes_before_lods.rs` loads it to hold that an import's levels of detail, and the order it
gives the GPU, put no bake out of date. Its files were baked by the engine **before** either
existed, so **never bake them again to turn the test green**: a game's bakes would be as stale.
A change that means to move a fingerprint (a new input, a new format) does bake it again, from a
build that holds that change, and says so in its pull request.

`floor.obj` is a wavy floor of 512 triangles with a mesh collider and generated lightmap UVs. In an
empty session:

```lua
local at = 'tests/fixtures/baked_before_lods/'
local floor = Scene.Instantiate(at .. 'floor.obj::Floor', 'Ground', 0, 0, 0)
Scene.SetStatic(floor, true)
for i, w in ipairs({{-8,0,0.5,16},{8,0,0.5,16},{0,-8,16,0.5},{0,8,16,0.5},{0,2,16,0.5}}) do
  local id = Scene.CreateEntity('Wall', 'Box')
  Transform.SetPosition(id, w[1], i == 5 and 3 or 1.5, w[2])
  Transform.SetLocalScale(id, w[3], 4, w[4])
  Scene.SetStatic(id, true)
end
local lamp = Scene.CreateEntity('Lamp')
Transform.SetPosition(lamp, 2, 3, -3)
Scene.AddComponent(lamp, 'Light')
Lighting.SetSettings({ lightmapper = 'CPU', texelsPerUnit = 1, samples = 1, bounces = 1,
  maxLightmapSize = 64, directional = false })
Scene.Save(at .. 'level.scene')
Navigation.Bake() Audio.BakePaths() Lighting.BakeLightmaps() Lighting.BakeOcclusion()
Scene.Save(at .. 'level.scene')
```
