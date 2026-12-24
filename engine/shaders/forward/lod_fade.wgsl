// An `LODGroup`'s cross-fade: two levels share the pixels, each dropping the ones the other keeps.

#define_import_path forward::lod_fade

#import lighting::screen_space::ign

// `render::lod`'s packing, change both together: the low 7 bits are the 128ths of the pixels the
// level fading out keeps, the top one marks the level fading in, and 0 draws whole.
//
// Call it last in a fragment stage: a dropped pixel may stop there, and its neighbours take their
// texture levels from it. `shift` moves the pattern each frame under TAA.
fn clip(fade: u32, pixel: vec2<f32>, shift: f32) {
    if (fade == 0u) {
        return;
    }
    let kept_out = ign(pixel + shift) < f32(fade & 127u) / 128.0;
    if (kept_out == (fade > 127u)) {
        discard;
    }
}
