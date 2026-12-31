
#define_import_path forward::bindings

#import common::{CameraUniforms, Decal, LightingUniforms, LocalLight, ShadowTile, VertexInput, blend_joints}
#import lighting::cascades::ShadowCascades
#import forward::grass
#import forward::particle_mesh

// Mirrors `DrawUniform` byte for byte: the draw's transform over each instance's (identity
// for instanced solids), its joint 0 in `bones` (0 the shared identity), its record.
struct DrawUniforms {
    model_matrix: mat4x4<f32>,
    bone_base: u32,
    material: u32,
    clumps: u32,
    draw_pad: u32,
    clump_shared: vec4<u32>,
    clump_thin: vec4<f32>,
};

// Grass; `Gpu` particles.
const CLUMPS: u32 = 1u;
const PARTICLES: u32 = 2u;

const RENDER_FACE_FRONT: u32 = 0u;
const RENDER_FACE_BACK: u32 = 1u;
const RENDER_FACE_BOTH: u32 = 2u;

// Mirrors `MaterialData` byte for byte, its `SurfaceUniform` and `MappingUniform` flat.
struct MaterialData {
    color_tint: vec4<f32>,
    use_texture: u32,
    is_lit: u32,
    metallic: f32,
    roughness: f32,
    use_metallic_map: u32,
    use_roughness_map: u32,
    // 0 none, 1 keeps z, 2 BC5 (`normal_variance`), 3 signed.
    use_normal_map: u32,
    use_emissive_map: u32,
    emissive: vec4<f32>,
    use_cutout: u32,
    alpha_cutoff: f32,
    receive_decals: u32,
    // 1 Back.
    render_face: u32,
    // 0 Alpha, 1 Premultiply, 2 Additive, 3 Multiply.
    blend_mode: u32,
    premultiply_diffuse: u32,
    receive_shadows: u32,
    // 0 none, 1 planar (HDRP's Box), 2 thin.
    refraction_model: u32,
    ior: f32,
    thickness: f32,
    uses_opaque: u32,
    depth_postpass: u32,
    absorption: vec4<f32>,
    transmission: vec4<f32>,
    receive_ssr: u32,
    reactive: f32,
    // HDRP's *Transparent Writes Motion Vectors*; read on the CPU.
    writes_motion: u32,
    vertex_colors: u32,
    uv_st: vec4<f32>,
    // 0 UV0, 1 planar (world XZ), 2 triplanar.
    uv_mapping: u32,
    world_scale: f32,
    blend_sharpness: f32,
    mapping_pad: u32,
    normal_variance: vec4<u32>,
    dielectric_reflectance: vec4<f32>,
    detail_st: vec4<f32>,
    use_detail_map: u32,
    detail_world_scale: f32,
    detail_albedo_scale: f32,
    detail_normal_scale: f32,
    detail_smoothness_scale: f32,
    use_detail_mask: u32,
    detail_shift_per_object: u32,
    normal_scale: f32,
    use_occlusion_map: u32,
    occlusion_strength: f32,
    use_specular_map: u32,
    use_height_map: u32,
    height_scale: f32,
    height_min_steps: f32,
    height_max_steps: f32,
    use_specular_color_map: u32,
};

// Mirrors `ObjectData` byte for byte. Per instance, not uniform per draw: never gate a texture
// sample on its fields.
struct ObjectData {
    model_matrix: mat4x4<f32>,
    use_sh: u32,
    // Lightmap atlas page + 1, 0 for none.
    lightmap_page: u32,
    lightmap_directional: u32,
    in_bake: u32,
    lightmap_st: vec4<f32>,
    sh: array<vec4<f32>, 9>,
    occlusion: vec4<f32>,
};

// Mirrors `InstanceData` byte for byte.
struct InstanceData {
    object: u32,
    reflection_probe: u32,
    proxy_volume: u32,
    motion: u32,
};

fn proxy_volume_of(packed: u32) -> u32 {
    return packed & 0x07FFFFFFu;
}

fn stands_still(packed: u32) -> bool {
    return (packed & 0x08000000u) != 0u;
}

fn motion_of(packed: u32) -> u32 {
    return packed & 0x00FFFFFFu;
}

fn lod_fade_of(packed: u32) -> u32 {
    return packed >> 24u;
}

fn lod_level_of(packed: u32) -> i32 {
    return i32(packed >> 28u) - 1;
}


@group(0) @binding(0)
var<uniform> camera: CameraUniforms;

@group(0) @binding(1)
var<uniform> lighting: LightingUniforms;

