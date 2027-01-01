#define_import_path surface_cache::keep

// A frame's rays go into a short mean, which follows a change, and a long, still one, which lights
// the surface and starts over on a change.

#import lighting::sh::sh1_irradiance
#import surface_cache::cache::cache
#import surface_cache::patch::{offered, Patch}
#import surface_cache::fit::wander

@group(1) @binding(0) var<storage, read_write> patches: array<Patch>;

// Deviations of the recent light's mean the settled may stand off by.
const NOISE: f32 = 4.0;
// A share of the settled light, never a change.
const SAME: f32 = 0.02;
// Frames the settled light stands for once all of it changed: 5% is left in a sixth of a second.
const FORGOTTEN: f32 = 0.5;
// Frames the short mean stands for once the long takes it.
const RESTART: f32 = 5.0;

fn rested(slot: u32) {
    // Told once.
    patches[slot].moved = vec3<f32>(0.0);
    patches[slot].stirred = 0.0;
}

// `told_for`: the frames what it gained is told over, until the next turn of one at rest.
fn keep(slot: u32, was: Patch, light: array<vec4<f32>, 3>, carried: vec4<f32>, glowed: f32, changed: f32, read_before: vec3<f32>, told_for: f32) {
    var p = was;
    var held = p.variance.w;
    if (held * changed * changed > FORGOTTEN) {
        held = FORGOTTEN / (changed * changed);
        p.recent = p.light;
    }
    let even = 1.0 / (held + 1.0);
    let quick = max(even, cache.blend);
    let slow = max(even, cache.screen.z);
    let now = sh1_irradiance(light, p.normal);
    let off = now - sh1_irradiance(p.recent, p.normal);
    for (var c = 0u; c < 3u; c++) {
        p.recent[c] = mix(p.recent[c], light[c], quick);
        p.light[c] = mix(p.light[c], light[c], slow);
    }
    // Over the same frames as `light`.
    p.carried = mix(p.carried, carried, slow);
    p.glowed = mix(p.glowed, glowed, slow);
    let recent = sh1_irradiance(p.recent, p.normal);
    let settled = sh1_irradiance(p.light, p.normal);
    let variance = mix(p.variance.rgb, off * (now - recent), max(even, cache.blend * 0.25));
    let mean = wander(variance);
    held = min(held + 1.0, 1.0 / cache.screen.z);
    if (any(abs(recent - settled) > mean * NOISE + settled * SAME + 1e-4)) {
        p.light = p.recent;
        let sum = max(settled.r + settled.g + settled.b, 1e-6);
        let by = (recent.r + recent.g + recent.b) / sum;
        p.carried *= by;
        p.glowed *= by;
        held = RESTART;
    }
    // Short of the wrap.
    p.blended = min(p.blended + 1u, 1u << 16u);
    patches[slot].moved = (offered(p, p.normal) - read_before) / told_for;
    patches[slot].blended = p.blended;
    patches[slot].light = p.light;
    patches[slot].recent = p.recent;
    patches[slot].variance = vec4<f32>(variance, held);
    patches[slot].watched = p.watched;
    patches[slot].brought = p.brought;
    patches[slot].carried = p.carried;
    patches[slot].dimmer = p.dimmer;
    patches[slot].glows = p.glows;
    patches[slot].bounce = p.bounce;
    patches[slot].bounce_recent = p.bounce_recent;
    patches[slot].bounce_variance = p.bounce_variance;
    patches[slot].bounce_frames = p.bounce_frames;
    patches[slot].glowed = p.glowed;
    patches[slot].stirred = p.stirred;
}
