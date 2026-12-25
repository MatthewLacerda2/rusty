// Grass: how a clump is stored, how it thins out with distance, and what it takes from the ground
// under it.

#define_import_path forward::grass

const CLUMP_SIZE_CAP: f32 = 16.0;

// Mirror `render::grass::thin`, which cuts a cell's draw short by the same rule.
const FADE: f32 = 1.2;
const END: f32 = 0.25;
const WIDEST: f32 = 4.0;

struct Clump {
    foot: vec3<f32>,
    turn: f32,
    size: f32,
    lightmap_uv: vec2<f32>,
    colour: vec3<f32>,
    normal: vec3<f32>,
    // The share of its cell that outlasts it as the camera leaves.
    rank: f32,
};

// Mirrors `Clump` in `render::grass::scatter`: one of these after the other.
fn unpacked(place: vec4<u32>, ground: vec4<u32>) -> Clump {
    let turn_size = unpack2x16unorm(place.w);
    let colour = unpack4x8unorm(ground.y).rgb;
    let flat_normal = unpack2x16snorm(ground.z);
    let up = sqrt(max(1.0 - dot(flat_normal, flat_normal), 0.0));
    return Clump(
        bitcast<vec3<f32>>(place.xyz),
        turn_size.x * 6.2831853,
        turn_size.y * CLUMP_SIZE_CAP,
        unpack2x16unorm(ground.x),
        colour * colour,
        vec3<f32>(flat_normal.x, up, flat_normal.y),
        unpack2x16unorm(ground.w).x,
    );
}

// 1 up to the last quarter of the draw distance, 0 at its end. `thin` is `Thin` in
// `render::grass::thin`: the distance every clump stands to, the draw distance, one over the
// clump's height, and whether it may dither.
fn before_end(distance: f32, thin: vec4<f32>) -> f32 {
    return saturate((thin.y - distance) / (END * thin.y));
}

// The share of its pixels a clump keeps: 0 gone, 1 whole.
fn standing(rank: f32, distance: f32, thin: vec4<f32>) -> f32 {
    let near = thin.x / max(distance, 1e-3);
    let kept = FADE * near * near * before_end(distance, thin);
    let share = saturate((kept / max(rank, 1e-5) - 1.0) / (FADE - 1.0));
    return select(step(0.5, share), share, thin.w > 0.5);
}

// `lod_fade::clip`'s packing of a level fading out.
fn packed_fade(share: f32) -> u32 {
    let steps = u32(round(share * 128.0));
    return select(max(steps, 1u), 0u, steps >= 128u);
}

fn upright(clump: Clump, wide: f32, tall: f32) -> mat4x4<f32> {
    let c = cos(clump.turn) * clump.size * wide;
    let s = sin(clump.turn) * clump.size * wide;
    return mat4x4<f32>(
        vec4<f32>(c, 0.0, -s, 0.0),
        vec4<f32>(0.0, clump.size * tall, 0.0, 0.0),
        vec4<f32>(s, 0.0, c, 0.0),
        vec4<f32>(clump.foot, 1.0),
    );
}

// Whether it draws at all, by the same rule in the draw and in the cull before it.
fn there(rank: f32, distance: f32, thin: vec4<f32>) -> bool {
    return standing(rank, distance, thin) >= 1e-6;
}

// The fewer stand, the wider each.
fn widened(distance: f32, thin: vec4<f32>) -> f32 {
    return clamp(distance / max(thin.x, 1e-3), 1.0, WIDEST);
}

// One that is gone is a point, which draws nothing.
fn placement(clump: Clump, distance: f32, thin: vec4<f32>) -> mat4x4<f32> {
    let kept = select(0.0, 1.0, there(clump.rank, distance, thin));
    return upright(clump, widened(distance, thin) * kept, kept);
}

// The ground's colour, by how much of it the clump takes: all at its root and below, and all of it
// where the grass ends. Over 1 until a fragment holds it, so it falls evenly up a tall triangle.
fn ground_tint(clump: Clump, height: f32, distance: f32, thin: vec4<f32>) -> vec4<f32> {
    let root = select(0.0, 1.0 - height * thin.z, thin.z > 0.0);
    return vec4<f32>(clump.colour, max(root, 1.0 - before_end(distance, thin)));
}
