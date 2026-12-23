// FSR2's locks: the jitter misses a thin line (an LED strip, a railing) in some frames, whose
// colour box holds only what surrounds it. A locked pixel keeps its history through those, a bright
// line's averaged in light: in perceptual space a thin one counts for almost nothing.

#define_import_path postfx::taa::lock

#import postfx::taa::io::{taa, MAX_HDR}
#import postfx::taa::line::{Line, BRIGHT_LINE, NO_LINE, apart, stands_there}

struct Lock {
    // The frames unseen it holds through, even
    patience: f32,
    // 0 for no line, 1 for one in sight, then 1 more each frame unseen
    age: f32,
    // A bright line's light, 1 to 15, a stop apart; 0 for a dark line
    level: f32,
    // Nearer than what it crosses, so an unlit one is still seen there
    proud: bool,
    // Has come back from a gap once
    returned: bool,
    // Never kept: it shines as the lock knows it, so is averaged in light
    steady: bool,
};

const NONE: Lock = Lock(0.0, 0.0, 0.0, false, false, false);
const MOST_PATIENCE: f32 = 14.0;
const LEVELS: f32 = 15.0;
// Log2 of the first level's luma.
const FIRST_STOP: f32 = -6.0;

fn level_of(luma: f32) -> f32 {
    return clamp(round(log2(max(luma, 1e-6)) - FIRST_STOP) + 1.0, 1.0, LEVELS);
}

// The last level holds whatever is over it.
fn light_of(lock: Lock) -> f32 {
    return select(exp2(lock.level - 1.0 + FIRST_STOP), MAX_HDR, lock.level >= LEVELS);
}

// Thirteen bits.
fn pack(lock: Lock) -> u32 {
    let proud = select(0u, 1u, lock.proud);
    return select(0u, 4096u, lock.returned) | (u32(lock.level) << 8u) | (u32(lock.patience) >> 1u << 5u) | (u32(lock.age) << 1u) | proud;
}

fn unpack(bits: u32) -> Lock {
    return Lock(f32((bits >> 5u & 7u) * 2u), f32(bits >> 1u & 15u), f32(bits >> 8u & 15u), (bits & 1u) == 1u, (bits & 4096u) != 0u, false);
}

fn is_bright(lock: Lock) -> bool {
    return lock.level > 0.0;
}

fn in_sight(lock: Lock) -> bool {
    return lock.age == 1.0;
}

fn holds(lock: Lock) -> bool {
    return lock.age > 0.0 && lock.age <= lock.patience + 1.0;
}

fn fresh(line: Line) -> Lock {
    if (line.kind == NO_LINE) {
        return NONE;
    }
    let level = select(0.0, level_of(line.luma), line.kind == BRIGHT_LINE);
    return Lock(0.0, 1.0, level, line.proud, false, false);
}

// `range` is the 3×3's luma around the texel `p`: contrast there is a line missed by a hair.
// Patience is earned by coming back from a second gap: a flash may come back from one. Light gained
// since spends it, and never raises the level.
fn next(then: Lock, range: vec2<f32>, line: Line, p: vec2<i32>) -> Lock {
    let found = line.kind != NO_LINE;
    if (then.age <= 0.0 || (found && (line.kind == BRIGHT_LINE) != is_bright(then))) {
        return fresh(line);
    }
    if (found || apart(range.x, range.y)) {
        let gap = then.age - 1.0;
        let earned = select(0.0, min(2.0 * floor(0.5 * gap) + 2.0, MOST_PATIENCE), then.returned);
        let returned = then.returned || gap > 0.0;
        let shrunk = max(then.patience - 2.0, min(then.patience, 2.0));
        let patience = select(shrunk, max(then.patience, earned), gap > 0.0);
        if (!found) {
            let near = level_of(range.y);
            return Lock(patience, 1.0, min(then.level, near), then.proud, returned, near <= then.level + 1.0);
        }
        let now = fresh(line);
        if (now.level > then.level + 1.0) {
            let left = then.patience - 2.0;
            if (left <= 0.0) {
                return now;
            }
            return Lock(left, 1.0, max(then.level - 1.0, 1.0), line.proud, true, false);
        }
        return Lock(patience, 1.0, now.level, line.proud, returned, true);
    }
    // The line stands there, its light out.
    if (then.age <= taa.flicker.z && !(then.proud && stands_there(p))) {
        return Lock(then.patience, then.age + 1.0, then.level, then.proud, then.returned, true);
    }
    return NONE;
}
