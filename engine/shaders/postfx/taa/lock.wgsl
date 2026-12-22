// FSR2's locks: the jitter misses a line a pixel thin (an LED strip, a cable, a railing) in some
// frames, whose colour box then holds only what surrounds it. A locked pixel keeps its history
// through those, and a bright line's is averaged in light: in URP's perceptual space one that
// fills a third of its pixel counts for almost nothing.

#define_import_path postfx::taa::lock

#import postfx::taa::io::{taa, current}
#import postfx::ycocg

struct Lock {
    // The frames unseen it holds through: 0 until it comes back from some, else even, up to 14
    patience: f32,
    // 0 for no line, 1 for one in sight, then 1 more each frame unseen
    age: f32,
    bright: bool,
};

const NONE: Lock = Lock(0.0, 0.0, false);

const NO_LINE: i32 = 0;
const DARK_LINE: i32 = 1;
const BRIGHT_LINE: i32 = 2;

const CONTRAST: f32 = 2.0;
// About how far the bicubic history overshoots a peak.
const OVERSHOOT: f32 = 1.25;
const MOST_PATIENCE: f32 = 14.0;

// Eight bits in the fraction of a surface texel's camera index: what a half float holds there up
// to the eighth camera.
fn pack(lock: Lock) -> f32 {
    return (lock.patience * 16.0 + lock.age * 2.0 + select(0.0, 1.0, lock.bright)) / 256.0;
}

fn unpack(surface: f32) -> Lock {
    let bits = u32(round(fract(surface) * 256.0));
    return Lock(f32((bits >> 5u) * 2u), f32((bits >> 1u) & 15u), (bits & 1u) == 1u);
}

fn in_sight(lock: Lock) -> bool {
    return lock.age == 1.0;
}

fn holds(lock: Lock) -> bool {
    return lock.age > 0.0 && lock.age <= lock.patience + 1.0;
}

fn apart(a: f32, b: f32) -> bool {
    return max(a, b) > CONTRAST * min(a, b);
}

// The line one sample wide through `c`, inside a 4×4 of lumas. A lone bright sample is a
// glint, not a line.
fn line_through(l: ptr<function, array<f32, 16>>, c: i32) -> i32 {
    // Across, then along.
    var steps = array<vec2<i32>, 4>(vec2<i32>(4, 1), vec2<i32>(1, 4), vec2<i32>(5, 3), vec2<i32>(3, 5));
    let here = (*l)[c];
    var found = NO_LINE;
    for (var i = 0; i < 4; i++) {
        let s = steps[i];
        let sides = vec2<f32>((*l)[c - s.x], (*l)[c + s.x]);
        let bright = here > sides.x;
        let stands_out = apart(here, sides.x) && apart(here, sides.y) && bright == (here > sides.y);
        let goes_on = !apart(here, (*l)[c - s.y]) || !apart(here, (*l)[c + s.y]);
        if (stands_out && goes_on) {
            found = select(DARK_LINE, BRIGHT_LINE, bright);
        }
    }
    return found;
}

// The line through any of the four samples around `at`: each lights the pixel.
fn line_around(at: vec2<f32>) -> i32 {
    let first = vec2<i32>(floor(at - 0.5)) - 1;
    var lumas: array<f32, 16>;
    for (var i = 0; i < 16; i++) {
        lumas[i] = ycocg::from_rgb(current(first + vec2<i32>(i % 4, i / 4)).rgb).x;
    }
    var found = NO_LINE;
    for (var i = 0; i < 4; i++) {
        found = max(found, line_through(&lumas, 5 + i % 2 + 4 * (i / 2)));
    }
    return found;
}

fn fresh(line: i32) -> Lock {
    if (line == NO_LINE) {
        return NONE;
    }
    return Lock(0.0, 1.0, line == BRIGHT_LINE);
}

// `raw` is the history's luma, `range` the 3×3's. Patience is earned by coming back from a gap, so
// a line lit for a moment (a muzzle flash on a cable) goes dark with its light.
fn next(then: Lock, raw: f32, range: vec2<f32>, line: i32) -> Lock {
    let within = raw * OVERSHOOT >= range.x && raw <= range.y * OVERSHOOT;
    if (then.age <= 0.0 || (line != NO_LINE && (line == BRIGHT_LINE) != then.bright)) {
        return fresh(line);
    }
    if (line != NO_LINE || (within && apart(range.x, range.y))) {
        let gap = then.age - 1.0;
        let earned = min(2.0 * floor(0.5 * gap) + 2.0, MOST_PATIENCE);
        let shrunk = max(then.patience - 2.0, min(then.patience, 2.0));
        return Lock(select(shrunk, max(then.patience, earned), gap > 0.0), 1.0, then.bright);
    }
    if (then.age <= taa.flicker.z) {
        return Lock(then.patience, then.age + 1.0, then.bright);
    }
    return NONE;
}
