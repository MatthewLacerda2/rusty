// The surface cache's patches placed: a pixel of each tile asks for the one it lies on, then last
// frame's rays for those they missed. One asker each wins, and where none is held takes a slot:
// a pixel the longest unseen, a ray only a free one. Every list keeps its order (`hiz::scan`),
// so the same frames place the same patches.

#import depth
#import hiz::scan::{scan, CHUNK, PER_LANE}
#import lighting::screen_space::{load_depth, world_at}
#import surface_cache::cache::{cache, t_depth, view}
#import surface_cache::inherit::{entries, inherited}
#import surface_cache::patch::{alive, answers, kept, Landed, Patch, rays_of}
#import surface_cache::rings::{entry_of, Key, key_in, NONE, ring_at, ring_of, RINGS, share_of}
#import surface_cache::steady::steady_normal

struct Candidate {
    position: vec3<f32>,
    // `NONE` once it asks for nothing.
    entry: u32,
    normal: vec3<f32>,
    side: u32,
};

fn key_of(c: Candidate) -> Key {
    return key_in(ring_of(c.side), c.position, c.normal);
}

// Age classes: frames unseen, from `UNSEEN` those only rays met.
const CLASSES: u32 = 256u;
const FREE: u32 = 255u;
const UNSEEN: u32 = 241u;

struct Counts {
    // Read back: the patches held, and their rays.
    live: u32,
    rays: atomic<u32>,
    granted: u32,
    // The youngest class reused, and how many slots are older.
    cut: u32,
    older: u32,
    ages: array<atomic<u32>, 256>,
};

@group(1) @binding(1) var<storage, read_write> patches: array<Patch>;
// By entry: the candidates less the winner's index. Cleared each frame.
@group(1) @binding(2) var<storage, read_write> claims: array<atomic<u32>>;
@group(1) @binding(3) var<storage, read_write> candidates: array<Candidate>;
// Before each chunk: candidates (x), then slots (x older than the cut, y at it).
@group(1) @binding(4) var<storage, read_write> chunks: array<vec2<u32>>;
// In order.
@group(1) @binding(5) var<storage, read_write> given: array<u32>;
// Cleared each frame.
@group(1) @binding(6) var<storage, read_write> counts: Counts;
@group(1) @binding(7) var<storage, read_write> landed: array<Landed>;

fn pixels() -> u32 {
    return cache.grid.x * cache.grid.y;
}

// The rays' candidates start a chunk of their own.
fn pixel_chunks() -> u32 {
    return (pixels() + CHUNK - 1u) / CHUNK;
}

fn candidate_count() -> u32 {
    return pixel_chunks() * CHUNK + arrayLength(&patches);
}

fn by_ray(i: u32) -> bool {
    return i >= pixel_chunks() * CHUNK;
}

fn candidate_chunks() -> u32 {
    return (candidate_count() + CHUNK - 1u) / CHUNK;
}

@compute @workgroup_size(8, 8)
fn cs_ask(@builtin(global_invocation_id) id: vec3<u32>) {
    if (any(id.xy >= cache.grid.xy)) {
        return;
    }
    let i = id.y * cache.grid.x + id.x;
    candidates[i].entry = NONE;
    let tile = cache.grid.z;
    let within = vec2<u32>(cache.grid.w % tile, cache.grid.w / tile);
    let last = vec2<i32>(textureDimensions(t_depth)) - 1;
    let px = min(vec2<i32>(id.xy * tile + within), last);
    let d = load_depth(t_depth, px);
    if (depth::is_sky(d)) {
        return;
    }
    let v = view();
    let world = world_at(t_depth, v, px, d);
    let n = steady_normal(px);
    if (dot(n, n) == 0.0) {
        return;
    }
    let at = world - cache.origin.xyz;
    var ring = ring_at(at);
    // In a band, for it and the next by turns.
    let turn = (id.x + id.y + cache.frame / (tile * tile)) & 1u;
    let share = share_of(ring, at);
    if (share < 1.0 && ring + 1u < RINGS) {
        ring += turn;
    }
    let key = key_in(ring, at, n);
    let entry = entry_of(key);
    if (entry == NONE) {
        return;
    }
    candidates[i] = Candidate(at, entry, n, key.side);
    atomicMax(&claims[entry], candidate_count() - i);
}

