// Finding a line one sample wide in a frame, by its light and by its depth.

#define_import_path postfx::taa::line

#import postfx::taa::io::{current, t_velocity}
#import postfx::ycocg

struct Line {
    kind: i32,
    luma: f32,
    proud: bool,
};

const NO_LINE: i32 = 0;
const DARK_LINE: i32 = 1;
const BRIGHT_LINE: i32 = 2;

const NOWHERE: Line = Line(NO_LINE, 0.0, false);

const CONTRAST: f32 = 2.0;
// The share of its distance a line stands off what is behind it.
const PROUD: f32 = 0.0078125;

fn apart(a: f32, b: f32) -> bool {
    return max(a, b) > CONTRAST * min(a, b);
}

// The line one sample wide through `c`, inside a 4×4 of lumas; `p` is its texel. A lone bright
// sample is a glint, not a line.
fn line_through(l: ptr<function, array<f32, 16>>, c: i32, p: vec2<i32>) -> Line {
    // Across, then along.
    var steps = array<vec2<i32>, 4>(vec2<i32>(4, 1), vec2<i32>(1, 4), vec2<i32>(5, 3), vec2<i32>(3, 5));
    var across = array<vec2<i32>, 4>(vec2<i32>(0, 1), vec2<i32>(1, 0), vec2<i32>(1, 1), vec2<i32>(-1, 1));
    let here = (*l)[c];
    var found = NOWHERE;
    for (var i = 0; i < 4; i++) {
        let s = steps[i];
        let sides = vec2<f32>((*l)[c - s.x], (*l)[c + s.x]);
        let bright = here > sides.x;
        let stands_out = apart(here, sides.x) && apart(here, sides.y) && bright == (here > sides.y);
        let goes_on = !apart(here, (*l)[c - s.y]) || !apart(here, (*l)[c + s.y]);
        if (stands_out && goes_on) {
            let kind = select(DARK_LINE, BRIGHT_LINE, bright);
            found = Line(kind, here, found.proud || is_proud(p, across[i]));
        }
    }
    return found;
}

fn is_proud(p: vec2<i32>, across: vec2<i32>) -> bool {
    let sides = min(closeness(p - across), closeness(p + across));
    return closeness(p) > sides * (1.0 + PROUD);
}

// The line through any of the four samples around `at`: each lights the pixel.
fn line_around(at: vec2<f32>) -> Line {
    let first = vec2<i32>(floor(at - 0.5)) - 1;
    var lumas: array<f32, 16>;
    for (var i = 0; i < 16; i++) {
        lumas[i] = ycocg::from_rgb(current(first + vec2<i32>(i % 4, i / 4)).rgb).x;
    }
    var found = NOWHERE;
    for (var i = 0; i < 4; i++) {
        let step = vec2<i32>(i % 2, i / 2);
        let line = line_through(&lumas, 5 + step.x + 4 * step.y, first + 1 + step);
        if (line.kind > found.kind || (line.kind == found.kind && line.luma > found.luma)) {
            found = line;
        }
    }
    return found;
}

// A flat surface's is linear on screen at any slant.
fn closeness(p: vec2<i32>) -> f32 {
    let last = vec2<i32>(textureDimensions(t_velocity)) - 1;
    return 1.0 / max(textureLoad(t_velocity, clamp(p, vec2<i32>(0), last), 0).z, 1e-4);
}

// Whether something stands out of the surface in the 3×3 around `p`.
fn stands_there(p: vec2<i32>) -> bool {
    var steps = array<vec2<i32>, 4>(vec2<i32>(0, 1), vec2<i32>(1, 0), vec2<i32>(1, 1), vec2<i32>(-1, 1));
    let here = 2.0 * closeness(p);
    var bend = 0.0;
    for (var i = 0; i < 4; i++) {
        bend = max(bend, abs(closeness(p - steps[i]) + closeness(p + steps[i]) - here));
    }
    return bend > 0.5 * PROUD * here;
}
