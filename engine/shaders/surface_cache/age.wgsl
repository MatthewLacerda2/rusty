#define_import_path surface_cache::age

// How ready a slot is to be given away.

#import surface_cache::cache::cache
#import surface_cache::inherit::entries
#import surface_cache::patch::{alive, belongs, CHAIN, kept, Patch, rays_of, untraced}
#import surface_cache::rings::{entry_of, Key, NONE}
#import surface_cache::seat::patches
#import surface_cache::walls::WAYS

// Age classes: frames unseen, from `UNSEEN` those only rays met.
const CLASSES: u32 = 256u;
const FREE: u32 = 255u;
const UNSEEN: u32 = 241u;

fn own_class(p: Patch) -> u32 {
    if (kept(p.seen)) {
        return min(cache.frame - p.seen, UNSEEN - 1u);
    }
    if (!alive(p)) {
        return FREE;
    }
    return UNSEEN + (cache.frame - p.met) * (FREE - UNSEEN) / (cache.keep + 1u);
}

// As young as the youngest held through it, which would be lost with it.
fn class_of(slot: u32) -> u32 {
    let key = Key(patches[slot].cell, patches[slot].side);
    let entry = entry_of(key);
    if (entry == NONE) {
        return FREE;
    }
    var held = entries[entry];
    var age = FREE;
    var found = false;
    for (var i = 0u; i < CHAIN && held != 0u && belongs(patches[held - 1u], key); i++) {
        found = found || held == slot + 1u;
        if (found) {
            age = min(age, own_class(patches[held - 1u]));
        }
        held = patches[held - 1u].next;
    }
    return age;
}

// The ray it traces again and the two that look for a wall are its too.
fn traced(p: Patch) -> u32 {
    let rays = rays_of(p);
    return select(rays + 1u + 2u * select(1u, WAYS, untraced(p)), 0u, rays == 0u);
}
