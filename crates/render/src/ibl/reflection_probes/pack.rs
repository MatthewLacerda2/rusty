use rusty_scene::lighting::reflection_probe::ProbeBlend;

/// Unpacked by `unpack_blend` in `engine/shaders/lighting/environment.wgsl`: change
/// both together. A slot of weight 0 is unread, so 0 is the sky alone.
/// The weights are rounded so that two covering the object sum to exactly 1.
pub(crate) fn pack_blend(blend: Option<ProbeBlend>) -> u32 {
    let Some(b) = blend else {
        return 0;
    };
    let weight = |w: f32| (w.clamp(0.0, 1.0) * 255.0).round() as u32;
    let slot = |i: usize| (i as u32).min(255);
    let first = weight(b.first_weight);
    let second = weight(b.first_weight + b.second_weight) - first;
    slot(b.first) | b.second.map_or(0, slot) << 8 | first << 16 | second << 24
}

#[cfg(test)]
#[path = "pack_tests.rs"]
mod pack_tests;
