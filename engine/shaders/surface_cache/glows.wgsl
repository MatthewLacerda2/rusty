#define_import_path surface_cache::glows

// Small glowing objects, which a patch's rays meet too seldom to hold still: one of its rays is
// aimed at one of them, and its others leave them out.

#import lighting::screen_space::tangents
#import surface_cache::lamps::{Lamp, lamp_cells, lamps, list_at}

struct Aim {
    d: vec3<f32>,
    // Of the light it finds, as one of the hemisphere's; 0 with nothing to aim at.
    weight: f32,
    slot: u32,
    // What all of them would bring, none hidden.
    all: f32,
};

// The share of a hemisphere the sphere about it fills; 0 from inside that, which the middle says
// little of: the ordinary rays find it. A glow nearer than `origin.w`, most of a cell, counts as
// from there: a patch lights a whole cell, and one that chanced to lie by a lamp would show as a
// bright blob.
fn fills(glow: Lamp, origin: vec4<f32>) -> f32 {
    let to = glow.light.position - origin.xyz;
    let away = dot(to, to);
    let reach = glow.radius * glow.radius;
    if (glow.radius <= 0.0 || reach >= away) {
        return 0.0;
    }
    let sine = reach / max(away, origin.w * origin.w);
    return sine / (1.0 + sqrt(1.0 - sine));
}

// Of the glow an ordinary ray meets on the object in `slot`, `t` metres off, the share it brings:
// none where the aimed ray answers for it, and from inside its sphere what `fills` softens.
fn unaimed(origin: vec4<f32>, slot: u32, t: f32) -> f32 {
    let list = list_at(origin.xyz);
    for (var i = list.x; i < list.y; i++) {
        let glow = lamps[lamp_cells.lists[i]];
        if (glow.radius > 0.0 && glow.id == slot) {
            let near = min(t / origin.w, 1.0);
            return select(near * near, 0.0, fills(glow, origin) > 0.0);
        }
    }
    return 1.0;
}

// `spot`: as `fills`' origin; `at`: where on the sphere; `pick`: which, both from 0 up to 1.
fn aim(spot: vec4<f32>, n: vec3<f32>, at: vec2<f32>, pick: f32) -> Aim {
    let origin = spot.xyz;
    let list = list_at(origin);
    var all = 0.0;
    var own = 0.0;
    var taken = 0u;
    var left = pick;
    for (var i = list.x; i < list.y; i++) {
        let index = lamp_cells.lists[i];
        let glow = lamps[index];
        let to = glow.light.position - origin;
        let share = fills(glow, spot);
        // Wholly under the surface.
        if (share == 0.0 || dot(to, n) <= -glow.radius) {
            continue;
        }
        let c = share * dot(glow.light.color, vec3<f32>(1.0));
        all += c;
        // One number picks among them all.
        let p = c / all;
        if (left < p) {
            left /= p;
            own = c;
            taken = index;
        } else {
            left = (left - p) / (1.0 - p);
        }
    }
    if (own <= 0.0) {
        return Aim(n, 0.0, 0u, 0.0);
    }
    let glow = lamps[taken];
    let share = fills(glow, spot);
    let to = normalize(glow.light.position - origin);
    let tb = tangents(to);
    let cosine = 1.0 - at.y * share;
    let across = sqrt(max(1.0 - cosine * cosine, 0.0));
    let phi = at.x * 6.2831853;
    let d = tb[0] * (cos(phi) * across) + tb[1] * (sin(phi) * across) + to * cosine;
    return Aim(d, select(0.0, share * all / own, dot(d, n) > 0.0), glow.id, all);
}
