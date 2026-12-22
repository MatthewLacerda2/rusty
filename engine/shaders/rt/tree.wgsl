#define_import_path rt::tree

// The ray-traced scene's buffers (`render::rays`), which `rt::trace` walks and `rt::query`
// reads beside the GPU's own structures. The structs mirror `rays::build::Node`,
// `rays::mesh::{Tri, TriUv}` and `rays::top::{Instance, Header}` byte for byte.

const RT_NONE: u32 = 0xffffffffu;
// On `RtInstance::runs`: the next instance is in the same top leaf.
const RT_MORE: u32 = 0x80000000u;
const RT_FRONT: u32 = 1u;
const RT_BACK: u32 = 2u;
const RT_RECORD_SHIFT: u32 = 2u;

// `moving`: `rays/moving.rs`' top, its instances from `first`.
struct RtHeader {
    top: u32,
    instances: u32,
    moving: u32,
    first: u32,
};

struct RtNode {
    lo: vec3<f32>,
    first: u32,
    hi: vec3<f32>,
    count: u32,
};

struct RtTri {
    a: vec3<f32>,
    run: u32,
    b: vec4<f32>,
    c: vec4<f32>,
};

// Per corner: UV0 in xy, the lightmap UV in zw.
struct RtTriUv {
    a: vec4<f32>,
    b: vec4<f32>,
    c: vec4<f32>,
};

struct RtInstance {
    row_x: vec4<f32>,
    row_y: vec4<f32>,
    row_z: vec4<f32>,
    root: u32,
    slot: u32,
    faces: u32,
    runs: u32,
};

@group(3) @binding(0) var<uniform> rt_header: RtHeader;
@group(3) @binding(1) var<storage, read> rt_nodes: array<RtNode>;
@group(3) @binding(2) var<storage, read> rt_tris: array<RtTri>;
@group(3) @binding(3) var<storage, read> rt_uvs: array<RtTriUv>;
@group(3) @binding(4) var<storage, read> rt_instances: array<RtInstance>;
@group(3) @binding(5) var<storage, read> rt_faces: array<u32>;
