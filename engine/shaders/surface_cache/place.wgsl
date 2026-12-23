// The surface cache's patches placed: one pixel of each tile asks for the patch it lies on, one
// asker a patch wins, and an asker whose patch is not held takes a slot, the longest unseen
// first. Every list keeps its order (`hiz::scan`), so the same frames place the same patches.

#import depth
#import hiz::scan::{scan, CHUNK, PER_LANE}
#import lighting::screen_space::{load_depth, normal_at, world_at}
#import surface_cache::cache::{cache, entry_of, Key, key_at, NONE, Patch, t_depth, view}

struct Candidate {
    position: vec3<f32>,
    // `NONE` when it asks for nothing, and once another asker or a held patch answers it.
    entry: u32,
    normal: vec3<f32>,
    side: u32,
};

// A slot's age class: how many frames unseen, or `FREE`.
const CLASSES: u32 = 256u;
const FREE: u32 = 255u;

struct Counts {
    // Patches held once this frame's are placed: read back first.
    live: u32,
    granted: u32,
    // The youngest class reused, and how many slots are older.
    cut: u32,
    older: u32,
    ages: array<atomic<u32>, 256>,
};

// By table entry, a slot + 1.
@group(1) @binding(0) var<storage, read_write> entries: array<u32>;
@group(1) @binding(1) var<storage, read_write> patches: array<Patch>;
// By table entry: the candidates less the winner's index. Cleared each frame.
@group(1) @binding(2) var<storage, read_write> claims: array<atomic<u32>>;
@group(1) @binding(3) var<storage, read_write> candidates: array<Candidate>;
// Before each chunk: of the candidates (x), then of the slots (x older than the cut, y at it).
@group(1) @binding(4) var<storage, read_write> chunks: array<vec2<u32>>;
// The slots given out, in order.
@group(1) @binding(5) var<storage, read_write> given: array<u32>;
// Cleared each frame.
@group(1) @binding(6) var<storage, read_write> counts: Counts;

fn candidate_count() -> u32 {
    return cache.grid.x * cache.grid.y;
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
    let n = normal_at(t_depth, v, px, world, 1);
    if (dot(n, n) == 0.0) {
        return;
    }
    let at = world - cache.origin.xyz;
    let key = key_at(at, n);
    let entry = entry_of(key);
    if (entry == NONE) {
        return;
    }
    candidates[i] = Candidate(at, entry, n, key.side);
    atomicMax(&claims[entry], candidate_count() - i);
}

fn holds(entry: u32, key: Key) -> bool {
    let held = entries[entry];
    if (held == 0u) {
        return false;
    }
    let at = held - 1u;
    return patches[at].seen != 0u && patches[at].side == key.side && all(patches[at].cell == key.cell);
}

// Whether candidate `i` won its patch and must take a slot; one held is seen again.
fn settle(i: u32) -> bool {
    if (i >= candidate_count()) {
        return false;
    }
    let c = candidates[i];
    if (c.entry == NONE) {
        return false;
    }
    let won = atomicLoad(&claims[c.entry]) == candidate_count() - i;
    let held = won && holds(c.entry, key_at(c.position, c.normal));
    if (held) {
        patches[entries[c.entry] - 1u].seen = cache.frame;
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
    let seen = patches[slot].seen;
    let age = cache.frame - seen;
    if (seen == 0u || age > cache.keep) {
        return FREE;
    }
    return min(age, FREE - 1u);
}

@compute @workgroup_size(64)
fn cs_age(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x < arrayLength(&patches)) {
        atomicAdd(&counts.ages[class_of(id.x)], 1u);
    }
}

// Lays the candidates' chunks end to end, then cuts the ages where the asked slots are met. A
// slot seen this frame (class 0) is never reused: past the rest, an asker goes without.
@compute @workgroup_size(1)
fn cs_plan() {
    var wanted = 0u;
    for (var c = 0u; c < candidate_chunks(); c++) {
        let own = chunks[c].x;
        chunks[c].x = wanted;
        wanted += own;
    }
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
    let free = atomicLoad(&counts.ages[FREE]);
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
        }
        at += mine;
    }
}

fn asks(i: u32) -> bool {
    return i < candidate_count() && candidates[i].entry != NONE;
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
            let key = key_at(c.position, c.normal);
            let slot = given[rank];
            patches[slot] = Patch(c.position, cache.frame, c.normal, 0u, key.cell, key.side, array<vec4<f32>, 3>());
            entries[c.entry] = slot + 1u;
        }
        rank += 1u;
    }
}