@group(0) @binding(2)
var t_skybox: texture_cube<f32>;

@group(0) @binding(4)
var t_refl_cube: texture_cube_array<f32>;

// Binding 6 is `forward::shadow_caster`'s, as is group 3's binding 3.
@group(0) @binding(7)
var<storage, read> local_lights: array<LocalLight>;
@group(0) @binding(8)
var<storage, read> cluster_ranges: array<vec2<u32>>;
@group(0) @binding(9)
var<storage, read> cluster_lights: array<u32>;

@group(0) @binding(10)
var<storage, read> decals: array<Decal>;
@group(0) @binding(11)
var t_decal_color: texture_2d_array<f32>;
@group(0) @binding(12)
var t_decal_data: texture_2d_array<f32>;
@group(0) @binding(13)
var s_decal: sampler;

@group(0) @binding(14)
var t_lightmaps: texture_2d_array<f32>;
// Their direction pages (same layers, UVs): RGB the dominant incoming direction scaled by its
// directionality, A its lamp share (`decode_lightmap_direction`); a 1x1 zero page, never
// read, when not baked.
@group(0) @binding(16)
var t_lightmap_dirs: texture_2d_array<f32>;
@group(0) @binding(17)
var t_fog_volume: texture_3d<f32>;
@group(0) @binding(18)
var s_linear_clamp: sampler;
@group(0) @binding(19)
var t_lightmap_masks: texture_2d_array<f32>;

@group(3) @binding(0)
var<uniform> draw: DrawUniforms;

@group(3) @binding(1)
var<storage, read> bones: array<mat4x4<f32>>;

@group(3) @binding(2)
var<storage, read> instances: array<InstanceData>;

@group(3) @binding(6)
var<storage, read> objects: array<ObjectData>;

fn instance_of(instance: u32) -> InstanceData {
    if (draw.clumps != 0u) {
        let shared_by_all = draw.clump_shared;
        return InstanceData(shared_by_all.x, shared_by_all.y, shared_by_all.z, shared_by_all.w);
    }
    return instances[instance];
}

fn clump_at(instance: u32) -> grass::Clump {
    let words = array(instances[instance * 2u], instances[instance * 2u + 1u]);
    let place = vec4<u32>(words[0].object, words[0].reflection_probe, words[0].proxy_volume, words[0].motion);
    let ground = vec4<u32>(words[1].object, words[1].reflection_probe, words[1].proxy_volume, words[1].motion);
    return grass::unpacked(place, ground);
}

fn clump_distance(clump: grass::Clump) -> f32 {
    let origin = objects[draw.clump_shared.x].model_matrix[3].xyz;
    return distance(camera.camera_pos, origin + clump.foot);
}

fn clump_placed(instance: u32) -> mat4x4<f32> {
    let clump = clump_at(instance);
    return grass::placement(clump, clump_distance(clump), draw.clump_thin);
}

@group(3) @binding(7)
var<storage, read> particle_slots: array<vec2<u32>>;
@group(3) @binding(8)
var<storage, read> particle_curves: array<vec4<f32>>;

fn particle_placed(nth: u32) -> mat4x4<f32> {
    let at = particle_slots[nth].y * particle_mesh::WORDS;
    let words = array(instances[at], instances[at + 1u], instances[at + 3u], instances[at + 4u]);
    let life = particle_mesh::curve_at(bitcast<f32>(words[1].motion), bitcast<f32>(words[0].motion));
    let i = u32(life.x);
    let grown = mix(particle_curves[i].x, particle_curves[i + 1u].x, life.y);
    let local = bitcast<vec3<f32>>(vec3<u32>(words[0].object, words[0].reflection_probe, words[0].proxy_volume));
    return particle_mesh::placement(
        (objects[draw.clump_shared.x].model_matrix * vec4<f32>(local, 1.0)).xyz,
        max(bitcast<f32>(words[2].object) * grown, 0.0),
        bitcast<f32>(words[2].reflection_probe),
        words[3].object,
        draw.clump_thin,
    );
}

@group(3) @binding(5)
var<storage, read> proxy_volumes: array<vec4<f32>>;

@group(3) @binding(4)
var<storage, read> materials: array<MaterialData>;

// Indexed by the draw's uniform, so its flags are uniform per draw.
fn material() -> MaterialData {
    return materials[draw.material];
}

fn vertex_color(color: vec4<f32>) -> vec4<f32> {
    return select(vec4<f32>(1.0), color, materials[draw.material].vertex_colors == 1u);
}

