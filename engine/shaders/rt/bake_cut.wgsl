#define_import_path rt::bake_cut

// A lightmap bake's Cutout holes on the GPU: `lighting::lightmap::CutTri::open`, over the words
// `render::rays::bake::cuts` packs. A run's `cut` is the place of its header (its map's width,
// height, wrap and first word of texels, four bytes each a word), then nine floats a triangle:
// each corner's place in the map and vertex alpha.

@group(1) @binding(5) var<storage, read> bake_cuts: array<u32>;

const CUT_NONE: u32 = 0xffffffffu;
const CUT_HEADER: u32 = 4u;
const CUT_TRIANGLE: u32 = 9u;
// `cuts::wrap_word`.
const WRAP_CLAMP: u32 = 1u;
const WRAP_MIRROR: u32 = 2u;

fn cut_corner(at: u32) -> vec3<f32> {
    return vec3<f32>(bitcast<f32>(bake_cuts[at]), bitcast<f32>(bake_cuts[at + 1u]), bitcast<f32>(bake_cuts[at + 2u]));
}

fn cut_texel(at: f32, side: u32, wrap: u32) -> u32 {
    var within = at - floor(at);
    if wrap == WRAP_CLAMP {
        within = clamp(at, 0.0, 1.0);
    } else if wrap == WRAP_MIRROR {
        let turn = at - 2.0 * floor(at * 0.5);
        within = min(turn, 2.0 - turn);
    }
    return min(u32(within * f32(side)), side - 1u);
}

// Whether the point at `bary` of the run's `nth` triangle is a hole. `cut` is not `CUT_NONE`.
fn cut_open(cut: u32, nth: u32, cutoff: f32, bary: vec2<f32>) -> bool {
    let corner = cut + CUT_HEADER + nth * CUT_TRIANGLE;
    let p = cut_corner(corner) * (1.0 - bary.x - bary.y) + cut_corner(corner + 3u) * bary.x
        + cut_corner(corner + 6u) * bary.y;
    var texel = 1.0;
    let width = bake_cuts[cut];
    if width != 0u {
        let wrap = bake_cuts[cut + 2u];
        let i = cut_texel(p.y, bake_cuts[cut + 1u], wrap) * width + cut_texel(p.x, width, wrap);
        let word = bake_cuts[bake_cuts[cut + 3u] + i / 4u];
        texel = f32((word >> (8u * (i % 4u))) & 0xffu) / 255.0;
    }
    return texel * p.z < cutoff;
}
