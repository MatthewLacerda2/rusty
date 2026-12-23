// What the surface history holds besides a distance: the camera and the lock.

#define_import_path postfx::taa::memory

#import postfx::taa::io::{taa, t_surface_history}
#import postfx::taa::line::{Line, NO_LINE}
#import postfx::taa::lock as locks

// A line crossing onto the pixel brings its lock along from beside it, once that has come back
// from a gap: a flash's never has.
fn lock_history(prev_uv: vec2<f32>, line: Line) -> locks::Lock {
    let at = vec2<i32>(floor(prev_uv * taa.size.xy));
    var lock = lock_at(at);
    if (lock.age <= 0.0 && line.kind != NO_LINE) {
        for (var i = 0; i < 9; i++) {
            let beside = lock_at(at + vec2<i32>(i % 3, i / 3) - 1);
            if (beside.returned && (lock.age <= 0.0 || beside.age < lock.age)) {
                lock = beside;
            }
        }
    }
    return lock;
}

fn lock_at(p: vec2<i32>) -> locks::Lock {
    let last = vec2<i32>(textureDimensions(t_surface_history)) - 1;
    let then = textureLoad(t_surface_history, clamp(p, vec2<i32>(0), last), 0);
    return locks::unpack((bits_of(then.y) & 4095u) | select(0u, 4096u, then.x < 0.0));
}

// The texel's second half float is a number, camera over lock, held in the bits of a normal
// half of either sign: a driver may flush the others.
const HALF_NORMALS: u32 = 30720u;
// The least normal half, as an `f32`'s bits: a step of a half is `1 << 13` of them.
const LEAST_NORMAL: u32 = 0x38800000u;
const LAST_CAMERA: u32 = 14u;

fn packed(own: vec2<f32>, lock: locks::Lock) -> vec2<f32> {
    let kept = locks::pack(lock);
    let bits = (min(u32(own.y), LAST_CAMERA) << 12u) | (kept & 4095u);
    let sign = select(0u, 0x80000000u, bits >= HALF_NORMALS);
    let held = bitcast<f32>(sign | (((bits % HALF_NORMALS) << 13u) + LEAST_NORMAL));
    return vec2<f32>(select(own.x, -own.x, kept > 4095u), held);
}

fn bits_of(texel: f32) -> u32 {
    let step = (bitcast<u32>(abs(texel)) - LEAST_NORMAL) >> 13u;
    return step + select(0u, HALF_NORMALS, texel < 0.0);
}
