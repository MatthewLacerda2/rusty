// What a bake's meta pass draws of a surface shader (`render::passes::meta`), Unity's Meta pass:
// its unlit albedo and its emission, the authored blocks folded over them by
// `shadergen::assemble::meta`.

#define_import_path forward::meta

#import forward::bindings::{material, s_diffuse, s_emissive, t_diffuse, t_emissive, vertex_color, RENDER_FACE_BACK}
#import forward::mapping

struct Surface {
    albedo: vec3<f32>,
    emission: vec3<f32>,
};

struct Targets {
    @location(0) albedo: vec4<f32>,
    @location(1) emission: vec4<f32>,
};

// The mesh's own normal, which a world mapping projects by: a bake hands a `Back` run's
// turned (`BakeMesh::turn_to_drawn_side`).
fn mesh_normal(normal: vec3<f32>) -> vec3<f32> {
    return select(normal, -normal, material().render_face == RENDER_FACE_BACK);
}

// `lightmap::gather::surface`'s terms, by texel. No clip: a Cutout's holes are the tracer's.
fn surface(uv: vec2<f32>, position: vec3<f32>, normal: vec3<f32>, color: vec4<f32>) -> Surface {
    let m = material();
    let maps = mapping::coords(uv, position, mesh_normal(normal));
    var albedo = m.color_tint.rgb * vertex_color(color).rgb;
    if (m.use_texture == 1u) {
        albedo *= mapping::sample(t_diffuse, s_diffuse, maps).rgb;
    }
    var emission = m.emissive.rgb;
    if (m.use_emissive_map == 1u) {
        emission *= mapping::sample(t_emissive, s_emissive, maps).rgb;
    }
    return Surface(saturate(albedo * mapping::occlusion(maps)), emission);
}

// `white`: the colour drawn under a white light of 1; `dark`: under none, so what it emits.
fn targets(white: vec3<f32>, dark: vec3<f32>) -> Targets {
    return Targets(vec4<f32>(white - dark, 1.0), vec4<f32>(dark, 1.0));
}
