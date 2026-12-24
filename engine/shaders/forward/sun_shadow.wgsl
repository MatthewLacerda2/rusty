// The first sun's cascaded shadow, as a surface reads it.

#define_import_path forward::sun_shadow

#import forward::bindings::{lighting, s_shadow, shadow, t_shadow}

// One axis of a box of 5 bilinear taps a texel apart: its six texels weigh `1 - f, 1, 1, 1, 1, f`,
// so three taps, each between two of them, read the same sum. Weights sum to 5.
struct BoxAxis {
    at: vec3<f32>,
    weight: vec3<f32>,
};

fn box_axis(at: f32) -> BoxAxis {
    let texel = floor(at - 0.5);
    let f = at - 0.5 - texel;
    let weight = vec3<f32>(2.0 - f, 2.0, 1.0 + f);
    let second = vec3<f32>(1.0, 1.0, f) / weight;
    return BoxAxis(texel + vec3<f32>(-1.5, 0.5, 2.5) + second, weight);
}

// `Level` sampling: the cascade is picked per fragment, so this runs in non-uniform control flow.
fn box_shadow(map: texture_depth_2d_array, s: sampler_comparison, uv: vec2<f32>, layer: i32, depth: f32) -> f32 {
    let size = vec2<f32>(textureDimensions(map));
    let across = box_axis(uv.x * size.x);
    let down = box_axis(uv.y * size.y);
    var lit = 0.0;
    for (var x = 0; x < 3; x = x + 1) {
        for (var y = 0; y < 3; y = y + 1) {
            let tap = vec2<f32>(across.at[x], down.at[y]) / size;
            lit += across.weight[x] * down.weight[y] * textureSampleCompareLevel(map, s, tap, layer, depth);
        }
    }
    return lit / 25.0;
}

// Both in texels of the cascade sampled, so every cascade gets the same relative bias.
const NORMAL_OFFSET_TEXELS: f32 = 1.5;
const DEPTH_BIAS_TEXELS: f32 = 1.0;

fn sample_cascade(c: i32, world_pos: vec3<f32>, N: vec3<f32>, NdotL: f32) -> f32 {
    let texel = shadow.texels[c];
    let offset_pos = world_pos + N * texel * NORMAL_OFFSET_TEXELS * (1.0 - NdotL);
    let light_space_pos = shadow.light_space[c] * vec4<f32>(offset_pos, 1.0);
    let proj_coords = light_space_pos.xyz / light_space_pos.w;
    let uv = vec2<f32>(proj_coords.x * 0.5 + 0.5, -proj_coords.y * 0.5 + 0.5);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || proj_coords.z > 1.0) {
        return 1.0;
    }
    let current_depth = proj_coords.z - texel * DEPTH_BIAS_TEXELS / shadow.depth_ranges[c];

    return box_shadow(t_shadow, s_shadow, uv, c, current_depth);
}

fn shadow_cascade(world_pos: vec3<f32>) -> i32 {
    let count = i32(shadow.params.x);
    let depth = dot(world_pos - shadow.view_pos.xyz, shadow.view_dir.xyz);
    if (count == 0 || depth >= shadow.params.y) {
        return -1;
    }
    var c = 0;
    while (c < count - 1 && depth > shadow.splits[c]) {
        c = c + 1;
    }
    return c;
}

// y: fade-out over the last tenth of the shadow distance (0 inside, 1 past it or with
// no cascade).
fn sun_shadow_parts(world_pos: vec3<f32>, N: vec3<f32>) -> vec2<f32> {
    let c = shadow_cascade(world_pos);
    if (c < 0) {
        return vec2<f32>(1.0, 1.0);
    }
    let count = i32(shadow.params.x);
    let distance = shadow.params.y;
    let depth = dot(world_pos - shadow.view_pos.xyz, shadow.view_dir.xyz);
    let NdotL = clamp(dot(N, normalize(-lighting.dir_lights[0].direction)), 0.0, 1.0);
    var lit = sample_cascade(c, world_pos, N, NdotL);

    let blend_start = shadow.splits[c] * (1.0 - shadow.params.z);
    if (c < count - 1 && depth > blend_start) {
        let t = (depth - blend_start) / (shadow.splits[c] - blend_start);
        lit = mix(lit, sample_cascade(c + 1, world_pos, N, NdotL), t);
    }
    let fade = clamp((depth - distance * 0.9) / (distance * 0.1), 0.0, 1.0);
    return vec2<f32>(lit, fade);
}

// The sun's shadow on `N`'s side and on the other. The side `lamp` lights nothing on takes no tap.
fn sun_shadow_sides(world_pos: vec3<f32>, N: vec3<f32>, translucent: bool) -> array<vec2<f32>, 2> {
    var sides = array<vec2<f32>, 2>(vec2<f32>(1.0), vec2<f32>(1.0));
    let facing = dot(N, normalize(-lighting.dir_lights[0].direction));
    if (facing > 0.0 || lighting.diffuse_wrap > 0.5) {
        sides[0] = sun_shadow_parts(world_pos, N);
    }
    if (translucent && facing < 0.0) {
        sides[1] = sun_shadow_parts(world_pos, -N);
    }
    return sides;
}
