# The `city` test game's building kit

`assets/models/kit/*.glb` are what `buildings=nolan` stands on the lots. They are the operator's
work, made with [Nolan](https://github.com/MatthewLacerda2/nolan) at commit `06e0d4d` under
Blender 5.2, and committed here under this repository's licence. Only the `.glb` is kept: the
sidecars and previews are not. A test holds the kit to 8 MB raw and 1.5 MB compressed.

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
colliders go on `Base`, `Curtain` and `Facade`, whichever a file has. The two `storefront_left` and
`storefront_right` files have that side built: they end the rows.
