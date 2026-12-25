#define_import_path surface_cache::change

// What the rays a patch traces again say of its light: each quarter's brightest, and one dimmer
// than those, for the rest.

#import surface_cache::patch::Patch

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

fn change(p: ptr<function, Patch>, quarter: u32, now: f32) -> Change {
    let was = (*p).brought[quarter];
    let share = parted(was, now);
    if (share <= ALIKE) {
        return Change(0.0, 0.0, 0.0);
    }
    let by = (*p).carried[quarter] * (now / was - 1.0);
    (*p).brought[quarter] = now;
    (*p).carried[quarter] *= now / was;
    // As if in all four quarters.
    return Change(share, 4.0 * abs(by), by);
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
fn change_rest(p: ptr<function, Patch>, seen: Change, rest: f32, now: f32) -> Change {
    let was = bitcast<f32>((*p).dimmer.y);
    let share = parted(was, now);
    if (share <= DRIFT) {
        return seen;
    }
    let by = rest * (now / was - 1.0);
    (*p).dimmer.y = bitcast<u32>(now);
    return Change(max(seen.share, share), seen.size + abs(by), seen.by + by);
}
