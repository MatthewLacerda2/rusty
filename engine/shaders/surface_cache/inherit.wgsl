#define_import_path surface_cache::inherit

// The light a new patch starts from: what the patches of another ring kept there, so that a
// surface changing ring goes on as it was and only sharpens.

#import surface_cache::patch::{answers, fits, Patch, trust}
#import surface_cache::rings::{cell_size, entry_of, Key, NONE, OFF_SURFACE, RINGS, side_of, SIDES}

// As last frame's rays found them: this frame's are being made meanwhile.
@group(1) @binding(8) var<storage, read> before: array<Patch>;
// By entry, a slot + 1.
@group(1) @binding(0) var<storage, read_write> entries: array<u32>;

// The least weight that answers, of a whole one's 1.
const FOUND: f32 = 0.05;
// Frames its settled light stands for: its own rays then take over within a second.
const FRAMES: f32 = 32.0;

fn mixed(to: ptr<function, array<vec4<f32>, 3>>, c: array<vec4<f32>, 3>, w: f32) {
    (*to)[0] += c[0] * w;
    (*to)[1] += c[1] * w;
    (*to)[2] += c[2] * w;
}

fn scaled(c: array<vec4<f32>, 3>, by: f32) -> array<vec4<f32>, 3> {
    return array<vec4<f32>, 3>(c[0] * by, c[1] * by, c[2] * by);
}

// Of the eight cells of `ring` around `at`. What says which rays to trace again is left out: they
// are numbered by patch.
fn from_ring(ring: u32, at: vec3<f32>, n: vec3<f32>, found: ptr<function, f32>) -> Patch {
    let cell = at / cell_size(ring) + n * OFF_SURFACE - 0.5;
    let base = floor(cell);
    let f = cell - base;
    var p = Patch();
    var light = array<vec4<f32>, 3>();
    var recent = array<vec4<f32>, 3>();
    var bounce = array<vec4<f32>, 3>();
    var blended = 0.0;
    var all = 0.0;
    for (var i = 0u; i < 8u; i++) {
        let o = vec3<u32>(i & 1u, (i >> 1u) & 1u, i >> 2u);
        let key = Key(vec3<i32>(base) + vec3<i32>(o), ring * SIDES + side_of(n));
        let entry = entry_of(key);
        if (entry == NONE) {
            continue;
        }
        let held = entries[entry];
        if (held == 0u || !answers(before[held - 1u], key)) {
            continue;
        }
        let was = before[held - 1u];
        let t = mix(1.0 - f, f, vec3<f32>(o));
        let w = t.x * t.y * t.z * fits(was, at, n) * trust(was);
        all += w;
        mixed(&light, was.light, w);
        mixed(&recent, was.recent, w);
        mixed(&bounce, was.bounce, w);
        p.variance += was.variance * w;
        p.moved += was.moved * w;
        p.glowed += was.glowed * w;
        p.bounce_recent += was.bounce_recent * w;
        p.bounce_variance += was.bounce_variance * w;
        p.bounce_frames += was.bounce_frames * w;
        blended += f32(was.blended) * w;
    }
    *found = all;
    let by = 1.0 / max(all, 1e-6);
    p.light = scaled(light, by);
    p.recent = scaled(recent, by);
    p.bounce = scaled(bounce, by);
    p.variance = vec4<f32>(p.variance.rgb * by, min(p.variance.w * by, FRAMES));
    p.moved *= by;
    p.glowed *= by;
    p.bounce_recent *= by;
    p.bounce_variance *= by;
    p.bounce_frames = min(p.bounce_frames * by, FRAMES);
    p.blended = u32(blended * by);
    return p;
}

// Nothing where no other ring holds the surface. The next coarser first, the finer last.
fn inherited(at: vec3<f32>, n: vec3<f32>, ring: u32) -> Patch {
    for (var i = 1u; i < RINGS; i++) {
        let coarser = ring + i < RINGS;
        let from_r = select(RINGS - 1u - i, ring + i, coarser);
        var found = 0.0;
        let p = from_ring(from_r, at, n, &found);
        if (found > FOUND) {
            return p;
        }
    }
    return Patch();
}
