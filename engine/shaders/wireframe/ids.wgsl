enable primitive_index;
// The wireframe's ID pass (`passes::wireframe`).
//
// Draws every solid the camera drew, from the same mesh, instance, per-draw uniform and bone
// palette, into a two-channel integer target: which instance (plus one; zero is nothing) and
// which of its triangles. A camera stack's cameras write into the one target, so the instance
// carries the camera's place in the stack above bit 24 (an instance index stays below it).
// Vertices are placed by the forward pass's own `vertex_to_world`, so
// the lines agree with the surface about where it is, how it is posed and which LOD it shows;
// a surface shader's vertex blocks are not run. `lines.wgsl` draws a line where the ID changes.
// No material is read: a cutout's clipped texels keep their triangles' lines.

#import forward::bindings::{camera, vertex_to_world}
#import forward::vertex::bare

struct IdVertex {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) @interpolate(flat) instance: u32,
};

@vertex
fn vs_ids(@location(0) position: vec3<f32>, @builtin(vertex_index) index: u32, @builtin(instance_index) instance: u32) -> IdVertex {
    var out: IdVertex;
    let world = vertex_to_world(bare(position, index), instance) * vec4<f32>(position, 1.0);
    out.clip_position = camera.view_proj * world;
    out.instance = instance + (u32(camera.stack.x) << 24u);
    return out;
}

@fragment
fn fs_ids(in: IdVertex, @builtin(primitive_index) triangle: u32) -> @location(0) vec2<u32> {
    return vec2<u32>(in.instance + 1u, triangle);
}
