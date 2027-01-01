// A mesh's vertex as the GPU holds it, and the one place it is decoded.

#define_import_path forward::vertex

// Mirrors `render::gpu::mesh`'s `POSITION` and `SURFACE`, which `render::gpu::mesh::pack`
// writes: change them together.
struct PackedVertex {
    @builtin(vertex_index) index: u32,
    @location(0) position: vec3<f32>,
    // Octahedral.
    @location(1) normal: vec2<f32>,
    // 0..1, 511 of 1023 the zero; `w` past a half is a handedness of 1.
    @location(2) tangent: vec4<f32>,
    @location(3) tex_coords: vec2<f32>,
    @location(4) lightmap_uv: vec2<f32>,
    @location(5) color: vec4<f32>,
};

struct VertexInput {
    position: vec3<f32>,
    normal: vec3<f32>,
    tex_coords: vec2<f32>,
    tangent: vec4<f32>,
    lightmap_uv: vec2<f32>,
    color: vec4<f32>,
    // Its place in the mesh, by which `skin::posed` finds its joints.
    index: u32,
};

fn unpacked(v: PackedVertex) -> VertexInput {
    let along = normalize(v.tangent.xyz * (1023.0 / 511.0) - 1.0);
    let tangent = vec4<f32>(along, select(-1.0, 1.0, v.tangent.w > 0.5));
    return VertexInput(v.position, octahedral(v.normal), v.tex_coords, tangent, v.lightmap_uv, v.color, v.index);
}

// For a pass that binds the positions alone.
fn bare(position: vec3<f32>, index: u32) -> VertexInput {
    return VertexInput(position, vec3<f32>(0.0, 1.0, 0.0), vec2<f32>(0.0), vec4<f32>(1.0, 0.0, 0.0, 1.0), vec2<f32>(0.0), vec4<f32>(1.0), index);
}

fn octahedral(e: vec2<f32>) -> vec3<f32> {
    let z = 1.0 - abs(e.x) - abs(e.y);
    let fold = max(-z, 0.0);
    return normalize(vec3<f32>(e - select(vec2<f32>(-fold), vec2<f32>(fold), e >= vec2<f32>(0.0)), z));
}
