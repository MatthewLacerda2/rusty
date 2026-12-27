//! A `Transparent` body's flakes against the skin they replace.

use super::{dust, rig, Rig, RES};
use crate::postfx::HDR_FORMAT;
use rusty_components::material::{BlendMode, RenderMode};
use rusty_core::color::f16_to_f32;

/// The light the body adds to a black frame.
fn skin(r: &Rig) -> f32 {
    let hdr = &r.view.post_fx.scene_hdr.texture;
    let texel = HDR_FORMAT.block_copy_size(None).expect("a texel");
    let (device, queue) = (&r.r.device, &r.r.queue);
    let bytes = crate::readback::read_texture_bytes(device, queue, hdr, (RES, RES), texel);
    let channel = |c: &[u8]| f16_to_f32(u16::from_le_bytes([c[0], c[1]]));
    let texels = bytes.chunks_exact(texel as usize);
    texels
        .map(|t| t[..6].chunks_exact(2).map(channel).sum::<f32>())
        .sum()
}

#[test]
fn gpu_flakes_of_a_transparent_body_add_the_light_its_skin_did() {
    let Some(mut r) = rig("glass", dust(1.0)) else {
        return;
    };
    crate::test_gpu::black_sky(&mut r.scene.borrow_mut());
    for (blend, preserve_specular, alpha) in [
        (BlendMode::Alpha, true, 0.5),
        (BlendMode::Alpha, false, 0.5),
        (BlendMode::Additive, true, 0.5),
        (BlendMode::Premultiply, false, 0.5),
        // It hides nothing and still shines.
        (BlendMode::Premultiply, false, 0.0),
    ] {
        let what = format!("{blend:?}, preserve_specular {preserve_specular}, alpha {alpha}");
        r.edit(|e| e.clear_particles());
        {
            let scene = &mut *r.scene.borrow_mut();
            let key = scene.ensure_material_key(r.ball).expect("a material");
            let m = scene.materials.get_mut(&key).expect("a material");
            (m.render_mode, m.alpha) = (RenderMode::Transparent, alpha);
            (m.blend_mode, m.preserve_specular) = (blend, preserve_specular);
        }
        r.frame(0.0);
        let skin = skin(&r);
        r.frame(1.0);
        let light = |c: [f32; 4]| (c[0] + c[1] + c[2]) * c[3];
        let flakes: f32 = r.living().iter().map(|p| light(p.color)).sum();
        assert!(skin > 100.0, "{what}: a lit skin: {skin}");
        assert!(
            (flakes / skin - 1.0).abs() < 0.05,
            "{what}: {flakes} of {skin}"
        );
    }
}