fn vertex_to_world(model: VertexInput, instance: u32) -> mat4x4<f32> {
    if (draw.clumps == CLUMPS) {
        return objects[draw.clump_shared.x].model_matrix * clump_placed(instance);
    }
    if (draw.clumps == PARTICLES) {
        return particle_placed(instance);
    }
    let joints = model.joint_indices + vec4<u32>(draw.bone_base);
    let bone_transform = blend_joints(
        bones[joints.x], bones[joints.y], bones[joints.z], bones[joints.w],
        model.joint_weights,
    );
    return draw.model_matrix * objects[instance_of(instance).object].model_matrix * bone_transform;
}

// The cofactor is the inverse-transpose times det; `sign(det)` keeps a mirrored placement's
// normals outward.
fn normal_to_world(to_world: mat4x4<f32>, normal: vec3<f32>) -> vec3<f32> {
    let c0 = to_world[0].xyz;
    let c1 = to_world[1].xyz;
    let c2 = to_world[2].xyz;
    let cofactor = mat3x3<f32>(cross(c1, c2), cross(c2, c0), cross(c0, c1));
    let det = dot(c0, cross(c1, c2));
    return normalize(cofactor * normal) * select(1.0, -1.0, det < 0.0);
}

fn tangent_to_world(to_world: mat4x4<f32>, tangent: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    let along = (to_world * vec4<f32>(tangent, 0.0)).xyz;
    let ortho = along - normal * dot(normal, along);
    return normalize(select(ortho, along, dot(ortho, ortho) < 1e-12));
}

fn vertex_to_world_prev(model: VertexInput, instance: u32) -> mat4x4<f32> {
    let motion = motion_of(instance_of(instance).motion);
    if (motion == 0u) {
        return vertex_to_world(model, instance);
    }
    if (draw.clumps == CLUMPS) {
        return bones[motion] * clump_placed(instance);
    }
    let prev_base = select(0u, motion + 1u, draw.bone_base != 0u);
    let joints = model.joint_indices + vec4<u32>(prev_base);
    let bone_transform = blend_joints(
        bones[joints.x], bones[joints.y], bones[joints.z], bones[joints.w],
        model.joint_weights,
    );
    return draw.model_matrix * bones[motion] * bone_transform;
}

@group(1) @binding(0)
var t_diffuse: texture_2d<f32>;
@group(1) @binding(1)
var s_diffuse: sampler;
@group(1) @binding(2)
var t_metallic: texture_2d<f32>;
@group(1) @binding(3)
var t_roughness: texture_2d<f32>;
@group(1) @binding(4)
var t_normal: texture_2d<f32>;
@group(1) @binding(5)
var t_emissive: texture_2d<f32>;
@group(1) @binding(18)
var s_metallic: sampler;
@group(1) @binding(19)
var s_roughness: sampler;
@group(1) @binding(20)
var s_normal: sampler;
@group(1) @binding(21)
var s_emissive: sampler;
@group(1) @binding(15)
var t_detail: texture_2d<f32>;
@group(1) @binding(31)
var s_detail: sampler;
@group(1) @binding(14)
var t_occlusion: texture_2d<f32>;
@group(1) @binding(30)
var s_occlusion: sampler;
@group(1) @binding(13)
var t_specular: texture_2d<f32>;
@group(1) @binding(29)
var s_specular: sampler;
@group(1) @binding(12)
var t_height: texture_2d<f32>;
@group(1) @binding(28)
var s_height: sampler;
@group(1) @binding(11)
var t_detail_mask: texture_2d<f32>;
@group(1) @binding(27)
var s_detail_mask: sampler;
@group(1) @binding(10)
var t_specular_color: texture_2d<f32>;
@group(1) @binding(26)
var s_specular_color: sampler;

@group(2) @binding(0)
var<uniform> shadow: ShadowCascades;
@group(2) @binding(1)
var t_shadow: texture_depth_2d_array;
@group(2) @binding(2)
var s_shadow: sampler_comparison;
@group(2) @binding(3)
var t_ao: texture_2d<f32>;
@group(2) @binding(4)
var t_shadow_atlas: texture_depth_2d;
@group(2) @binding(5)
var<storage, read> shadow_tiles: array<ShadowTile>;
// The opaque copy, alpha the eye distance; in an opaque pass, SSIL's bounce
// (`camera.ssil.x`).
@group(2) @binding(6)
var t_opaque: texture_2d<f32>;
@group(2) @binding(7)
var s_opaque: sampler;
// Or the cache's light and way.
@group(2) @binding(8)
var t_ssr_rays: texture_2d_array<f32>;
