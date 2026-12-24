// The shadow pass's own resources: the cascade's matrix and the casters `shader.wgsl`'s
// `vs_shadow` and `shadow_clip` read. They sit apart from `shader.wgsl` for that file's size cap.

#define_import_path forward::shadow_caster

#import forward::bindings::{clump_at, draw, s_diffuse, t_diffuse}
#import forward::grass
#import forward::mapping

struct ShadowLight {
    light_space: mat4x4<f32>,
};

// The cascade being drawn: one matrix per cascade, picked by dynamic offset.
@group(0) @binding(6)
var<uniform> shadow_light: ShadowLight;

// One caster: its world matrix, where its joint palette starts in `bones` (0, the shared
// identity, for a mesh with no skin), and its cutout alpha test: the vertex colour's alpha, by
// the albedo map's when `use_texture == 1` (a cutout's tint alpha is always 1), read where its
// material's `mapping` puts it, clipped below `alpha_cutoff` (0 for one that does not clip).
// Mirrors `CasterData` (crates/render/src/passes/shadows/casters/buffer.rs) byte-for-byte.
struct Caster {
    model: mat4x4<f32>,
    bone_base: u32,
    alpha_cutoff: f32,
    use_texture: u32,
    // As an instance's (`lod_fade.wgsl`).
    lod_fade: u32,
    // Its material's mapping; not named `mapping`, which is the module's.
    terms: mapping::Mapping,
};

// Every caster, one per instance: a draw covers a run of casters sharing one mesh
// (and material, when it clips), indexed by `instance_index`.
@group(3) @binding(3)
var<storage, read> casters: array<Caster>;

// A field of grass is one caster, its instances clumps.
fn caster_of(instance: u32) -> u32 {
    return select(instance, draw.clump_shared.x, draw.clumps == 1u);
}

fn clump_upright(instance: u32) -> mat4x4<f32> {
    if (draw.clumps == 1u) {
        return grass::upright(clump_at(instance), 1.0, 1.0);
    }
    return mat4x4<f32>(vec4(1.0, 0.0, 0.0, 0.0), vec4(0.0, 1.0, 0.0, 0.0), vec4(0.0, 0.0, 1.0, 0.0), vec4(0.0, 0.0, 0.0, 1.0));
}

fn clip_caster(caster: Caster, uv: vec2<f32>, world: vec3<f32>, normal: vec3<f32>, vertex_alpha: f32) {
    // Sampled whatever `use_texture` says: it is per instance, so a branch on it is not uniform.
    let texel = mapping::sample_any(t_diffuse, s_diffuse, caster.terms, uv, world, normalize(normal)).a;
    if (select(1.0, texel, caster.use_texture == 1u) * vertex_alpha < caster.alpha_cutoff) {
        discard;
    }
}
