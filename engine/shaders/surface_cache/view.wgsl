// The `"SurfaceCache"` view mode: each opaque pixel shows the light its patch keeps, as a white
// surface would send it back, every other cell a little darker so the patches show. A pixel on
// no patch keeps what the forward pass wrote (`forward/view_modes/surface_cache.wgsl`).

#import depth
#import fullscreen
#import lighting::screen_space::{load_depth, world_at}
#import surface_cache::cache::{cache, t_depth, view}
#import surface_cache::fit::level
#import surface_cache::patch::{alive, belongs, CHAIN, Patch, shown}
#import surface_cache::rings::{entry_of, key_at, NONE}
#import surface_cache::steady::steady_normal

@group(1) @binding(0) var<storage, read> entries: array<u32>;
@group(1) @binding(1) var<storage, read> patches: array<Patch>;

const CHECKER: f32 = 0.8;

@vertex
fn vs_fullscreen(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen::triangle(i);
}

@fragment
fn fs_view(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(frag.xy);
    let d = load_depth(t_depth, px);
    if (depth::is_sky(d)) {
        discard;
    }
    let v = view();
    let world = world_at(t_depth, v, px, d);
    let n = steady_normal(px);
    let key = key_at(world - cache.origin.xyz, n);
    let entry = entry_of(key);
    if (dot(n, n) == 0.0 || entry == NONE) {
        discard;
    }
    var held = entries[entry];
    var best = 0.0;
    var light = vec3<f32>(0.0);
    for (var i = 0u; i < CHAIN && held != 0u; i++) {
        let p = patches[held - 1u];
        if (!belongs(p, key)) {
            break;
        }
        held = p.next;
        let own = level(p, world - cache.origin.xyz, n);
        if (alive(p) && own > best) {
            best = own;
            light = shown(p, n);
        }
    }
    if (best == 0.0) {
        discard;
    }
    let odd = (key.cell.x + key.cell.y + key.cell.z) & 1;
    return vec4<f32>(light * select(1.0, CHECKER, odd == 1), 1.0);
}
