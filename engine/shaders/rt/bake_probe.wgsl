// `render::rays::bake`'s tests: traces given rays through `rt::bake` and writes what each hit.

#import rt::bake::{bake_closest, bake_hidden, bake_shaded, bake_triangle_of, BAKE_LAMPLESS, BAKE_NONE}
#import rt::bake_pane::pane_filtered

struct ProbeRay {
    origin: vec4<f32>,
    dir: vec4<f32>,
};

// `tri` is `BAKE_NONE` for a miss.
struct ProbeHit {
    t: f32,
    tri: u32,
    blocked: u32,
    hidden: u32,
    // Of red light, past the panes.
    left: f32,
};

@group(0) @binding(0) var<storage, read> rays: array<ProbeRay>;
@group(0) @binding(1) var<storage, read_write> hits: array<ProbeHit>;

// `origin.w` is `t_min`, `dir.w` `t_max`.
@compute @workgroup_size(64)
fn cs_rays(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= arrayLength(&rays) {
        return;
    }
    let r = rays[i];
    let o = r.origin.xyz;
    let d = r.dir.xyz;
    let lo = r.origin.w;
    let hi = r.dir.w;
    let hit = bake_closest(o, d, lo, hi);
    var tri = BAKE_NONE;
    if hit.at != BAKE_NONE {
        tri = bake_triangle_of(hit);
    }
    let blocked = u32(bake_shaded(BAKE_LAMPLESS, o, d, lo, hi));
    let hidden = u32(bake_hidden(o, d, lo, hi));
    hits[i] = ProbeHit(hit.t, tri, blocked, hidden, pane_filtered(o, d, lo, hi).x);
}
