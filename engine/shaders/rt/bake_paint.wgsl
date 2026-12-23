#define_import_path rt::bake_paint

// What a surface shader draws, as a lightmap bake's rays read it on the GPU:
// `lighting::lightmap::Paint`, over the words `render::rays::bake::paints` packs. A run's `paint`
// is the place of two words a triangle (its first sample's place, its samples along an edge); a
// sample is its albedo, RGBA8, then its emission, RGB9E5.

#import rt::bake_cut::bake_cuts

const PAINT_NONE: u32 = 0xffffffffu;

// `Paint::at`: the sample `bary` lies in, on the run's `nth` triangle.
fn paint_sample(paint: u32, nth: u32, bary: vec2<f32>) -> u32 {
    let side = bake_cuts[paint + nth * 2u + 1u];
    let j = min(u32(bary.y * f32(side)), side - 1u);
    let i = min(u32(bary.x * f32(side)), side - 1u - j);
    // `j * (j - 1)` wraps to 0 at row 0.
    let place = j * side - j * (j - 1u) / 2u + i;
    return bake_cuts[paint + nth * 2u] + place * 2u;
}

fn paint_albedo(paint: u32, nth: u32, bary: vec2<f32>) -> vec3<f32> {
    return unpack4x8unorm(bake_cuts[paint_sample(paint, nth, bary)]).rgb;
}

fn paint_emission(paint: u32, nth: u32, bary: vec2<f32>) -> vec3<f32> {
    let word = bake_cuts[paint_sample(paint, nth, bary) + 1u];
    let parts = vec3<f32>(vec3<u32>(word, word >> 9u, word >> 18u) & vec3<u32>(511u));
    return ldexp(parts, vec3<i32>(i32(word >> 27u) - 24));
}
