#define_import_path surface_cache::held

// The patches a ray finds.

#import surface_cache::cache::cache
#import surface_cache::fit::{fits, level}
#import surface_cache::patch::{alive, belongs, CHAIN, Patch}
#import surface_cache::rings::{entry_of, Key, key_in, NONE}

// The patches as this frame's rays found them; for a reflection's, as they left them.
@group(1) @binding(2) var<storage, read> before: array<Patch>;
@group(1) @binding(3) var<storage, read> entries: array<u32>;

// Whether a patch is found in its cell still.
fn holds(slot: u32) -> bool {
    let key = Key(before[slot].cell, before[slot].side);
    let entry = entry_of(key);
    if (entry == NONE) {
        return false;
    }
    var held = entries[entry];
    for (var i = 0u; i < CHAIN && held != 0u && held != slot + 1u; i++) {
        if (!belongs(before[held - 1u], key)) {
            return false;
        }
        held = before[held - 1u].next;
    }
    return held == slot + 1u;
}

struct Held {
    // Its slot + 1, 0 for none.
    slot: u32,
    share: f32,
};

fn held_at(ring: u32, at: vec3<f32>, n: vec3<f32>) -> Held {
    if (ring >= cache.rings) {
        return Held(0u, 0.0);
    }
    return held_in(key_in(ring, at, n), at, n);
}

// Of `key`'s, the one that lights `at` best.
fn held_in(key: Key, at: vec3<f32>, n: vec3<f32>) -> Held {
    var best = Held(0u, 0.0);
    let entry = entry_of(key);
    if (entry == NONE) {
        return best;
    }
    var held = entries[entry];
    var most = 0.0;
    for (var i = 0u; i < CHAIN && held != 0u; i++) {
        let p = before[held - 1u];
        if (!belongs(p, key)) {
            break;
        }
        let own = fits(p, at, n);
        if (alive(p) && own * level(p, at, n) > most) {
            most = own * level(p, at, n);
            best = Held(held, own);
        }
        held = p.next;
    }
    return best;
}
