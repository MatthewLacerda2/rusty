// What a vertex shades by: its own mesh, or for a clump of grass the ground at its foot.

#define_import_path forward::clump_light

#import forward::vertex::VertexInput
#import forward::bindings::{clump_at, clump_distance, draw}
#import forward::grass

struct VertexLight {
    normal: vec3<f32>,
    // On the object's own chart.
    lightmap_uv: vec2<f32>,
    ground: vec4<f32>,
    fade: u32,
};

// `fade` is the object's, or the ground's, which goes before the clump's own.
fn at(model: VertexInput, instance: u32, normal: vec3<f32>, fade: u32) -> VertexLight {
    if (draw.clumps != 1u) {
        return VertexLight(normal, model.lightmap_uv, vec4<f32>(0.0), fade);
    }
    let clump = clump_at(instance);
    let away = clump_distance(clump);
    let own = grass::packed_fade(grass::standing(clump.rank, away, draw.clump_thin));
    return VertexLight(
        clump.normal,
        clump.lightmap_uv,
        grass::ground_tint(clump, model.position.y, away, draw.clump_thin),
        select(fade, own, fade == 0u),
    );
}
