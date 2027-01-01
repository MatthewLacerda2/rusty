// What poses a vertex: the draw's joints, and the joints and weights its mesh gives it.

#define_import_path forward::skin

#import common::blend_joints
#import forward::vertex::VertexInput

@group(3) @binding(1)
var<storage, read> bones: array<mat4x4<f32>>;

// Every skinned mesh's vertices (`render::gpu::mesh::skins`); row 0 is no mesh's.
@group(3) @binding(9)
var<storage, read> skins: array<vec4<u32>>;

struct Skin {
    joints: vec4<u32>,
    weights: vec4<f32>,
};

// A row of `render::gpu::mesh::skins`: four `u16` joints, four `unorm16` weights.
fn unpacked_skin(row: vec4<u32>) -> Skin {
    let joints = vec4<u32>(row.x & 0xffffu, row.x >> 16u, row.y & 0xffffu, row.y >> 16u);
    return Skin(joints, vec4<f32>(unpack2x16unorm(row.z), unpack2x16unorm(row.w)));
}

// A mesh with no rows (a base of 0) rides its joint 0 whole: the shared identity when unskinned.
fn posed(model: VertexInput, bone_base: u32, skin_base: u32) -> mat4x4<f32> {
    if (skin_base == 0u) {
        return bones[bone_base];
    }
    let skin = unpacked_skin(skins[skin_base + model.index]);
    let joints = skin.joints + vec4<u32>(bone_base);
    return blend_joints(bones[joints.x], bones[joints.y], bones[joints.z], bones[joints.w], skin.weights);
}
