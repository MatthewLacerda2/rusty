// The shadow pass's own resources: the cascade's matrix and the casters `shader.wgsl`'s
// `vs_shadow` and `shadow_clip` read. They sit apart from `shader.wgsl` for that file's size cap.

#define_import_path forward::shadow_caster

#import forward::bindings::{camera, clump_at, draw, s_diffuse, t_diffuse, vertex_color}
#import forward::grass
#import forward::mapping
#import forward::skin::posed
#import forward::vertex::VertexInput

struct ShadowLight {
    light_space: mat4x4<f32>,
};

// The cascade being drawn: one matrix per cascade, picked by dynamic offset.
@group(0) @binding(6)
var<uniform> shadow_light: ShadowLight;

// The light is the point its projection sends to no place on the map: what the x, y and w rows
// all miss, their cross product in four dimensions. Parallel rays give a direction, of either sign.
fn toward_light(p: vec3<f32>) -> vec3<f32> {
    let rows = transpose(shadow_light.light_space);
    let x = rows[0];
    let y = rows[1];
    let w = rows[3];
    let eye = vec3<f32>(
        dot(x.yzw, cross(y.yzw, w.yzw)),
        -dot(x.xzw, cross(y.xzw, w.xzw)),
        dot(x.xyw, cross(y.xyw, w.xyw)),
    );
    let scale = -dot(x.xyz, cross(y.xyz, w.xyz));
    if (all(w.xyz == vec3<f32>(0.0))) {
        return eye;
    }
    return eye / scale - p;
}

// One caster: its world matrix, where its joint palette starts in `bones` (0, the shared
// identity, for a mesh with no skin), and its cutout alpha test: the vertex colour's alpha, by
// the albedo map's, each when `reads` says so (a cutout's tint alpha is always 1), read where its
// material's `mapping` puts it, clipped below `alpha_cutoff` (0 for one that does not clip).
// Mirrors `CasterData` (crates/render/src/passes/shadows/casters/buffer.rs) byte-for-byte.
const CASTER_MAP: u32 = 1u;
const CASTER_VERTEX_COLORS: u32 = 2u;
const CASTER_SKIN_SHIFT: u32 = 2u;

struct Caster {
    model: mat4x4<f32>,
    bone_base: u32,
    alpha_cutoff: f32,
    reads: u32,
    // As an instance's (`lod_fade.wgsl`).
    lod_fade: u32,
    // Its material's mapping; not named `mapping`, which is the module's.
    terms: mapping::Mapping,
};

// One per instance.
@group(3) @binding(3)
var<storage, read> casters: array<Caster>;

// A field is one caster.
fn caster_of(instance: u32) -> u32 {
    return select(instance, draw.clump_shared.x, draw.clumps == 1u);
}

struct Cast {
    to_world: mat4x4<f32>,
    fade: u32,
};

// A clump casts as wide and as faded as the camera draws it.
fn cast_of(model: VertexInput, instance: u32) -> Cast {
    let caster = casters[caster_of(instance)];
    let pose = posed(model, caster.bone_base, caster.reads >> CASTER_SKIN_SHIFT);
    if (draw.clumps == 1u) {
        let clump = clump_at(instance);
        let away = distance(camera.camera_pos, caster.model[3].xyz + clump.foot);
        let own = grass::packed_fade(grass::standing(clump.rank, away, draw.clump_thin));
        let fade = select(caster.lod_fade, own, caster.lod_fade == 0u);
        return Cast(caster.model * grass::placement(clump, away, draw.clump_thin) * pose, fade);
    }
    return Cast(caster.model * pose, caster.lod_fade);
}

// A standard clip names no record.
fn caster_color(caster: Caster, color: vec4<f32>) -> vec4<f32> {
    return select(vertex_color(color), color, (caster.reads & CASTER_VERTEX_COLORS) != 0u);
}

fn clip_caster(caster: Caster, uv: vec2<f32>, world: vec3<f32>, normal: vec3<f32>, vertex_alpha: f32) {
    // Sampled whatever `reads` says: it is per instance, so a branch on it is not uniform.
    let texel = mapping::sample_any(t_diffuse, s_diffuse, caster.terms, uv, world, normalize(normal)).a;
    if (select(1.0, texel, (caster.reads & CASTER_MAP) != 0u) * vertex_alpha < caster.alpha_cutoff) {
        discard;
    }
}
