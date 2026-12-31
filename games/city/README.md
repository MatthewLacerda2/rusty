# The `city` test game's building kit

`assets/models/kit/*.glb` are what `buildings=nolan` stands on the lots. They are the operator's
work, made with [Nolan](https://github.com/MatthewLacerda2/nolan) at commit `36d5dfc` under
Blender 5.2, and committed here under this repository's licence. Only the `.glb` is kept: the
sidecars and previews are not. A test holds the kit to 16 MB raw and 2.5 MB compressed.

To make them again, run in a Nolan checkout, with `K` this folder's `assets/models/kit`
(each run also writes a `.json` beside the file: delete it):

```sh
gen() { n=$1; shift; blender -b --factory-startup -P tools/generate.py -- buildings "$@" --out "$K/$n.glb"; rm "$K/$n.json"; }
gen brownstone_a --archetype brownstone --width 6 --depth 14 --floors 4 --seed 1
gen brownstone_b --archetype brownstone --width 6.5 --depth 14 --floors 3 --seed 4
gen brownstone_c --archetype brownstone --width 7.5 --depth 14 --floors 5 --seed 7
gen tenement_a --archetype tenement --width 9 --depth 15 --floors 5 --seed 2
gen tenement_b --archetype tenement --width 10 --depth 15 --floors 6 --seed 5
gen tenement_c --archetype tenement --width 12 --depth 15 --floors 4 --seed 9
gen storefront_a --archetype storefront --width 12 --depth 15 --floors 4 --seed 3
gen storefront_left --archetype storefront --width 9 --depth 15 --floors 3 --seed 6 --left full
gen storefront_right --archetype storefront --width 9 --depth 15 --floors 5 --seed 8 --right full
gen glass_tower_a --archetype glass_tower --width 24 --depth 24 --floors 20 --seed 1
gen glass_tower_b --archetype glass_tower --width 27 --depth 27 --floors 28 --seed 3
gen glass_tower_c --archetype glass_tower --width 30 --depth 24 --floors 36 --seed 6
gen deco_setback_a --archetype deco_setback --width 18 --depth 18 --floors 8 --seed 10
gen deco_setback_b --archetype deco_setback --width 22 --depth 20 --floors 10 --seed 1
```

`scripts/kit.lua` picks files by name (`brownstone_`, `tenement_`, `storefront_a`,
`storefront_left`, `storefront_right`, `glass_tower_`, `deco_setback_`) and reads their parts and
extents from the files, so a remade kit that keeps Nolan's part names needs no other change:
colliders go on `Base`, `Curtain`, `Facade` and `Brick` (the rooftop's bulkheads and parapets,
not one hull), whichever a file has. The two `storefront_left` and
`storefront_right` files have that side built: they end the rows.

## Surfaces

The kit ships no textures: each Nolan material is shared by every building, under one of these
(`scripts/kit.lua`, `SURFACE`), with one colour each (`COLOR`), which a texture multiplies. The
files still hold Nolan's vertex colours, which the import does not read; `COLOR` is close to their mean.

| Surface | Nolan materials (`CityGen_*`) | Texture (`scripts/surfaces.lua`), one repeat |
|---|---|---|
| brick | `brick`, and `facade` on tenements (in red) and deco setbacks | the library's `brick_wall`, paled, 1 m |
| cut stone | `base`, `trim`, and `facade` elsewhere (brown on brownstones) | ashlar blocks, 1.2 m |
| painted metal | `frame`, `door`, `metal`, `ac`, `shutter` | the library's `metal_painted_worn`, paled, 1 m |
| asphalt | `roof` (its relief and roughness only), and the streets | the library's `asphalt`, 2 m |
| sidewalk | none: the sidewalks and the lots' ground | concrete flags of 1.5 m, 3 m |
| flat, no texture | `glass`, `curtain`, `blind`, `awning` (an open sheet, so both faces draw) | — |
