use glam::Vec3;

use super::{camera, rig, still, Rig, RES};
use crate::postfx::HDR_FORMAT;
use rusty_components::particle::ParticleSimulation;
use rusty_core::color::f16_to_f32;

fn centre(rig: &Rig) -> [f32; 3] {
    let hdr = &rig.view.post_fx.scene_hdr.texture;
    let texel = HDR_FORMAT.block_copy_size(None).expect("a texel");
    let (device, queue) = (&rig.r.device, &rig.r.queue);
    let bytes = crate::readback::read_texture_bytes(device, queue, hdr, (RES, RES), texel);
    let at = ((RES / 2 * RES + RES / 2) * texel) as usize;
    let channel = |i: usize| f16_to_f32(u16::from_le_bytes([bytes[at + i], bytes[at + i + 1]]));
    [channel(0), channel(2), channel(4)]
}

/// Red in slot 0 behind blue for the camera at +z, so slot order draws it over blue from -z
/// and under it from +z, and only one of the two is right.
fn two(simulation: ParticleSimulation) -> Option<[[f32; 3]; 2]> {
    let mut rig = rig(still(simulation))?;
    rig.emit(Vec3::new(0.0, 0.0, 0.5), [1.0, 0.0, 0.0, 0.7], 1);
    rig.emit(Vec3::new(0.0, 0.0, -0.5), [0.0, 0.0, 1.0, 0.7], 1);
    Some([5.0, -5.0].map(|z| {
        rig.render(&camera(z));
        centre(&rig)
    }))
}

#[test]
fn gpu_two_alpha_particles_blend_as_their_cpu_twins_from_both_sides() {
    let (Some(gpu), Some(cpu)) = (two(ParticleSimulation::Gpu), two(ParticleSimulation::Cpu))
    else {
        return;
    };
    let [front, back] = cpu;
    assert!(
        front[0] > 1.5 * front[2],
        "red is nearer from +z: {front:?}"
    );
    assert!(back[2] > 1.5 * back[0], "blue is nearer from -z: {back:?}");
    for (side, (g, c)) in ["+z", "-z"].iter().zip(gpu.iter().zip(&cpu)) {
        let off = (0..3).map(|i| (g[i] - c[i]).abs()).fold(0.0, f32::max);
        // Lavapipe: the two draws are the same quads, to a last bit of the f16 target.
        assert!(off < 0.01, "from {side}: {g:?} vs {c:?}");
    }
}
