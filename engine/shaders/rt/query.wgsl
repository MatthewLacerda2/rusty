enable wgpu_ray_query;
#define_import_path rt::query

// `rt::trace`'s walk done by the GPU's ray tracing hardware (`rays/hardware`). An instance's
// index is its place in its top, and its custom data its mesh's first triangle.

#import numeric::finite3
#import rt::tree::{rt_header, RT_NONE}

// `rays::hardware`'s `CASTS` and `SEEN`: the instances a shadow ray meets, and any other.
const RT_CASTS: u32 = 1u;
const RT_SEEN: u32 = 2u;

@group(3) @binding(6) var rt_statics: acceleration_structure;
@group(3) @binding(7) var rt_movers: acceleration_structure;

// A miss has `inst == RT_NONE`.
struct RtFound {
    t: f32,
    inst: u32,
    tri: u32,
    bary: vec2<f32>,
};

// What the hardware may be asked, unchecked in a release build (`rays::hardware::load_on`): a
// NaN, an infinity or an end before the start could lose the GPU. On the bits, as `finite3`.
fn rt_sound(o: vec3<f32>, d: vec3<f32>, t_max: f32) -> bool {
    return finite3(o) && finite3(d) && bitcast<u32>(t_max) <= 0x7f800000u;
}

// One query: a structure holds only what its materials draw, each triangle turned to the side
// it is drawn from (`rays/hardware/worn.rs`), so the hardware culls the rest by itself.
fn rt_query_in(top: acceleration_structure, first: u32, o: vec3<f32>, d: vec3<f32>, t_max: f32, any: bool) -> RtFound {
    if !rt_sound(o, d, t_max) {
        return RtFound(t_max, RT_NONE, RT_NONE, vec2<f32>(0.0));
    }
    let ends = select(RAY_FLAG_NONE, RAY_FLAG_TERMINATE_ON_FIRST_HIT, any);
    let meets = select(RT_SEEN, RT_CASTS, any);
    let flags = RAY_FLAG_FORCE_OPAQUE | RAY_FLAG_CULL_BACK_FACING;
    var query: ray_query;
    rayQueryInitialize(&query, top, RayDesc(flags | ends, meets, 0.0, t_max, o, d));
    while rayQueryProceed(&query) {}
    let hit = rayQueryGetCommittedIntersection(&query);
    if hit.kind == RAY_QUERY_INTERSECTION_NONE {
        return RtFound(t_max, RT_NONE, RT_NONE, vec2<f32>(0.0));
    }
    let tri = hit.instance_custom_data + hit.primitive_index;
    // The second geometry's triangles are turned: their last two corners changed places.
    let bary = select(hit.barycentrics, hit.barycentrics.yx, hit.geometry_index == 1u);
    return RtFound(hit.t, first + hit.instance_index, tri, bary);
}

fn rt_query(o: vec3<f32>, d: vec3<f32>, t_max: f32, any: bool) -> RtFound {
    var found = RtFound(t_max, RT_NONE, RT_NONE, vec2<f32>(0.0));
    if rt_header.top != RT_NONE {
        found = rt_query_in(rt_statics, 0u, o, d, t_max, any);
    }
    if rt_header.moving == RT_NONE || (any && found.inst != RT_NONE) {
        return found;
    }
    let mover = rt_query_in(rt_movers, rt_header.first, o, d, found.t, any);
    if mover.inst != RT_NONE {
        found = mover;
    }
    return found;
}
