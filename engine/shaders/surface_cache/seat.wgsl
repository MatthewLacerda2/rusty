#define_import_path surface_cache::seat

// Where a surface that asks for a patch gets one: a cell's side holds one for each surface there.

#import surface_cache::cache::cache
#import surface_cache::fit::{fits, suits}
#import surface_cache::inherit::{entries, inherited}
#import surface_cache::patch::{alive, belongs, CHAIN, kept, Landed, Patch}
#import surface_cache::rings::{Key, key_in, NONE, ring_of}
#import surface_cache::walls::UNTRACED

@group(1) @binding(1) var<storage, read_write> patches: array<Patch>;
@group(1) @binding(7) var<storage, read_write> landed: array<Landed>;

struct Candidate {
    position: vec3<f32>,
    // `NONE` once it asks for nothing.
    entry: u32,
    normal: vec3<f32>,
    side: u32,
};

// `Landed::ring` of a slot given away this frame, from `cs_give` to the next `cs_land`.
const GIVEN: u32 = 0xffffffffu;

fn key_of(c: Candidate) -> Key {
    return key_in(ring_of(c.side), c.position, c.normal);
}

// The slot of the patch that lies on the surface at `at`, `NONE` without.
fn suited(entry: u32, key: Key, at: vec3<f32>, n: vec3<f32>) -> u32 {
    var held = entries[entry];
    for (var i = 0u; i < CHAIN && held != 0u; i++) {
        let p = patches[held - 1u];
        if (!belongs(p, key)) {
            break;
        }
        if (alive(p) && suits(p, at, n)) {
            return held - 1u;
        }
        held = p.next;
    }
    return NONE;
}

// Two of a tile's whole turns, in which every surface in view is seen again: past them a full cell
// gives the place of a patch neither seen nor met, as a moving thing leaves behind.
const STALE: u32 = 128u;

fn made(c: Candidate, ray: bool, next: u32) -> Patch {
    let key = key_of(c);
    var p = inherited(c.position, c.normal, ring_of(key.side));
    p.position = c.position;
    p.normal = c.normal;
    p.cell = key.cell;
    p.side = key.side;
    p.next = next;
    p.walls = vec4<u32>(UNTRACED);
    if (ray) {
        p.met = cache.frame;
    } else {
        p.seen = cache.frame;
    }
    return p;
}

// The cell's first patch, for a new one to link to, the chain cut where a slot is given away or
// went to another cell: it may be the new one's own, and the chain would close on itself. Only a
// cell's one winner walks its chain, and a slot given away is not read, as it is being written.
fn joined(entry: u32, key: Key) -> u32 {
    let head = entries[entry];
    var held = head;
    var last = NONE;
    for (var i = 0u; i < CHAIN && held != 0u; i++) {
        let slot = held - 1u;
        if (landed[slot].ring == GIVEN || !belongs(patches[slot], key)) {
            break;
        }
        last = slot;
        held = patches[slot].next;
    }
    if (last == NONE) {
        return 0u;
    }
    if (held != 0u) {
        patches[last].next = 0u;
    }
    return head;
}

// Frames its light stands for at most as it comes into view: short of rest, and no noisier.
const IN_VIEW: f32 = 192.0;

// Seen at `frame`.
fn into_view(slot: u32, frame: u32) {
    if (kept(frame) && !kept(patches[slot].seen)) {
        patches[slot].variance.w = min(patches[slot].variance.w, IN_VIEW);
    }
    patches[slot].seen = max(patches[slot].seen, frame);
}

// The winner's: whether it takes a slot of its own.
fn placed(c: Candidate, ray: bool) -> bool {
    let key = key_of(c);
    var held = entries[c.entry];
    var oldest = NONE;
    var longest = STALE;
    for (var i = 0u; i < CHAIN; i++) {
        if (held == 0u) {
            return true;
        }
        let slot = held - 1u;
        let p = patches[slot];
        if (!belongs(p, key)) {
            return true;
        }
        if (alive(p)) {
            if (ray && fits(p, c.position, c.normal) > 0.0) {
                return false;
            }
            if (!ray && suits(p, c.position, c.normal)) {
                // A ray may have made it in a corner.
                if (p.seen == 0u) {
                    patches[slot].position = c.position;
                    patches[slot].normal = c.normal;
                    patches[slot].walls = vec4<u32>(UNTRACED);
                    // From here its old rays land elsewhere: no change of light.
                    patches[slot].brought = vec4<u32>(0u);
                    patches[slot].carried = vec4<f32>(0.0);
                    patches[slot].dimmer = vec2<u32>(0u);
                }
                into_view(slot, cache.frame);
                return false;
            }
        }
        let unseen = select(cache.frame - max(p.seen, p.met), NONE, !alive(p));
        if (unseen > longest && (!ray || !alive(p))) {
            oldest = slot;
            longest = unseen;
        }
        held = p.next;
    }
    if (oldest != NONE) {
        atomicStore(&landed[oldest].seen, 0u);
        patches[oldest] = made(c, ray, patches[oldest].next);
    }
    return false;
}
