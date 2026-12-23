// The colour box a history is clamped into.

#define_import_path postfx::taa::clamp

#import postfx::taa::io::taa

struct Box {
    lo: vec3<f32>,
    hi: vec3<f32>,
};

const FLAT_BOX_MIN_HALF_EXTENT: f32 = 6.1e-5;

// URP's `ClipToAABBCenter` (Playdead's) keeps hue where a clamp would shift it.
fn into_box(h: vec3<f32>, box: Box) -> vec3<f32> {
    let lo = box.lo;
    let hi = box.hi;
    if (taa.levels.x < 3.0) {
        return clamp(h, lo, hi);
    }
    let center = 0.5 * (hi + lo);
    let extents = max(0.5 * (hi - lo), vec3<f32>(FLAT_BOX_MIN_HALF_EXTENT));
    let offset = h - center;
    let unit = abs(offset / extents);
    let most = max(unit.x, max(unit.y, unit.z));
    return select(h, center + offset / most, most > 1.0);
}