// By slot.
@compute @workgroup_size(64)
fn cs_land(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&patches)) {
        return;
    }
    patches[id.x].met = max(patches[id.x].met, atomicLoad(&landed[id.x].met));
    let i = pixel_chunks() * CHUNK + id.x;
    candidates[i].entry = NONE;
    let at = landed[id.x].position;
    let n = landed[id.x].normal;
    if (dot(n, n) == 0.0) {
        return;
    }
    let key = key_in(landed[id.x].ring, at, n);
    let entry = entry_of(key);
    if (entry == NONE) {
        return;
    }
    candidates[i] = Candidate(at, entry, n, key.side);
    atomicMax(&claims[entry], candidate_count() - i);
}

fn holds(entry: u32, key: Key) -> bool {
    let held = entries[entry];
    return held != 0u && answers(patches[held - 1u], key);
}

fn real(i: u32) -> bool {
    return i < pixels() || (by_ray(i) && i < candidate_count());
}

// Whether candidate `i` must take a slot.
fn settle(i: u32) -> bool {
    if (!real(i)) {
        return false;
    }
    let c = candidates[i];
    if (c.entry == NONE) {
        return false;
    }
    let won = atomicLoad(&claims[c.entry]) == candidate_count() - i;
    let held = won && holds(c.entry, key_of(c));
    if (held && !by_ray(i)) {
        let slot = entries[c.entry] - 1u;
        // A ray may have made it in a corner.
        if (patches[slot].seen == 0u) {
            patches[slot].position = c.position;
            patches[slot].normal = c.normal;
        }
        patches[slot].seen = cache.frame;
    }
    if (!won || held) {
        candidates[i].entry = NONE;
        return false;
    }
    return true;
}

@compute @workgroup_size(64)
fn cs_settle(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let chunk = group.x;
    let first = chunk * CHUNK + lane * PER_LANE;
    var own = 0u;
    for (var k = 0u; k < PER_LANE; k++) {
        own += u32(settle(first + k));
    }
    let sums = scan(lane, vec2<u32>(own, 0u));
    if (lane == 0u && chunk < candidate_chunks()) {
        chunks[chunk] = sums.all;
    }
}

fn class_of(slot: u32) -> u32 {
    let entry = entry_of(Key(patches[slot].cell, patches[slot].side));
    if (entry == NONE || entries[entry] != slot + 1u) {
        return FREE;
    }
    let seen = patches[slot].seen;
    if (kept(seen)) {
        return min(cache.frame - seen, UNSEEN - 1u);
    }
    if (!alive(patches[slot])) {
        return FREE;
    }
    return UNSEEN + (cache.frame - patches[slot].met) * (FREE - UNSEEN) / (cache.keep + 1u);
}

fn traced(p: Patch) -> u32 {
    let rays = rays_of(p);
    return rays + u32(rays > 0u);
}

@compute @workgroup_size(64)
fn cs_age(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x < arrayLength(&patches)) {
        let age = class_of(id.x);
        atomicAdd(&counts.ages[age], 1u);
        if (age != FREE) {
            atomicAdd(&counts.rays, traced(patches[id.x]));
        }
    }
}

