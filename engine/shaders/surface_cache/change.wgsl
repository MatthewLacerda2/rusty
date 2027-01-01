#define_import_path surface_cache::change

// What the rays a patch traces again say of its light: each quarter's brightest, and one dimmer
// than those, for the rest.

#import surface_cache::patch::Patch
#import surface_cache::fit::woken
#import surface_cache::tint::{pack_tint, sum_of, unpack_tint}

// A share of a watched ray's light, never a change.
const ALIKE: f32 = 0.1;
// And of a dimmer one's: a light that drifts is no light put out.
const DRIFT: f32 = 0.35;
// Of a watched ray's: from here up, the same source.
const LIKE: f32 = 0.5;

// What the rays traced again say is gone or new.
struct Change {
    // Of a ray's own light, the most.
    share: f32,
    // Of the light shown: without its sign, and with it.
    size: f32,
    by: f32,
};

fn parted(was: f32, now: f32) -> f32 {
    return abs(now - was) / max(max(now, was), 1e-6);
}

// Whole where one colour is swapped for another as bright.
fn turned(was: vec3<f32>, now: vec3<f32>) -> f32 {
    return min(sum_of(abs(now - was)) / max(max(sum_of(now), sum_of(was)), 1e-6), 1.0);
}

fn change(p: ptr<function, Patch>, quarter: u32, now: vec3<f32>) -> Change {
    let was = unpack_tint((*p).brought[quarter]);
    let share = turned(was, now);
    if (share <= ALIKE) {
        return Change(0.0, 0.0, 0.0);
    }
    let carried = (*p).carried[quarter] / sum_of(was);
    (*p).brought[quarter] = pack_tint(now);
    (*p).carried[quarter] = carried * sum_of(now);
    // As if in all four quarters.
    return Change(share, 4.0 * abs(carried) * sum_of(abs(now - was)), carried * (sum_of(now) - sum_of(was)));
}

// Of a watched ray's light: past what a tint in a word rounds off, a change to wake for.
const TOLD: f32 = 0.03;

// Whether the watched ray tells a patch at rest of a change. One too small for `change` is taken in
// here, or it would be told of for ever.
fn told(p: ptr<function, Patch>, quarter: u32, now: vec3<f32>) -> bool {
    let was = unpack_tint((*p).brought[quarter]);
    let share = turned(was, now);
    if (share <= TOLD) {
        return false;
    }
    (*p).variance.w = woken((*p).variance.w);
    if (share <= ALIKE) {
        (*p).brought[quarter] = pack_tint(now);
        (*p).carried[quarter] *= sum_of(now) / sum_of(was);
    }
    return true;
}

fn glows_changed(p: Patch, now: f32) -> bool {
    return parted(p.glows, now) > ALIKE;
}

// A glow lit, moved or put out is known at once, whatever hides it.
fn change_glows(p: ptr<function, Patch>, seen: Change, now: f32) -> Change {
    let was = (*p).glows;
    let share = parted(was, now);
    if (share <= ALIKE) {
        return seen;
    }
    (*p).glows = now;
    if (was <= 0.0) {
        return seen;
    }
    let by = (*p).glowed * (now / was - 1.0);
    (*p).glowed += by;
    return Change(max(seen.share, share), seen.size + abs(by), seen.by + by);
}

// The dimmer ray stands for `rest`: it was drawn by what each brings of that.
fn change_rest(p: ptr<function, Patch>, seen: Change, rest: f32, now: vec3<f32>) -> Change {
    let was = unpack_tint((*p).dimmer.y);
    let share = turned(was, now);
    if (share <= DRIFT) {
        return seen;
    }
    let each = rest / sum_of(was);
    (*p).dimmer.y = pack_tint(now);
    return Change(max(seen.share, share), seen.size + each * sum_of(abs(now - was)), seen.by + each * (sum_of(now) - sum_of(was)));
}
