#define_import_path surface_cache::inherit

// The light a new patch starts from: what the patches about it kept there, so that a
// surface changing ring goes on as it was and only sharpens, and a moving thing carries its light
// from cell to cell.

#import surface_cache::cache::cache
#import surface_cache::fit::{fits, level}
#import surface_cache::patch::{alive, belongs, CHAIN, Patch, trust, untraced}
#import surface_cache::rings::{cell_size, entry_of, Key, NONE, OFF_SURFACE, side_of, SIDES}

// As last frame's rays found them: this frame's are being made meanwhile.
@group(1) @binding(8) var<storage, read> before: array<Patch>;
// By entry, a slot + 1.
@group(1) @binding(0) var<storage, read_write> entries: array<u32>;

// The least weight that answers, of a whole one's 1.
const FOUND: f32 = 0.05;
// Frames its settled light stands for: its own rays then take over within a second.
const FRAMES: f32 = 32.0;
// And a neighbour's of its own ring, which lies elsewhere.
const BESIDE: f32 = 8.0;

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
fn from_ring(ring: u32, at: vec3<f32>, n: vec3<f32>, most: f32, found: ptr<function, f32>) -> Patch {
    let cell = at / cell_size(ring) + n * OFF_SURFACE - 0.5;
    let base = floor(cell);
    let f = cell - base;
    var p = Patch();
    var light = array<vec4<f32>, 3>();
    var recent = array<vec4<f32>, 3>();
    var bounce = array<vec4<f32>, 3>();
    var blended = 0.0;
    var all = 0.0;
    var near = 0.0;
    for (var i = 0u; i < 8u; i++) {
        let o = vec3<u32>(i & 1u, (i >> 1u) & 1u, i >> 2u);
        let key = Key(vec3<i32>(base) + vec3<i32>(o), ring * SIDES + side_of(n));
        let entry = entry_of(key);
        if (entry == NONE) {
            continue;
        }
        var held = entries[entry];
        let t = mix(1.0 - f, f, vec3<f32>(o));
        for (var k = 0u; k < CHAIN && held != 0u; k++) {
            var was = before[held - 1u];
            if (!belongs(was, key)) {
                break;
            }
            held = was.next;
            // Made last frame, it had not looked for walls yet, and a fast thing has no older.
            if (untraced(was)) {
                was.walls = vec4<u32>(0u);
            }
            if (!alive(was)) {
                continue;
            }
            let own = t.x * t.y * t.z * fits(was, at, n) * trust(was);
            let w = own * level(was, at, n);
            near += own;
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
    }
    *found = near;
    let by = 1.0 / max(all, 1e-6);
    p.light = scaled(light, by);
    p.recent = scaled(recent, by);
    p.bounce = scaled(bounce, by);
    p.variance = vec4<f32>(p.variance.rgb * by, min(p.variance.w * by, most));
    p.moved *= by;
    p.glowed *= by;
    p.bounce_recent *= by;
    p.bounce_variance *= by;
    p.bounce_frames = min(p.bounce_frames * by, most);
    p.blended = u32(blended * by);
    return p;
}

// Nothing where no ring holds the surface. The next coarser first, then the finer, and its own
// last: beside it, not over it.
fn inherited(at: vec3<f32>, n: vec3<f32>, ring: u32) -> Patch {
    for (var i = 1u; i <= cache.rings; i++) {
        let coarser = ring + i < cache.rings;
        let own = i == cache.rings;
        let from_r = select(select(cache.rings - 1u - i, ring + i, coarser), ring, own);
        var found = 0.0;
        var p = from_ring(from_r, at, n, select(FRAMES, BESIDE, own), &found);
        if (found > FOUND) {
            if (own) {
                // Told by them already.
                p.moved = vec3<f32>(0.0);
            }
            return p;
        }
    }
    return Patch();
}