// Lays the candidates' chunks end to end, then cuts the ages where the asked slots are met. A
// slot seen this frame (class 0) is never reused: past the rest, a pixel goes without.
@compute @workgroup_size(1)
fn cs_plan() {
    var wanted = 0u;
    var first = 0u;
    for (var c = 0u; c < candidate_chunks(); c++) {
        let own = chunks[c].x;
        chunks[c].x = wanted;
        wanted += own;
        if (c + 1u == pixel_chunks()) {
            first = wanted;
        }
    }
    let free = atomicLoad(&counts.ages[FREE]);
    wanted = first + min(wanted - first, free - min(free, first));
    var older = 0u;
    var cut = FREE;
    while (cut > 0u) {
        let here = atomicLoad(&counts.ages[cut]);
        if (older + here >= wanted) {
            break;
        }
        older += here;
        cut -= 1u;
    }
    let granted = select(wanted, older, cut == 0u);
    counts.granted = granted;
    counts.cut = cut;
    counts.older = older;
    counts.live = arrayLength(&patches) - (free - min(free, granted));
}

fn reusable(slot: u32) -> vec2<u32> {
    if (slot >= arrayLength(&patches)) {
        return vec2<u32>(0u);
    }
    let age = class_of(slot);
    return vec2<u32>(u32(age > counts.cut), u32(age == counts.cut));
}

@compute @workgroup_size(64)
fn cs_count_slots(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let first = group.x * CHUNK + lane * PER_LANE;
    var own = vec2<u32>(0u);
    for (var k = 0u; k < PER_LANE; k++) {
        own += reusable(first + k);
    }
    let sums = scan(lane, own);
    if (lane == 0u) {
        chunks[candidate_chunks() + group.x] = sums.all;
    }
}

@compute @workgroup_size(1)
fn cs_order_slots() {
    var before = vec2<u32>(0u);
    let slots = (arrayLength(&patches) + CHUNK - 1u) / CHUNK;
    for (var c = 0u; c < slots; c++) {
        let own = chunks[candidate_chunks() + c];
        chunks[candidate_chunks() + c] = before;
        before += own;
    }
}

@compute @workgroup_size(64)
fn cs_give(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let first = group.x * CHUNK + lane * PER_LANE;
    var own = vec2<u32>(0u);
    for (var k = 0u; k < PER_LANE; k++) {
        own += reusable(first + k);
    }
    let sums = scan(lane, own);
    var at = chunks[candidate_chunks() + group.x] + sums.before;
    for (var k = 0u; k < PER_LANE; k++) {
        let mine = reusable(first + k);
        let rank = select(counts.older + at.y, at.x, mine.x == 1u);
        if (mine.x + mine.y > 0u && rank < counts.granted) {
            given[rank] = first + k;
            if (class_of(first + k) != FREE) {
                atomicSub(&counts.rays, traced(patches[first + k]));
            }
        }
        at += mine;
    }
}

fn asks(i: u32) -> bool {
    return real(i) && candidates[i].entry != NONE;
}

@compute @workgroup_size(64)
fn cs_make(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    let chunk = group.x;
    let first = chunk * CHUNK + lane * PER_LANE;
    var own = 0u;
    for (var k = 0u; k < PER_LANE; k++) {
        own += u32(asks(first + k));
    }
    let sums = scan(lane, vec2<u32>(own, 0u));
    if (chunk >= candidate_chunks()) {
        return;
    }
    var rank = chunks[chunk].x + sums.before.x;
    for (var k = 0u; k < PER_LANE; k++) {
        if (!asks(first + k)) {
            continue;
        }
        if (rank < counts.granted) {
            let c = candidates[first + k];
            let key = key_of(c);
            let slot = given[rank];
            var p = inherited(c.position, c.normal, ring_of(key.side));
            p.position = c.position;
            p.normal = c.normal;
            p.cell = key.cell;
            p.side = key.side;
            if (by_ray(first + k)) {
                p.met = cache.frame;
            } else {
                p.seen = cache.frame;
            }
            atomicAdd(&counts.rays, traced(p));
            patches[slot] = p;
            entries[c.entry] = slot + 1u;
        }
        rank += 1u;
    }
}
