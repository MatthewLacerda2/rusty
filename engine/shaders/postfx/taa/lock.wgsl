// FSR2's locks: the jitter misses a line a pixel thin (an LED strip, a cable, a railing) in some
// frames, whose colour box then holds only what surrounds it. A locked pixel keeps its history
// through those, and a bright line's is averaged in light: in URP's perceptual space one that
// fills a third of its pixel counts for almost nothing.

#define_import_path postfx::taa::lock

#import postfx::taa::io::{taa, current}
#import postfx::ycocg

struct Lock {
    // The frames in a row it may go unseen: 0 for no lock, else even, up to 14
    patience: f32,
    misses: f32,
    bright: bool,
    seen: bool,
};

const NONE: Lock = Lock(0.0, 0.0, false, false);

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
    return (lock.patience * 16.0 + lock.misses * 2.0 + select(0.0, 1.0, lock.bright)) / 256.0;
}

fn unpack(surface: f32) -> Lock {
    let bits = u32(round(fract(surface) * 256.0));
    return Lock(f32((bits >> 5u) * 2u), f32((bits >> 1u) & 15u), (bits & 1u) == 1u, false);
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
    return Lock(taa.flicker.z, 0.0, line == BRIGHT_LINE, true);
}

// `raw` is the history's luma, `range` the 3×3's. Patience shrinks to just over the gaps the jitter
// really leaves, so a line seen every frame lets go in the third after it is gone. A flat 3×3
// never shows a line, so a lock on a wall runs out.
fn next(then: Lock, raw: f32, range: vec2<f32>, line: i32) -> Lock {
    if (then.patience <= 0.0) {
        return fresh(line);
    }
    let within = raw * OVERSHOOT >= range.x && raw <= range.y * OVERSHOOT;
    if (line != NO_LINE || (within && apart(range.x, range.y))) {
        let patience = max(2.0 * floor(0.5 * then.misses) + 2.0, then.patience - 2.0);
        let bright = select(then.bright, line == BRIGHT_LINE, line != NO_LINE);
        return Lock(min(patience, MOST_PATIENCE), 0.0, bright, true);
    }
    if (then.misses < then.patience) {
        return Lock(then.patience, then.misses + 1.0, then.bright, false);
    }
    return NONE;
}
