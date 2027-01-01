// The selection outline's mask.
//
// Draws a solid the forward pass already drew, from the same mesh, instance,
// per-draw uniform, bone palette and material group, into a one-channel mask:
// 1 where the selection covers the view. Vertices are placed by the forward pass's
// own `vertex_to_world`, so the mask agrees with the solid about where it is, how it
// is posed and which LOD it shows; a surface shader's vertex blocks are not
// run (`passes::outline`). `outline/edge.wgsl` rings it.

#import forward::bindings::{camera, normal_to_world, vertex_color, vertex_to_world}
#import forward::cutout
#import forward::vertex::{PackedVertex, unpacked}

struct MaskVertex {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) tex_coords: vec2<f32>,
    // Where a world-mapped material reads its albedo.
    @location(1) world_position: vec3<f32>,
    @location(2) world_normal: vec3<f32>,
    @location(3) alpha: f32,
};

@vertex
fn vs_mask(packed: PackedVertex, @builtin(instance_index) instance: u32) -> MaskVertex {
    let model = unpacked(packed);
    var out: MaskVertex;
    let to_world = vertex_to_world(model, instance);
    let world = to_world * vec4<f32>(model.position, 1.0);
    out.clip_position = camera.view_proj * world;
    out.tex_coords = model.tex_coords;
    out.world_position = world.xyz;
    out.world_normal = normal_to_world(to_world, model.normal);
    out.alpha = vertex_color(model.color).a;
    return out;
}

// A cutout material's clipped texels are not the solid, so they stay out of the
// mask, as `fs_main` and `prepass_clip` clip them. Everything else covers it,
// translucent or not.
@fragment
fn fs_mask(in: MaskVertex) -> @location(0) vec4<f32> {
    cutout::clip(in.tex_coords, in.world_position, in.world_normal, in.alpha);
    return vec4<f32>(1.0);
}
