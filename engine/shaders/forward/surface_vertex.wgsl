// What a vertex-stage block moves (`shader.wgsl`'s `surface_vertex` hook). It sits apart from
// `shader.wgsl` for that file's size cap.

#define_import_path forward::surface_vertex

#import common::VertexInput
#import forward::bindings::{normal_to_world, tangent_to_world}

struct SurfaceVertex {
    position: vec3<f32>,
    normal: vec3<f32>,
    tangent: vec3<f32>,
    // Where the object's own origin stands in the world, as the vertex's joints carry it.
    origin: vec3<f32>,
};

fn world_vertex(model: VertexInput, to_world: mat4x4<f32>, world_pos: vec4<f32>) -> SurfaceVertex {
    let normal = normal_to_world(to_world, model.normal);
    return SurfaceVertex(world_pos.xyz, normal, tangent_to_world(to_world, model.tangent.xyz, normal), to_world[3].xyz);
}
