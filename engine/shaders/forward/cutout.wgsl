// A Cutout material's alpha test, for the passes that shade nothing: the depth prepass, the
// "Overdraw" count and the outline's mask clip what `layers::base` clips.

#define_import_path forward::cutout

#import forward::bindings::{material, s_diffuse, t_diffuse}
#import forward::mapping

fn clip(uv: vec2<f32>, world: vec3<f32>, normal: vec3<f32>, vertex_alpha: f32) {
    let m = material();
    if (m.use_cutout == 0u) {
        return;
    }
    var alpha = m.color_tint.a * vertex_alpha;
    if (m.use_texture == 1u) {
        alpha *= mapping::sample(t_diffuse, s_diffuse, mapping::coords(uv, world, normalize(normal))).a;
    }
    if (alpha < m.alpha_cutoff) {
        discard;
    }
}
